---
tags:
  - reference
  - exec
---

# Execute Commands

## What is it?

The `fim-exec` command executes programs inside the FlatImage container. By default it runs as your current user, but you can override the UID and GID with the `--uid` and `--gid` flags.

**Use Cases:**

- Running GUI applications (browsers, editors, games)
- Executing command-line tools and utilities
- Testing software in an isolated environment
- Running scripts and automated tasks
- Accessing containerized development tools
- Launching applications with access to your home directory (when permitted)
- Running commands as root (`--uid 0 --gid 0`) for system administration

**Related commands:**

- `fim-root` - Manages root systems (`builder` passthrough + `system list/use/show`) — see [fim-root](root.md). To run a command as root inside the container, use `fim-exec --uid 0 --gid 0 <program>`.

## How to Use

You can use `./app.flatimage fim-help exec` to get the following usage details:

```txt
fim-exec : Executes a command inside the container
Usage: fim-exec [--uid <uid>] [--gid <gid>] <program> [args...]
  <--uid> : Run with the specified user ID (e.g., --uid 0 for root)
  <--gid> : Run with the specified group ID (e.g., --gid 0 for root)
  <program> : Name of the program to execute, it can be the name of a binary or the full path
  <args...> : Arguments for the executed program
Example: fim-exec echo -e "hello\nworld"
Example: fim-exec --uid 0 --gid 0 id
```

### Running Commands

Execute any program installed in the container:

```bash
# Run a simple command
./app.flatimage fim-exec echo "Hello from FlatImage"
# Output: Hello from FlatImage

# Run with arguments
./app.flatimage fim-exec ls -la /usr/bin

# Execute a script (requires home and/or media permissions)
./app.flatimage fim-exec bash myscript.sh
```

### Running as Root

Use `--uid` and `--gid` to run commands with specific user/group IDs:

```bash
# Run as root
./app.flatimage fim-exec --uid 0 --gid 0 id
# Output: uid=0(root) gid=0(root)

# Run as root and check whoami
./app.flatimage fim-exec --uid 0 --gid 0 whoami
# Output: root

# Only override UID (GID stays as your host GID)
./app.flatimage fim-exec --uid 0 id
# Output: uid=0(root) gid=1000(yourgroup)

# Use a custom UID/GID
./app.flatimage fim-exec --uid 1234 --gid 5678 id
# Output: uid=1234 gid=5678
```

When running as UID 0, the container automatically:

- Sets the username to `root`
- Sets the home directory to `/root`
- Skips host home directory binding

### Using Shell Commands

Execute shell commands and pipelines:

```bash
# Run a shell command with -c
./app.flatimage fim-exec sh -c 'echo "Current user: $(whoami)"'
# Output: Current user: <your-username>

# Complex shell operations
./app.flatimage fim-exec bash -c 'for i in 1 2 3; do echo "Count: $i"; done'
# Output:
# Count: 1
# Count: 2
# Count: 3

# Pipelines and redirections
./app.flatimage fim-exec sh -c 'ls /usr/bin | grep python | head -5'
```

**Note:** When using shell commands with special characters, wrap them in single quotes and use the `-c` flag.

### Environment Variables

Commands executed with `fim-exec` inherit environment variables set with `fim-env`:

```bash
# Set environment variables
./app.flatimage fim-env add 'MY_VAR=test_value'

# Access in executed commands
./app.flatimage fim-exec sh -c 'echo $MY_VAR'
# Output: test_value

# Use in applications
./app.flatimage fim-exec myapp
# myapp can read MY_VAR environment variable
```

### Exit Codes

`fim-exec` preserves the exit code of the executed command:

```bash
# Successful command (exit code 0)
./app.flatimage fim-exec true
echo $?
# Output: 0

# Failed command (non-zero exit code)
./app.flatimage fim-exec false
echo $?
# Output: 1

# Command not found (exit code 127)
./app.flatimage fim-exec nonexistent-command
echo $?
# Output: 127
```

This allows proper integration with shell scripts and automation tools.

### Combining Multiple Commands

Execute complex command sequences:

```bash
# Sequential commands
./app.flatimage fim-exec sh -c 'cd /tmp && mkdir test && cd test && pwd'
# Output: /tmp/test

# Conditional execution
./app.flatimage fim-exec sh -c 'test -f /file.txt && echo "File exists" || echo "File not found"'

# Background processes
./app.flatimage fim-exec sh -c 'sleep 10 &'
```

### Standard Input/Output/Error

`fim-exec` properly handles standard streams:

```bash
# Standard input
echo "test input" | ./app.flatimage fim-exec cat
# Output: test input

# Redirect output
./app.flatimage fim-exec echo "log entry" > output.txt

# Redirect stderr
./app.flatimage fim-exec sh -c 'echo error >&2' 2> errors.txt

# Pipes
./app.flatimage fim-exec ls /usr/bin | head -10
```

## How it Works

`fim-exec` uses [bubblewrap](https://github.com/containers/bubblewrap) to execute commands inside a containerized environment.

**Technical Details:**

**User Identity Resolution:**

The UID and GID are resolved with the following priority:

1. **Command-line flags** (`--uid`, `--gid`) — highest priority
2. **Stored environment** — UID/GID set via `fim-env add 'UID=...'`
3. **Host user** — your current UID/GID from the system

```bash
# Priority 1: --uid flag takes precedence
./app.flatimage fim-exec --uid 0 id -u
# Output: 0

# Priority 2: Stored UID (if no --uid flag)
./app.flatimage fim-env add 'UID=5000'
./app.flatimage fim-exec id -u
# Output: 5000

# Priority 3: Host user (if nothing else set)
./app.flatimage fim-exec id -u
# Output: <your-uid>
```

**Command Resolution:**

When you execute `fim-exec program`:
1. FlatImage checks if `program` is an absolute path
2. If not, searches directories in the container's `$PATH`
3. Executes the first match found
4. Returns error (exit code 127) if not found
