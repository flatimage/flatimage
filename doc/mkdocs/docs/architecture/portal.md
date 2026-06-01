---
tags:
  - architecture
  - portal
---

# Portal

## Overview

The Portal system provides inter-process communication (IPC) between the container and host environment. It enables transparent command execution across isolation boundaries using a FIFO-based message passing architecture.

The Portal consists of dual daemons (host and guest) that receive process execution requests via FIFOs, spawn the requested processes with redirected I/O, and relay their streams back to the dispatcher. Configuration is passed through environment variables to avoid shell escaping issues.

The system is designed to work across PID namespaces (`--unshare-pid`), where host PIDs are invisible inside the container. It uses heartbeat FIFOs for liveness detection and signal FIFOs for cross-namespace signal forwarding instead of `kill()`.

## System Diagram

![](portal/portal.drawio)

## Architecture Components

### Key Components

1. **Portal Daemon** (`fim_portal_daemon`) - Main daemon process running on both host and guest
2. **Portal Dispatcher** (`fim_portal`) - Client interface for sending process requests
3. **Child Spawner** - Handles process forking and execution using `ns_subprocess::Subprocess`
4. **FIFO Communication** - Named pipe creation and management for stdio, heartbeat, and signals
5. **Heartbeat System** - Daemon-level heartbeat (flatimage process → daemon) and per-command heartbeat (fork child → sentinel) for liveness detection across PID namespaces
6. **Sentinel Process** - Forked by the dispatcher, monitors per-command heartbeat, provides a same-namespace PID for redirect thread liveness checks
7. **Signal FIFO** - Forwards signals from the dispatcher to the grandchild across PID namespaces

### Daemon Modes

The portal daemon runs in two distinct modes using the same executable:

- **Host Mode** - Runs on the host system, spawns processes outside the container
  - Spawned in `sandbox.hpp::start()` via `ns_portal::spawn()`
  - Listens on `{FIM_DIR_INSTANCE}/portal/daemon/host.fifo`
  - Kept alive by the flatimage process via `host.heartbeat.fifo`

- **Guest Mode** - Runs inside the container, spawns processes within the sandboxed environment
  - Spawned by Bubblewrap during container launch via `nohup fim_portal_daemon & disown`
  - Listens on `{FIM_DIR_INSTANCE}/portal/daemon/guest.fifo`
  - Kept alive by the flatimage process via `guest.heartbeat.fifo`

Both modes use identical logic but operate in different process namespaces.

### Daemon Spawning

**Host Daemon:**
```cpp
// sandbox.hpp :: start()
auto heartbeat_host = Pop(ns_portal::heartbeat_start(fim.config.daemon.host.get_path_fifo_heartbeat()));
auto portal = ns_portal::spawn(fim.config.daemon.host, fim.logs.daemon_host);
```

The host daemon is spawned as a background process (`with_daemon()`) with `FIM_DAEMON_CFG` and `FIM_DAEMON_LOG` environment variables. A heartbeat thread writes 1 byte every 100ms to `host.heartbeat.fifo`. The daemon monitors this FIFO with `poll(500ms)` — if no heartbeat arrives within 500ms, the daemon shuts down.

**Guest Daemon:**
```cpp
// sandbox/bwrap.hpp :: run()
// Environment variables set by setup_portal():
//   FIM_DAEMON_CFG  = guest daemon config (mode, FIFO paths, heartbeat path)
//   FIM_DAEMON_LOG  = guest daemon log paths
// Daemon spawned in background inside bubblewrap container:
nohup fim_portal_daemon & disown
```

The guest daemon is spawned inside the Bubblewrap container and automatically detaches. It uses the same heartbeat monitoring as the host daemon, reading from `guest.heartbeat.fifo`.

### Daemon Heartbeat

Each daemon monitors a heartbeat FIFO to detect when the parent (flatimage process) is dead or hung. The flatimage process writes 1 byte every 100ms via a `std::jthread` in the `Heartbeat` RAII handle (`portal.hpp`). The daemon reads with `poll(500ms timeout)`:

- Data arrives within 500ms: parent alive, continue
- Timeout (no data for 500ms): parent dead or hung, send `SIGTERM` to self
- EOF (read returns 0): parent closed the FIFO, shut down

This replaces the previous `kill(pid_reference, 0)` approach which fails across PID namespaces because host PIDs are invisible inside the container.

**Heartbeat FIFO paths:**
```
Host:  {FIM_DIR_INSTANCE}/portal/daemon/host.heartbeat.fifo
Guest: {FIM_DIR_INSTANCE}/portal/daemon/guest.heartbeat.fifo
```

## Portal CLI (fim_portal)

The Portal Dispatcher (`fim_portal`) is the client interface for sending process execution requests to portal daemons. It handles:

- Creating temporary FIFOs for process I/O, heartbeat, and signals
- Forwarding the current environment to the spawned process
- Sending JSON requests to the daemon
- Forking a sentinel process for liveness detection across PID namespaces
- Redirecting stdin/stdout/stderr between the client and spawned process
- Forwarding signals via a signal FIFO (works across PID namespaces)
- Retrieving and returning the exit code

### CLI Usage

The `fim_portal` command is an internal tool. For executing commands in specific instances, use the `fim-instance` command instead:

```bash
# List running instances
./app.flatimage fim-instance list

# Execute command in specific instance
./app.flatimage fim-instance exec <instance-id> command arg1 arg2

# Example: Execute in instance 0
./app.flatimage fim-instance exec 0 echo "Hello from instance"
```

The portal dispatcher itself is typically invoked internally, not directly by users.

### Signal Forwarding

The dispatcher forwards signals to the spawned process via a **signal FIFO** rather than `kill()`. This works across PID namespaces because FIFOs are filesystem-based.

When a signal is received by the dispatcher's signal handler:
1. The handler writes the signal number (`int`) to `signal.fifo` (async-signal-safe: `::write()` is POSIX async-signal-safe)
2. The fork child's signal monitor thread reads the signal number from `signal.fifo`
3. The signal monitor calls `kill(grandchild_pid, sig)` — this works because both the fork child and grandchild are on the host in the same PID namespace

Forwarded signals: `SIGABRT`, `SIGTERM`, `SIGINT`, `SIGCONT`, `SIGHUP`, `SIGIO`, `SIGIOT`, `SIGPIPE`, `SIGPOLL`, `SIGQUIT`, `SIGURG`, `SIGUSR1`, `SIGUSR2`, `SIGVTALRM`.

## Communication Protocol

### FIFO Architecture

#### Daemon FIFOs (per-daemon, long-lived)

Each portal daemon creates a FIFO for receiving process requests and a heartbeat FIFO for liveness monitoring:

```
Host Daemon:
  Listen:    {FIM_DIR_INSTANCE}/portal/daemon/host.fifo
  Heartbeat: {FIM_DIR_INSTANCE}/portal/daemon/host.heartbeat.fifo

Guest Daemon:
  Listen:    {FIM_DIR_INSTANCE}/portal/daemon/guest.fifo
  Heartbeat: {FIM_DIR_INSTANCE}/portal/daemon/guest.heartbeat.fifo
```

The daemon opens the listen FIFO in non-blocking read mode (`O_RDONLY | O_NONBLOCK`) and also opens a dummy writer (`O_WRONLY`) to prevent EOF when no active writers are connected. This keeps the FIFO ready to receive messages.

#### Per-command FIFOs (per-dispatcher invocation, short-lived)

Each `fim_portal` invocation creates 7 FIFOs under its own PID directory:

```
{FIM_DIR_INSTANCE}/portal/dispatcher/fifo/{DISPATCHER_PID}/
  stdin.fifo      Dispatcher → grandchild stdin
  stdout.fifo     Grandchild stdout → dispatcher
  stderr.fifo     Grandchild stderr → dispatcher
  exit.fifo       Fork child → dispatcher (exit code, 4 bytes)
  pid.fifo        Fork child → dispatcher (grandchild PID, 4 bytes)
  heartbeat.fifo  Fork child → sentinel (1 byte / 100ms)
  signal.fifo     Dispatcher → fork child (signal number, 4 bytes)
```

### Message Format

Process requests are sent as JSON messages with the following structure:

```json
{
  "command": ["program", "arg1", "arg2"],
  "stdin": "{FIM_DIR_INSTANCE}/portal/dispatcher/fifo/{PID}/stdin.fifo",
  "stdout": "{FIM_DIR_INSTANCE}/portal/dispatcher/fifo/{PID}/stdout.fifo",
  "stderr": "{FIM_DIR_INSTANCE}/portal/dispatcher/fifo/{PID}/stderr.fifo",
  "exit": "{FIM_DIR_INSTANCE}/portal/dispatcher/fifo/{PID}/exit.fifo",
  "pid": "{FIM_DIR_INSTANCE}/portal/dispatcher/fifo/{PID}/pid.fifo",
  "heartbeat": "{FIM_DIR_INSTANCE}/portal/dispatcher/fifo/{PID}/heartbeat.fifo",
  "signal": "{FIM_DIR_INSTANCE}/portal/dispatcher/fifo/{PID}/signal.fifo",
  "environment": ["PATH=/usr/bin", "HOME=/home/user", ...]
}
```

#### Field Descriptions

| Field | Type | Description | Required |
|-------|------|-------------|----------|
| `command` | Array | Program path and arguments to execute | Yes |
| `stdin` | String | FIFO path for child process stdin | Yes |
| `stdout` | String | FIFO path for child process stdout | Yes |
| `stderr` | String | FIFO path for child process stderr | Yes |
| `exit` | String | FIFO path to send exit code (integer) | Yes |
| `pid` | String | FIFO path to send process PID (pid_t) | Yes |
| `heartbeat` | String | FIFO path for per-command heartbeat (fork child → sentinel) | Yes |
| `signal` | String | FIFO path for signal forwarding (dispatcher → fork child) | Yes |
| `environment` | Array | Array of "KEY=value" strings for environment variables | Yes |

**Field Details:**

- **command**: First element is program path, remaining elements are arguments. Must be non-empty.
- **stdin/stdout/stderr/exit/pid**: Valid filesystem paths where FIFOs are created. Each dispatcher creates FIFOs under its own PID directory: `{FIM_DIR_INSTANCE}/portal/dispatcher/fifo/{PID}/`.
- **heartbeat**: The fork child writes 1 byte every 100ms while the grandchild is alive. The sentinel process (forked by the dispatcher) reads from this FIFO. When the grandchild exits and the heartbeat stops, the sentinel gets EOF and exits.
- **signal**: The dispatcher's signal handler writes the signal number (4 bytes, `int`) when a signal is received. The fork child's signal monitor thread reads and forwards via `kill(grandchild_pid, sig)`.
- **environment**: Complete environment for the spawned process. Includes PATH, HOME, DISPLAY, and custom variables. The dispatcher automatically captures the current environment using `environ[]`.

### Message Validation

The daemon validates every received message before processing with a de-serialization function from the `db/portal/message.hpp`.

### Configuration via Environment Variables

Both the daemon and dispatcher receive their configuration through environment variables rather than command-line arguments. This avoids shell escaping issues when passing complex paths and JSON data.

**Daemon Configuration:**

- `FIM_DAEMON_CFG`: JSON-serialized daemon configuration containing mode (HOST/GUEST), reference PID, daemon binary path, FIFO listen path, and heartbeat FIFO path
- `FIM_DAEMON_LOG`: JSON-serialized log configuration with paths for daemon, child, and grandchild log files

**Dispatcher Configuration:**

- `FIM_DISPATCHER_CFG`: JSON-serialized dispatcher configuration containing FIFO directory path, daemon FIFO path, and log file path

These environment variables are set by the parent process (`sandbox.hpp::setup_portal()` for both host and guest daemon configs) before spawning the portal processes.

## Dispatcher Lifecycle

The dispatcher (fim_portal) client-side execution flow:

```mermaid
flowchart LR
    Start([Dispatcher Started]) --> Initialization

    subgraph Initialization["Initialization"]
        direction TB
        I1["Parse arguments<br/>Determine target daemon"]
        I2["Target: HOST/GUEST daemon<br/>Based on FIM_DISPATCHER_CFG"]
        I3["Register signal handlers<br/>SIGINT, SIGTERM, etc.<br/>Handler writes to G_SIGNAL_FD"]

        I1 --> I2
        I2 --> I3
    end

    Initialization --> MessagePrep

    subgraph MessagePrep["Message Preparation"]
        direction TB
        M1["Create 7 FIFOs<br/>stdin, stdout, stderr<br/>exit, pid, heartbeat, signal"]
        M2["Capture environment<br/>Read environ[] array"]
        M3["Build JSON message<br/>command, FIFO paths<br/>environment array"]

        M1 --> M2
        M2 --> M3
    end

    MessagePrep --> SendRequest

    subgraph SendRequest["Send Request"]
        direction TB
        S1["Send to daemon FIFO<br/>write JSON, 5s timeout"]
        S2{Success?}
        S3["Error: Send failed"]

        S1 --> S2
        S2 -->|Timeout| S3
    end

    SendRequest --> ProcessWait

    subgraph ProcessWait["Process Wait"]
        direction TB
        W1["Read PID from pid.fifo<br/>(for logging only)"]
        W2["Open signal.fifo O_WRONLY<br/>Store fd in G_SIGNAL_FD"]
        W3["Fork sentinel process<br/>Sentinel reads heartbeat.fifo<br/>Exits on EOF"]
        W4["Start reaper thread<br/>waitpid sentinel<br/>so kill returns -1"]

        W1 --> W2
        W2 --> W3
        W3 --> W4
    end

    ProcessWait --> IORedirection

    subgraph IORedirection["I/O Redirection"]
        direction TB
        IO1["3 redirect threads using sentinel_pid<br/>kill sentinel_pid 0 == 0 loop"]
        IO2["stdin: terminal to stdin.fifo<br/>stdout: stdout.fifo to terminal<br/>stderr: stderr.fifo to terminal"]
        IO3["Signal forwarding via signal.fifo<br/>Ctrl+C writes to G_SIGNAL_FD"]

        IO1 --> IO2
        IO2 --> IO3
    end

    IORedirection --> WaitExit

    subgraph WaitExit["Wait and Exit"]
        direction TB
        E1["Sentinel exits, reaper reaps<br/>kill returns -1, threads exit"]
        E2["Close G_SIGNAL_FD"]
        E3["Read exit code<br/>from exit.fifo, 5s timeout"]
        E4["Return exit code"]

        E1 --> E2
        E2 --> E3
        E3 --> E4
    end

    WaitExit --> End([Dispatcher exits])

    style Initialization fill:#E3F2FD
    style MessagePrep fill:#FFF3E0
    style SendRequest fill:#FFE4B5
    style ProcessWait fill:#E8F5E9
    style IORedirection fill:#FFA500
    style WaitExit fill:#F3E5F5
    style Start fill:#90EE90
    style End fill:#FFB6C6
```

**Dispatcher Execution Phases:**

1. **Initialization**: Parse CLI args, determine target daemon from `FIM_DISPATCHER_CFG`, register signal handlers that write to `G_SIGNAL_FD`
2. **Message Preparation**: Create 7 FIFOs (stdin, stdout, stderr, exit, pid, heartbeat, signal), capture environment, build JSON message
3. **Send Request**: Write JSON to daemon listen FIFO with 5s timeout
4. **Process Wait**: Read grandchild PID (logging only), open signal FIFO, fork sentinel process, start reaper thread
5. **I/O Redirection**: Start 3 redirect threads using `sentinel_pid` for liveness checks. Threads loop while `kill(sentinel_pid, 0) == 0`
6. **Signal Forwarding**: Signal handler writes signal number to `signal.fifo`. Fork child reads and forwards via `kill(grandchild_pid, sig)` on the host
7. **Shutdown**: Sentinel exits (heartbeat stopped) → reaper reaps it → `kill()` returns -1 → redirect threads exit → close signal fd → read exit code from `exit.fifo` → return to shell

### Sentinel Process

The sentinel is a child process forked by the dispatcher. It exists to provide a **same-namespace PID** that the redirect threads can check with `kill(pid, 0)`. This is necessary because the grandchild runs on the host and its PID is invisible inside PID namespaces.

**Lifecycle:**

1. Dispatcher forks sentinel (same PID namespace as dispatcher)
2. Sentinel opens `heartbeat.fifo` with `O_RDONLY` (blocking, waits for fork child's writer)
3. Sentinel reads heartbeat bytes in a loop: `while(read(fd, buf, sizeof(buf)) > 0) {}`
4. Fork child stops writing heartbeat (grandchild exited) → sentinel's `read()` returns 0 (EOF)
5. Sentinel calls `_exit(0)` → becomes zombie
6. Reaper thread (in dispatcher) calls `waitpid(sentinel_pid)` → removes from process table
7. Redirect threads: `kill(sentinel_pid, 0)` returns -1 → loops exit

The reaper thread is critical: without it, the sentinel becomes a zombie, and `kill(zombie_pid, 0)` returns 0 (zombies still exist in the process table). The redirect loops would never exit.

## Daemon and Child Lifecycle

The Portal daemon uses a **heartbeat monitoring thread** and **fork pattern** to ensure proper process isolation and resource cleanup:

```mermaid
flowchart LR
    Start([Daemon Starts]) --> Initialization

    subgraph Initialization["Daemon Initialization"]
        direction TB
        I1["Parse FIM_DAEMON_CFG<br/>and FIM_DAEMON_LOG"]
        I2["Create listen FIFO<br/>host.fifo or guest.fifo"]
        I3["Open FIFO<br/>O_RDONLY | O_NONBLOCK"]
        I4["Open dummy writer<br/>O_WRONLY to keep FIFO open"]
        I5["Spawn heartbeat monitor<br/>poll heartbeat.fifo 500ms"]

        I1 --> I2
        I2 --> I3
        I3 --> I4
        I4 --> I5
    end

    Initialization --> PollingLoop

    subgraph PollingLoop["Message Polling Loop"]
        direction TB
        P1["Read from listen FIFO<br/>non-blocking read"]
        P2{Bytes<br/>received?}
        P3["Parse JSON message<br/>validate schema"]
        P4["fork child process"]
        P5["Parent: continue loop<br/>Child: spawn subprocess"]

        P1 --> P2
        P2 -->|EAGAIN| P1
        P2 -->|Data| P3
        P3 --> P4
        P4 --> P5
        P5 --> P1
    end

    PollingLoop --> ChildProcess

    subgraph ChildProcess["Fork Child Lifecycle"]
        direction TB
        C1["Subprocess::spawn<br/>grandchild with callbacks"]
        C2["Write PID to pid.fifo"]
        C3["Start heartbeat writer<br/>1 byte / 100ms to heartbeat.fifo"]
        C4["Start signal monitor<br/>read signal.fifo<br/>kill grandchild, sig"]
        C5["child->wait<br/>block on grandchild"]
        C6["Stop heartbeat<br/>sentinel gets EOF"]
        C7["Write exit code<br/>to exit.fifo"]
        C8["_exit 0"]

        C1 --> C2
        C2 --> C3
        C3 --> C4
        C4 --> C5
        C5 --> C6
        C6 --> C7
        C7 --> C8
    end

    ChildProcess --> GrandchildProcess

    subgraph GrandchildProcess["Grandchild Execution"]
        direction TB
        G1["Open stdin.fifo<br/>dup2 to FD 0"]
        G2["Open stdout.fifo<br/>dup2 to FD 1"]
        G3["Open stderr.fifo<br/>dup2 to FD 2"]
        G4["Load environment<br/>from message"]
        G5["execve command"]

        G1 --> G2
        G2 --> G3
        G3 --> G4
        G4 --> G5
    end

    GrandchildProcess --> MonitorThread

    subgraph MonitorThread["Heartbeat Monitor"]
        direction TB
        M1["poll heartbeat.fifo<br/>POLLIN, 500ms timeout"]
        M2{Data<br/>arrived?}
        M3["Drain bytes<br/>read buf"]
        M4["Send SIGTERM<br/>to daemon"]

        M1 --> M2
        M2 -->|Yes| M3
        M3 --> M1
        M2 -->|Timeout/EOF| M4
    end

    MonitorThread --> Shutdown([Daemon Shutdown])

    style Initialization fill:#E3F2FD
    style PollingLoop fill:#FFF3E0
    style ChildProcess fill:#E8F5E9
    style GrandchildProcess fill:#FFE4B5
    style MonitorThread fill:#F3E5F5
    style Start fill:#90EE90
    style Shutdown fill:#FFB6C6
```

## FIFO Redirection

### Redirection Lifecycle

1. **Dispatcher creates FIFOs** - 7 FIFOs: `stdin.fifo`, `stdout.fifo`, `stderr.fifo`, `exit.fifo`, `pid.fifo`, `heartbeat.fifo`, `signal.fifo`
2. **Dispatcher sends request** - JSON message with FIFO paths to daemon
3. **Dispatcher forks sentinel** - Sentinel monitors `heartbeat.fifo`
4. **Dispatcher starts redirect threads** - Using `sentinel_pid` for liveness checks
5. **Redirect threads loop** - While `kill(sentinel_pid, 0) == 0` and I/O active
6. **Grandchild exits** - Fork child stops heartbeat → sentinel gets EOF → sentinel exits → reaper reaps → `kill()` returns -1 → threads exit
7. **Dispatcher reads exit code** - Via `exit.fifo`
8. **Dispatcher returns** - Exit code to shell

### Timeout Handling

All FIFO open operations use a 5-second timeout (configurable via `SECONDS_TIMEOUT`):

```cpp
int fd = ns_linux::open_with_timeout(
  path_fifo,
  std::chrono::seconds(5),
  O_RDONLY  // or O_WRONLY
);
```

If a FIFO cannot be opened within the timeout:

- Client returns an error
- Daemon logs and discards the request
- No zombie processes are created

## Communication Flow Diagram

Complete end-to-end communication flow showing all components and message paths:

```mermaid
sequenceDiagram
    participant Client as Dispatcher<br/>fim_portal
    participant Sentinel as Sentinel<br/>Process
    participant Daemon as Daemon<br/>portal_daemon
    participant Child as Fork Child<br/>child.hpp
    participant GChild as Grandchild<br/>Command

    Client->>Client: Create 7 FIFOs<br/>(stdin/stdout/stderr/exit/<br/>pid/heartbeat/signal)
    Client->>Client: Capture environment<br/>Build JSON message

    Client->>Daemon: Write JSON to<br/>daemon listen FIFO
    activate Daemon

    Daemon->>Daemon: Read + validate JSON
    Daemon->>Child: fork()
    activate Child
    Daemon-->>Daemon: Continue polling
    deactivate Daemon

    Child->>GChild: Subprocess::spawn() fork()
    activate GChild

    Note over Child,GChild: Concurrent after fork():<br/>Fork child continues to write PID<br/>Grandchild runs callback

    par Grandchild callback (concurrent)
        GChild->>GChild: open stdin.fifo O_RDONLY, dup2 FD 0<br/>open stdout.fifo O_WRONLY, dup2 FD 1<br/>open stderr.fifo O_WRONLY, dup2 FD 2<br/>(stdout/stderr block until<br/>dispatcher opens read ends)
    and Fork child continues
        Child->>Client: Write PID to pid.fifo
        Child->>Child: Start heartbeat writer<br/>(1 byte / 100ms to heartbeat.fifo)
        Child->>Child: Start signal monitor<br/>(read signal.fifo, forward via kill)
        Child->>Child: child->wait()<br/>(blocks until grandchild exits)
    and Dispatcher setup
        Client->>Client: Read PID from pid.fifo
        Client->>Client: Open signal.fifo O_WRONLY<br/>Store fd in G_SIGNAL_FD
        Client->>Sentinel: fork() sentinel
        activate Sentinel
        Sentinel->>Sentinel: open heartbeat.fifo O_RDONLY<br/>read loop (blocks on heartbeat)
        Client->>Client: Start reaper thread<br/>(waitpid sentinel)
        Client->>Client: Start 3 redirect threads<br/>using sentinel_pid
    end

    Note over Client,GChild: Redirect threads open stdin/stdout/stderr FIFOs<br/>which unblocks the grandchild's callback opens

    GChild->>GChild: execve(command)

    Note over Client,GChild: I/O forwarding active via FIFOs<br/>Signal forwarding via signal.fifo

    Client-->>Child: On signal: write(G_SIGNAL_FD, sig)
    Child-->>GChild: kill(grandchild_pid, sig)

    GChild->>GChild: Command exits
    deactivate GChild

    Child->>Child: wait() returns
    Child->>Child: Stop heartbeat<br/>(thread_heartbeat = {})

    Sentinel->>Sentinel: read() returns 0 (EOF)<br/>_exit(0)
    deactivate Sentinel

    Note over Client: Reaper: waitpid(sentinel)<br/>kill() returns -1<br/>Redirect threads exit

    Client->>Client: Close G_SIGNAL_FD

    Child->>Client: Write exit code<br/>to exit.fifo
    deactivate Child

    Client->>Client: Read exit code<br/>from exit.fifo
    Client->>Client: Return exit code
```

**Communication Phases:**

1. **Setup** (dispatcher): Create 7 FIFOs, capture environment, build JSON message
2. **Daemon Reception**: Send to listen FIFO, daemon reads and validates, forks child
3. **Concurrent startup** (three things happen in parallel after fork):
    - **Grandchild callback**: Opens stdio FIFOs and does dup2. The stdout/stderr opens (`O_WRONLY`) block until the dispatcher's redirect threads open the read ends
    - **Fork child**: Writes PID to pid.fifo, starts heartbeat writer and signal monitor threads, then blocks on `child->wait()`
    - **Dispatcher**: Reads PID, opens signal FIFO, forks sentinel (which opens heartbeat FIFO), starts reaper thread, starts 3 redirect threads (which open the stdio FIFO read/write ends, unblocking the grandchild)
4. **Execution**: Grandchild's callback completes, execve runs the command. I/O forwarded bidirectionally via FIFOs. Signals forwarded via signal FIFO
5. **Shutdown**: Grandchild exits → `wait()` returns → heartbeat stops → sentinel gets EOF → sentinel exits → reaper reaps → `kill()` returns -1 → redirect threads exit → dispatcher closes signal fd (fork child's signal thread gets EOF) → fork child writes exit code to exit.fifo → dispatcher reads exit code → returns to shell

## PID Namespace Compatibility

The portal system is designed to work with `--unshare-pid` where the dispatcher runs inside a PID namespace and the grandchild runs on the host. Host PIDs are invisible inside the namespace, so `kill(host_pid, 0)` returns `ESRCH`.

### Two heartbeat systems

| | Daemon heartbeat | Per-command heartbeat |
|---|---|---|
| **Writer** | Flatimage process (host) | Fork child (host) |
| **Reader** | Portal daemon | Sentinel process (container) |
| **FIFO** | `{mode}.heartbeat.fifo` | `heartbeat.fifo` per dispatcher PID |
| **Lifetime** | Entire sandbox session | One `fim_portal` invocation |
| **Purpose** | Keep daemon alive | Tell dispatcher when grandchild exited |
| **On stop** | Daemon SIGTERM → shutdown | Sentinel EOF → exit → redirect loops stop |

### Why a sentinel process?

The redirect threads in `fd.hpp` use `kill(ppid, 0)` to check if the target process is alive. This is a core utility used by both the portal dispatcher and the subprocess pipe system (`pipe.hpp`). Rather than modifying `fd.hpp`, the sentinel provides a same-namespace PID with the exact same lifetime as the grandchild:

- Sentinel alive = grandchild alive (heartbeat running)
- Sentinel dead = grandchild dead (heartbeat stopped, sentinel got EOF)

The sentinel is reaped by a concurrent reaper thread (`waitpid`) so that `kill()` returns -1 (not 0 for a zombie).
