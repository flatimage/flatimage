---
tags:
  - howto
  - portal
  - instances
---

# Portal: Transparent Command Execution

Run commands between the host and container using the transparent portal mechanism and multi-instance system.

## What is the Portal?

The portal system enables bidirectional command execution between the host and container:

1. **Guest-to-Host**: Execute host commands from inside the container using `fim_portal`
2. **Host-to-Guest**: Execute container commands from the host using `fim-instance`

Both mechanisms preserve I/O streams and exit codes, making execution transparent.

## Basic Usage

### Guest-to-Host: Running Host Commands from Container

Inside the container, use `fim_portal` to run host commands:

```bash
# Enter the container
./app.flatimage

# Inside container - check if host has a command
[debian-bookworm] / > fim_portal sh -c 'command -v firefox'
# Output: /usr/bin/firefox

# The return code is also forwarded
[debian-bookworm] / > echo $?
# Output: 0

# Run host application
[debian-bookworm] / > fim_portal firefox

# Run with arguments
[debian-bookworm] / > fim_portal firefox https://example.com
```

### Host-to-Guest: Running Container Commands from Host

From the host, use `fim-instance exec` to run commands in the running container
instance. `fim-instance exec` does not start a new container — it attaches to the
one already running for the current data directory (one instance per data dir).

```bash
# Start a container instance in the background
./app.flatimage fim-exec sleep 1000 &

# Execute a command in it
./app.flatimage fim-instance exec sh -c 'echo "Hello from $FIM_ROOT_ACTIVE"'
# Output: Hello from debian-bookworm
```

## Quick Examples

### Guest-to-Host Examples

#### Check Host Environment

```bash
# Inside container
[debian-bookworm] / > fim_portal whoami
# Output: user

[debian-bookworm] / > fim_portal uname -r
# Output: 6.1.0-40-amd64

[debian-bookworm] / > fim_portal sh -c 'cat /etc/*-release'
# Output:
# NAME="Arch Linux"
# PRETTY_NAME="Arch Linux"
# ...
# LOGO=archlinux-logo
```

#### Use Host Tools

Edit container files with host editor:

```bash
# Edit container file with host vim
[debian-bookworm] / > fim_portal vim /tmp/container-file.txt

# Use host VS Code
[debian-bookworm] / > fim_portal code /workspace/project

# Open host browser
[debian-bookworm] / > fim_portal xdg-open https://example.com
```

### Host-to-Guest Examples

#### Inspect Running Container

```bash
# Start a long-running container
./app.flatimage fim-exec sleep 1000 &

# Check what's running inside
./app.flatimage fim-instance exec ps aux

# View container filesystem
./app.flatimage fim-instance exec ls -la /

# Check container environment
./app.flatimage fim-instance exec env
```

#### Run Commands in Running Container

```bash
# Start container in background
./app.flatimage fim-exec sleep 1000 &

# Run commands in the running container
./app.flatimage fim-instance exec ls /usr/bin

# Check container environment
./app.flatimage fim-instance exec env | head -5

# Verify a binary exists
./app.flatimage fim-instance exec which bash
```

## I/O Redirection

Both portal directions support standard I/O redirection:

### Guest-to-Host I/O

```bash
# Pipe to host command
[debian-bookworm] / > echo "test" | fim_portal cat
test

# Redirect output
[debian-bookworm] / > fim_portal echo "data" > /tmp/output.txt

# Redirect error
[debian-bookworm] / > fim_portal some-command 2> /tmp/errors.txt

# Pipe between container and host
[debian-bookworm] / > cat /container/data.txt | fim_portal grep pattern
```

### Host-to-Guest I/O

```bash
# Pipe to container command
echo "test data" | ./app.flatimage fim-instance exec grep test
test data

# Redirect output from container
./app.flatimage fim-instance exec cat /etc/os-release > container-info.txt

# Redirect error output
./app.flatimage fim-instance exec failing-command 2> errors.log

# Chain commands
./app.flatimage fim-instance exec cat /data.txt | sort | uniq > processed.txt
```

## Exit Codes

Both mechanisms preserve exit codes from executed commands:

### Guest-to-Host Exit Codes

```bash
# Successful command
[debian-bookworm] / > fim_portal true
[debian-bookworm] / > echo $?
0

# Failed command
[debian-bookworm] / > fim_portal false
[debian-bookworm] / > echo $?
1
```

### Host-to-Guest Exit Codes

```bash
# Successful command
./app.flatimage fim-instance exec true
echo $?
0

# Failed command
./app.flatimage fim-instance exec false
echo $?
1
```

## Learn More

- [Architecture: Portal](../../architecture/portal.md) - Technical details of portal system
- [fim-instance](../../reference/cmd/instance.md) - Complete instance management documentation
- [fim-exec](../../reference/cmd/exec.md) - Execute commands inside the container (use `--uid 0 --gid 0` for root)
- [fim-root](../../reference/cmd/root.md) - Manage root systems (builder passthrough + system list/use/show)