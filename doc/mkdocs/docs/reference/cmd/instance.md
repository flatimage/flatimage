---
tags:
  - reference
  - instances
---

# Instances

## What is it?

The `fim-instance` command runs a command inside the FlatImage container that is
**already running** for the current data directory, via the portal. It does not start a
new container — it reuses the live one, executing your command in its namespaces,
filesystem state, and user context.

FlatImage allows **one running instance per data directory** (`FIM_DIR_DATA`) it
targets the single instance bound to the data directory it is invoked with. To
run several instances at once, give each its own `FIM_DIR_DATA` (see [Multiple
Instances](../../howto/instances/multiple-instances.md)).

**Use Cases:**

- Executing commands in a long-running background container
- Debugging a running container without stopping it
- Driving a containerized application from the host

## How to Use

Run `./app.flatimage fim-help instance` for the usage details:

```txt
fim-instance : Running instance commands
Usage: fim-instance <exec> [args...]
  <exec> : Run a command in the instance running on this data directory
  <args> : Command and arguments to run in the instance
Example: fim-instance exec echo hello
```

### Execute a command in the running instance

Start an instance in the background, then run commands in it:

```bash
# Start an instance in the background
./app.flatimage fim-exec sleep 1000 &

# Run a command in it
./app.flatimage fim-instance exec id -u
1000

# Inspect its processes
./app.flatimage fim-instance exec ps aux
```

The command runs within the instance's container environment, inheriting its filesystem
state and user context.

If no instance is running for the current data directory, the command fails:

```bash
./app.flatimage fim-instance exec echo hi
# No instance is running
```

### Multiple instances (separate data directories)

Because the lookup is scoped to the data directory, each instance is addressed by the
`FIM_DIR_DATA` it was launched with:

```bash
# Two instances, each on its own data directory — A as root, B as the host user
FIM_DIR_DATA=./data-a ./app.flatimage fim-exec --uid 0 --gid 0 sleep 1000 &
FIM_DIR_DATA=./data-b ./app.flatimage fim-exec sleep 1000 &

# Target instance A → root
FIM_DIR_DATA=./data-a ./app.flatimage fim-instance exec id -u
# 0

# Target instance B → host user
FIM_DIR_DATA=./data-b ./app.flatimage fim-instance exec id -u
# 1000
```

### Instance lifecycle

```bash
# An instance starts when you run a container-entry command
./app.flatimage fim-exec sleep 100 &

# It is reachable while the main process is alive
./app.flatimage fim-instance exec echo "still running"

# It is gone once the main process exits
kill %1
./app.flatimage fim-instance exec echo hi
# No instance is running
```

## How it Works

FlatImage uses a dual-daemon architecture for host↔container command execution.

**Daemon system:**

1. **Host daemon** (one per FlatImage execution) — runs on the host and executes host
   commands requested from inside the container (via `fim_portal`).
2. **Guest daemon** (one per container instance) — runs inside the instance and executes
   commands requested from the host (via `fim-instance exec`).

Both are kept alive via heartbeat FIFOs. See [Portal Architecture](../../architecture/portal.md).

**Command flow** — when you run `fim-instance exec <command>`:

1. FlatImage resolves the instance bound to the current data directory (the live PID registered under `host_data/work/`).
2. It spawns `fim_portal` (the dispatcher) configured to talk to that instance's guest daemon.
3. The dispatcher creates 7 per-command FIFOs (stdin, stdout, stderr, exit, pid, heartbeat, signal).
4. The guest daemon forks a child that runs the command; I/O is forwarded over the FIFOs.
5. The child's exit code is returned to the dispatcher, then to the FlatImage process.
