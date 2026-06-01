---
tags:
  - reference
  - instances
---

# Multiple Instances

## What is it?

The `fim-instance` command allows you to manage and interact with multiple running instances of the same FlatImage container. Each instance is an independent containerized process that can be controlled separately, enabling parallel execution and inter-instance communication.

**Use Cases:**

- Running multiple instances of the same application simultaneously
- Executing commands in long-running background containers
- Testing different configurations in parallel instances
- Debugging running containers without stopping them
- Coordinating between multiple container instances

**Key Concept:** Instance IDs are **positional, not persistent**. `fim-instance list` enumerates the currently-running instances (those whose PID still exists), sorts them by PID, and numbers them `0, 1, 2, …`. The numbering is recomputed on every `list`, so an instance's ID can change as other instances start or stop — always re-run `list` before `exec`.

## How to Use

You can use `./app.flatimage fim-help instance` to get the following usage details:

```txt
fim-instance : Manage running instances
Usage: fim-instance <exec> <id> [args...]
  <exec> : Run a command in a running instance
  <id> : ID of the instance in which to execute the command
  <args> : Arguments for the 'exec' command
Example: fim-instance exec 0 echo hello
Usage: fim-instance <list>
  <list> : Lists current instances
```

### List Running Instances

Display all currently running FlatImage instances:

```bash
./app.flatimage fim-instance list
```

**Example output** (default `plain` format, dotted `KEY=VALUE` under the `instance` namespace):
```
instance.0.id=0
instance.0.name=2179490
instance.1.id=1
instance.1.name=2179708
```

Each instance record shows:

- **id** - Positional index (0, 1, 2, ...) into the PID-sorted list of running instances
- **name** - The instance directory name, which is the host PID of the container

Pass `--format=json` for the namespaced JSON form (`{"instance":[…]}`). When no
instances are running, `list` prints zero bytes.

### Execute Commands in an Instance

Run commands in a specific running instance:

```bash
# Execute command in instance 0
./app.flatimage fim-instance exec 0 echo "Hello from instance 0"

# Execute command in instance 1
./app.flatimage fim-instance exec 1 pwd
```

The command executes within the target instance's container environment, inheriting its filesystem state and user context.

### Basic Multi-Instance Example

Run multiple instances and interact with them:

```bash
# Start first instance in background
./app.flatimage fim-exec sleep 1000 &
[1] 2179490

# Start second instance in background
./app.flatimage fim-exec sleep 1000 &
[2] 2179708

# List running instances
./app.flatimage fim-instance list
instance.0.id=0
instance.0.name=2179490
instance.1.id=1
instance.1.name=2179708

# Check user in instance 0
./app.flatimage fim-instance exec 0 id -u
1000

# Verify process isolation
./app.flatimage fim-instance exec 0 ps aux
# Shows only processes from instance 0

./app.flatimage fim-instance exec 1 ps aux
# Shows only processes from instance 1
```

### Instance Lifecycle

Understanding how instances start and stop:

```bash
# Instance starts when you execute a command
./app.flatimage fim-exec sleep 100 &
# Instance 0 created with PID 12345

# Instance continues until the main process exits
./app.flatimage fim-instance exec 0 echo "Still running"
# Works while sleep is active

# Instance stops when main process terminates
kill 12345
# Instance 0 no longer exists

# Verify instance is gone
./app.flatimage fim-instance list
# Empty or shows other instances only
```

### Working with Instance IDs

Instance IDs are positional indices into the PID-sorted list of *currently
running* instances, recomputed on every `list`. They are **not** stable handles:
when an instance stops, the remaining instances are renumbered from 0.

```bash
# Start three instances (PIDs 12345, 12346, 12347)
./app.flatimage fim-exec sleep 100 &
./app.flatimage fim-exec sleep 100 &
./app.flatimage fim-exec sleep 100 &

# List them — numbered 0,1,2 in PID order
./app.flatimage fim-instance list
instance.0.id=0
instance.0.name=12345
instance.1.id=1
instance.1.name=12346
instance.2.id=2
instance.2.name=12347

# Stop the middle instance
kill 12346

# List again — the survivors are renumbered, no gap:
# what was id 2 (PID 12347) is now id 1
./app.flatimage fim-instance list
instance.0.id=0
instance.0.name=12345
instance.1.id=1
instance.1.name=12347

# A new instance is inserted in PID order and the whole set is renumbered
./app.flatimage fim-exec sleep 100 &   # PID 12348
./app.flatimage fim-instance list
instance.0.id=0
instance.0.name=12345
instance.1.id=1
instance.1.name=12347
instance.2.id=2
instance.2.name=12348
```

**Note:** Because IDs are reassigned every `list`, never cache an ID across
changes to the running set — list first, then `exec`.

## How it Works

FlatImage uses a dual-daemon architecture to enable inter-process communication between the host and running container instances.

**Technical Details:**

**Daemon System:**

FlatImage spawns two types of daemons:

1. **Host Daemon** (one per FlatImage execution)

   - Runs on the host system
   - Listens for commands from containers (via `fim_portal` inside the container)
   - Executes host commands and forwards I/O back to the container

2. **Guest Daemon** (one per container instance)

   - Runs inside each container instance
   - Listens for commands from the host (via `fim-instance exec`)
   - Executes commands within its container context
   - Forwards I/O back to the host via FIFOs

Both daemons are kept alive via heartbeat FIFOs. See [Portal Architecture](../../architecture/portal.md) for details.

**Command Flow:**

When you run `fim-instance exec 0 command`:

1. FlatImage binary identifies the target instance's guest daemon FIFO
2. FlatImage spawns `fim_portal` (the dispatcher) configured to talk to the guest daemon
3. Dispatcher creates 7 per-command FIFOs (stdin, stdout, stderr, exit, pid, heartbeat, signal)
4. Dispatcher sends JSON message to the guest daemon's listen FIFO
5. Guest daemon forks a child process that executes the command
6. I/O is forwarded between `fim_portal` and the child via FIFOs
7. Exit code is returned via the exit FIFO to the dispatcher
8. Dispatcher returns exit code to FlatImage binary, which displays output to user