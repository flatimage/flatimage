---
tags:
  - architecture
---

# Architecture Overview

## What is FlatImage?

FlatImage is a **single-file container system** for Linux. Everything—code, dependencies, configuration, and filesystems—is packaged into one executable. No installation required, no external files needed.

**Key Features:**

- 📦 **Single file** - One executable contains everything
- 🔒 **Sandboxed** - Secure isolation with granular permissions
- ⚙️ **Reconfigurable** - Change settings after build without recompiling
- 🗜️ **Compressed** - DwarFS compression for efficient storage
- 🔌 **Integrated** - Desktop integration, portal IPC, Wine/Proton support

## Architecture Modules

FlatImage is organized into distinct modules, each handling a specific responsibility:

```mermaid
graph TB
    User[User] --> Boot[Boot Module]
    Boot --> Config[Config Module]
    Config --> FS[Filesystems Module]
    Config --> Portal[Portal Module]
    Config --> DB[DB Module]

    FS --> Janitor[Janitor Module]
    Portal --> Subprocess[Subprocess Module]

    Config --> Sandbox[Sandbox Module]
    Sandbox --> Container[Sandboxed Container]

    DB -.reads/writes.-> Reserved[Reserved Space]

    style Boot fill:#90EE90
    style Config fill:#87CEEB
    style Container fill:#FFB6C6
```

## 1. Boot Module

The boot module is the **entry point** for FlatImage execution. It handles initial setup and binary relocation.

```mermaid
flowchart LR
    A[User executes<br/>FlatImage] --> B{Appended<br/>data present?}
    B -->|Yes| C[Extract tools to /tmp<br/>exec fim_boot]
    B -->|No, already fim_boot| D[Set metadata<br/>env vars]
    C --> D
    D --> F[Initialize<br/>configuration]
    F --> G[Continue to<br/>main boot]

    style A fill:#90EE90
    style G fill:#87CEEB
```

**Responsibilities:**

- Initialize logging system
- Set version/commit metadata
- Extract embedded tools and re-exec `fim_boot` when appended data is present
  (gated on file size vs. ELF size, **not** on the binary's location)
- Calculate filesystem offsets in binary

## 2. Config Module

The config module is the **central configuration object** that contains all runtime settings. Every other module depends on this.

```mermaid
graph LR
    Config[Config Module] --> Path[Path]
    Config --> Logs[Logs]
    Config --> Flags[Flags]
    Config --> ModuleConfig[Module Configs]

    Path --> Dirs[Directories<br/>/tmp/fim/...]
    Path --> Files[Files<br/>bashrc, passwd]
    Path --> Bins[Binaries<br/>bash, portal, janitor]

    Logs --> BootLog[boot.log]
    Logs --> FuseLogs[fuse/*.log]
    Logs --> PortalLogs[daemon/*.log]

    Flags --> Casefold[Casefold<br/>on/off]
    Flags --> Overlay[Overlay Type<br/>unionfs/overlayfs/builtin]

    ModuleConfig --> FSConfig[Filesystem<br/>Controller Config]
    ModuleConfig --> PortalConfig[Portal<br/>Daemon Config]

    style Config fill:#FFD700
```

**Responsibilities:**

- Define all filesystem paths (`FIM_DIR_*`)
- Configure logging for all subsystems
- Read flags from reserved space (casefold, overlay type)
- Set up module configurations
- Extract embedded binaries to `/tmp/fim/.../bin/`
- Set environment variables

## 3. Reserved Space Module

Reserved space is a **configuration storage area** embedded in the ELF binary. This enables post-build reconfiguration.

```mermaid
graph TD

    Binary[FlatImage Binary] --> ELF[ELF Header<br/>+ Code]
    ELF --> Reserved[Reserved Space<br/>~4 MB]
    Reserved --> DwarFS[DwarFS<br/>Layers]

    Reserved --> Perms[Permissions]
    Reserved --> Boot[Boot Command]
    Reserved --> Env[Environment]
    Reserved --> Bind[Bind Mounts]
    Reserved --> Desktop[Desktop Config]
    Reserved --> Icon[Icon]
    Reserved --> Other[Options, Overlay,<br/>Unshare, Capsules, Root]

    style Reserved fill:#FFA500
```

**Responsibilities:**

- Store configuration data in the binary
- Provide read/write functions for configuration
- Validate space constraints at compile-time
- Enable `fim-*` commands to modify binary

**Configuration Components:**

- **Permissions** - Permission bitfield
- **Boot Command** - Default command
- **Environment** - Custom env vars
- **Bind Mounts** - Host-guest mounts
- **Icon** - PNG icon data
- **Desktop** - Desktop integration
- **Options** - Runtime options bitfield (casefold, notify)
- **Overlay** - Overlay backend selector (builtin/overlayfs/unionfs)
- **Unshare** - Namespace unshare bitfield (user, ipc, pid, net, uts, cgroup)
- **Capsules** - Host driver capsule bitfield (gpu, audio)
- **Root** - Active root system name (e.g., "debian-bookworm")

## 4. DB Module

The DB module provides safe wrappers around reserved space for complex configurations stored as JSON.

```mermaid
graph TB
    Commands[fim-* Commands] --> DB[DB Module]

    DB --> BootDB[db/boot.hpp]
    DB --> EnvDB[db/env.hpp]
    DB --> BindDB[db/bind.hpp]
    DB --> DesktopDB[db/desktop.hpp]
    DB --> CapsuleDB[db/capsule.hpp]
    DB --> PortalDB[db/portal/]

    BootDB -.reads/writes.-> Reserved[Reserved Space]
    EnvDB -.reads/writes.-> Reserved
    BindDB -.reads/writes.-> Reserved
    DesktopDB -.reads/writes.-> Reserved

    style DB fill:#87CEEB
```

**Responsibilities:**

- Serialize/deserialize configuration to JSON
- Provide high-level APIs for configuration management
- Abstract away reserved space offsets
- Validate configuration data

## 5. Filesystems Module

The filesystems module **mounts and manages** the layered filesystem stack that provides the container's root.

```mermaid
graph TB
    Controller[Filesystem Controller] --> Mount1[Mount DwarFS Layers]
    Controller --> Mount2[Mount Overlay]
    Controller --> Mount3[Mount CIOPFS<br/>optional]
    Controller --> Spawn[Spawn Janitor]

    Mount1 --> Layer0[Layer 0<br/>Base]
    Mount1 --> Layer1[Layer 1<br/>Committed]
    Mount1 --> LayerN[Layer N<br/>External]

    Mount2 --> Union{Overlay Type?}
    Union -->|unionfs| UnionFS[UnionFS-FUSE]
    Union -->|overlayfs| OverlayFS[FUSE-OverlayFS]
    Union -->|builtin| Native[Native Overlay]

    Mount3 --> CIOPFS[Case-Insensitive<br/>Layer]

    Layer0 --> Merged[Merged Root<br/>Filesystem]
    Layer1 --> Merged
    LayerN --> Merged
    UnionFS --> Merged
    OverlayFS --> Merged
    Native --> Merged
    CIOPFS --> Merged

    style Controller fill:#FFD700
    style Merged fill:#90EE90
```

**Responsibilities:**

- Mount DwarFS compressed layers
- Set up overlay filesystem (writable layer)
- Optionally mount CIOPFS for case-insensitivity
- Coordinate filesystem lifecycle
- Spawn janitor for cleanup

**Layer Stack:**
```
┌─────────────────────┐
│ CIOPFS (optional)   │ ← Case-insensitive
├─────────────────────┤
│ Overlay (writable)  │ ← Changes go here
├─────────────────────┤
│ Layer N             │ ← External/committed
│ Layer 1             │ ← Committed
│ Layer 0             │ ← Base
└─────────────────────┘
```

## 6. Janitor Module

The janitor is a **cleanup daemon** that ensures filesystems are properly unmounted if the parent process crashes.

```mermaid
sequenceDiagram
    participant Parent as FlatImage Process
    participant Janitor as Janitor Daemon
    participant FS as Mounted Filesystems

    Parent->>Janitor: spawn(parent_pid, mountpoints)
    Janitor->>Janitor: Store parent PID

    loop Monitor
        Janitor->>Parent: Check if alive (kill pid 0)
        Parent-->>Janitor: Still alive
    end

    Note over Parent: Process crashes

    Janitor->>Parent: Check if alive
    Parent-->>Janitor: No response

    Janitor->>FS: Unmount all filesystems
    FS-->>Janitor: Unmounted
    Janitor->>Janitor: Exit
```

**Responsibilities:**

- Monitor parent process health
- Unmount filesystems on parent death
- Prevent stale FUSE mounts
- Log cleanup operations

**Why It's Needed:**

- If FlatImage crashes, FUSE mounts remain
- Stale mounts can cause system issues
- Janitor ensures clean cleanup

## 7. Portal Module

The portal module provides **IPC between host and container** using FIFO-based message passing. It is designed to work across PID namespaces (`--unshare-pid`) using heartbeat FIFOs for liveness detection and signal FIFOs for cross-namespace signal forwarding.

```mermaid
graph TB
    subgraph HostDaemon["Portal Daemon (Host Mode)"]
        HostHB["Heartbeat Monitor<br/>poll host.heartbeat.fifo"]
        HostLoop["Loop: Poll daemon.host.fifo<br/>for JSON requests"]
        HostFork["Fork child process"]
        HostExec["Execute on host<br/>with I/O via FIFOs"]

        HostHB -.keeps alive.-> HostLoop
        HostLoop -->|Request received| HostFork
        HostFork --> HostExec
        HostExec -.Return to loop.-> HostLoop
    end

    subgraph GuestDaemon["Portal Daemon (Guest Mode)"]
        GuestHB["Heartbeat Monitor<br/>poll guest.heartbeat.fifo"]
        GuestLoop["Loop: Poll daemon.guest.fifo<br/>for JSON requests"]
        GuestFork["Fork child process"]
        GuestExec["Execute in container<br/>with I/O via FIFOs"]

        GuestHB -.keeps alive.-> GuestLoop
        GuestLoop -->|Request received| GuestFork
        GuestFork --> GuestExec
        GuestExec -.Return to loop.-> GuestLoop
    end

    FimPortal["fim_portal<br/>Inside Container"]
    FimInstance["fim-instance exec<br/>On Host"]

    FimPortal -->|Send JSON request| HostLoop
    HostExec -->|7 FIFOs: stdio + exit +<br/>pid + heartbeat + signal| FimPortal

    FimInstance -->|Send JSON request| GuestLoop
    GuestExec -->|7 FIFOs: stdio + exit +<br/>pid + heartbeat + signal| FimInstance

    style HostDaemon fill:#E8F5E9
    style GuestDaemon fill:#E3F2FD
    style FimPortal fill:#FFF3E0
    style FimInstance fill:#FFF3E0
```

**Responsibilities:**

- Enable host-container command execution
- Redirect stdin/stdout/stderr between processes
- Forward signals via signal FIFO (works across PID namespaces)
- Monitor daemon liveness via heartbeat FIFOs
- Fork sentinel process for redirect thread liveness checks

**How It Works:**

1. **Daemon** listens on FIFO for requests, monitored by heartbeat
2. **Dispatcher** sends JSON request with 7 FIFO paths to daemon
3. **Daemon** forks child process to execute command
4. **Child** redirects I/O through FIFOs, writes heartbeat, monitors signal FIFO
5. **Dispatcher** forks sentinel (monitors heartbeat), starts redirect threads
6. **Exit code** returned via FIFO after grandchild exits

**Use Cases:**

- Execute host commands from container (`fim_portal`)
- Execute container commands from host (`fim-instance exec`)
- Multi-instance communication

## 8. Subprocess Module

The subprocess module provides **process management utilities** for spawning and controlling child processes.

```mermaid
graph LR
    Subprocess[Subprocess Builder] --> Args[with_args]
    Subprocess --> Env[with_var]
    Subprocess --> Log[with_log_file]
    Subprocess --> Cwd[with_cwd]

    Args --> Spawn{spawn}
    Env --> Spawn
    Log --> Spawn
    Cwd --> Spawn

    Spawn --> Child[Child Process<br/>Handle]

    Child --> PID[get_pid]
    Child --> Wait[wait]
    Child --> Kill[kill]
    Child --> Running[is_running]

    style Subprocess fill:#87CEEB
    style Child fill:#90EE90
```

**Responsibilities:**

- Build process execution configuration
- Fork and exec child processes
- Manage process lifetime
- Provide process control (kill, wait, status)

**Key Features:**

- Builder pattern for configuration
- RAII process management
- Signal handling
- Log file redirection

**Used By:**

- Portal daemon (spawning commands)
- Filesystem controller (spawning janitor)
- FUSE mounts (spawning dwarfs, overlayfs, etc.)

## 9. Sandbox Module

The sandbox module provides an **abstract base class** with a Bubblewrap backend that creates the sandboxed container environment. The `Sandbox` base class defines shared lifecycle (`start()`) and virtual primitives. The `Bwrap` backend implements these using bubblewrap CLI arguments.

```mermaid
graph TB
    subgraph Input["Input Configuration"]
        Perms[Permissions Bitfield<br/>HOME, GPU, NETWORK, etc.]
        User[User Data<br/>uid/gid, name, home, shell]
        Binds[Bind Mounts<br/>RO/RW/DEV]
        Env[Environment Variables]
        Overlay[Overlay Config<br/>layers, upper, work]
    end

    subgraph SandboxClass["Sandbox::start()"]
        direction TB
        MountFS["Mount Filesystems<br/>DwarFS + Overlay"]
        ConfigUser["Configure User<br/>uid/gid, home, shell"]
        ApplyEnv["Apply Environment"]
        BackendSetup["Backend setup()<br/>system binds, portal config"]
        ApplyPerms["Apply Permissions<br/>Loop through bitfield"]
        ApplyBinds["Apply Custom Bindings"]
        ApplyUnshares["Apply Unshares<br/>pid, net, ipc, etc."]
        StartHeartbeat["Start Heartbeats<br/>host + guest daemon"]
        StartPortal["Start Host Portal<br/>Daemon"]
        BackendRun["Backend run()<br/>launch bwrap"]

        MountFS --> ConfigUser
        ConfigUser --> ApplyEnv
        ApplyEnv --> BackendSetup
        BackendSetup --> ApplyPerms
        ApplyPerms --> ApplyBinds
        ApplyBinds --> ApplyUnshares
        ApplyUnshares --> StartHeartbeat
        StartHeartbeat --> StartPortal
        StartPortal --> BackendRun
    end

    subgraph BwrapBackend["Bwrap Backend"]
        direction TB
        BuildArgs["Build bwrap CLI args<br/>--bind, --dev-bind, --ro-bind<br/>--setenv, --uid, --gid"]

        SpawnPortal["Spawn Guest Daemon:<br/>nohup daemon & disown"]

        ExecCommand["Execute Command:<br/>bash -c 'program args'"]

        BuildArgs --> SpawnPortal
        SpawnPortal --> ExecCommand
    end

    Perms --> ApplyPerms
    User --> ConfigUser
    Binds --> ApplyBinds
    Env --> ApplyEnv
    Overlay --> BackendSetup

    BackendRun --> BwrapBackend

    style SandboxClass fill:#FFE4B5
    style BwrapBackend fill:#E8F5E9
    style Input fill:#E3F2FD
```

**Responsibilities:**

- Abstract sandbox lifecycle (`start()` → `setup()` → `run()`)
- Apply permission-based filesystem binds
- Configure container namespaces (including PID unshare)
- Set user/group identity
- Apply environment variables
- Start portal heartbeats and host daemon
- Execute command in sandbox via backend

**Isolation:**

- Default: Full isolation, no host access
- Opt-in: Each permission grants specific access
- Namespaces: Separate mount, IPC, network, and optionally PID spaces

## Module Interaction Flow

Here's how the modules work together during a typical FlatImage execution:

```mermaid
sequenceDiagram
    participant User
    participant Boot
    participant Config
    participant Reserved
    participant DB
    participant FS as Filesystems
    participant Janitor
    participant Portal
    participant Sandbox
    participant Container

    User->>Boot: Execute FlatImage
    Boot->>Boot: Relocate to /tmp
    Boot->>Config: Create configuration

    Config->>Reserved: Read flags (casefold, overlay)
    Reserved-->>Config: Return flags

    Config->>Config: Extract binaries to /tmp/fim
    Config->>Config: Set environment variables

    Boot->>DB: Parse command (fim-perms, fim-exec, etc.)

    alt Configuration Command
        DB->>Reserved: Write configuration
        Reserved-->>DB: Updated
        DB-->>User: Configuration saved
    else Container Command
        DB->>Sandbox: Sandbox::start()

        Sandbox->>FS: Initialize filesystem controller
        FS->>FS: Mount DwarFS layers
        FS->>FS: Mount overlay (unionfs/overlayfs/builtin)
        FS->>FS: Mount CIOPFS (if casefold)
        FS->>Janitor: Spawn janitor daemon
        Janitor-->>FS: Running

        Sandbox->>Sandbox: Configure user, environment, permissions
        Sandbox->>Sandbox: Backend setup() (system binds, portal config)

        Sandbox->>Portal: Start heartbeats + spawn host daemon
        Portal-->>Sandbox: Running

        Sandbox->>Container: Backend run() (launch bwrap)
        Container->>Portal: (Optional) Execute host commands
        Portal-->>Container: Command results
        Container-->>User: Exit code

        Sandbox->>FS: Destroy controller
        FS->>Janitor: Terminate
        FS->>FS: Unmount filesystems
    end
```

## Key Architectural Patterns

### 1. Central Configuration Object

The `FlatImage` struct in `config.hpp` acts as a **single source of truth** for all runtime configuration. Every module receives its configuration from this central object.

**Benefits:**

- Predictable initialization order
- No global state scattered across modules
- Easy to understand dependencies

### 2. Reserved Space for Persistence

Configuration is stored **inside the binary** rather than external files. This enables single-file portability while maintaining configurability.

**Benefits:**

- No external configuration files
- Configuration travels with binary
- Post-build reconfiguration

### 3. Layered Filesystem

Multiple **read-only compressed layers** with a **writable overlay** on top provides efficiency and flexibility.

**Benefits:**

- High compression ratios
- Incremental updates via layer commits
- Shared base layers
- Fast decompression

### 4. Process Isolation via Namespaces

Uses Linux **user namespaces** and **Bubblewrap** for unprivileged sandboxing with granular permissions.

**Benefits:**

- No root required
- Fine-grained access control
- Standard Linux isolation

### 5. FIFO-based IPC

The portal system uses **named pipes (FIFOs)** for simple, reliable host-container communication.

**Benefits:**

- Standard Unix IPC
- Full I/O redirection
- Signal forwarding
- No complex protocols