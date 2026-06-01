---
tags:
  - reference
  - bindings
---

# Bind Host Paths

## What is it?

The `fim-bind` command allows you to make specific files, directories, or devices from your host system available inside the FlatImage container. This is useful when you need access to specific resources that aren't covered by the standard [permission system](./perms.md).

**Use Cases:**

- Mount external storage or specific directories
- Access hardware devices not covered by standard permissions
- Share configuration files between host and container
- Provide read-only access to data

## How to Use

You can use `./app.flatimage fim-help bind` to get the following usage details:

```txt
fim-bind : Bind paths from the host to inside the container
Usage: fim-bind <add> <src>:<dst>:<mode>...
  <add> : Add one or more bindings
  <src:dst:mode> : Host path : container path : ro|rw|dev
Usage: fim-bind <set> <src>:<dst>:<mode>...
  <set> : Replace all bindings with one or more new ones
  <src:dst:mode> : Host path : container path : ro|rw|dev
Usage: fim-bind <del> <index>
  <del> : Deletes a binding with the specified index
  <index> : Index of the binding to erase
Usage: fim-bind <list>
  <list> : Lists current bindings
Usage: fim-bind <clear>
  <clear> : Removes all bindings
Note: Source / destination paths containing literal ':' are not supported
```

**Binding Token:**

Each binding is encoded as a single colon-separated token: `<src>:<dst>:<mode>`.

- `<src>` — host path
- `<dst>` — container path
- `<mode>` — one of `ro` (read-only), `rw` (read-write), `dev` (device)

`add` and `set` are variadic: pass any number of `<src>:<dst>:<mode>` tokens in one call.

### Bind a Device

Make hardware devices available inside the container:

```bash
# Bind a specific device
./app.flatimage fim-bind add /dev/video0:/dev/video0:dev
```

This makes `/dev/video0` (typically a webcam) accessible inside the container at the same path.

**Example: Access a custom USB device**

```bash
# Bind a USB device
./app.flatimage fim-bind add /dev/ttyUSB0:/dev/ttyUSB0:dev
```

### Bind a Read-Only Directory

Mount directories as read-only when you want to access files without risking modification:

```bash
# Bind your Music directory as read-only
./app.flatimage fim-bind add '$HOME/Music:/Music:ro'
```

**Important:** The single quotes around the token prevent immediate shell expansion. The `$HOME` variable will be expanded when the FlatImage runs, meaning:
- Each user gets their own Music directory mounted
- The binding adapts to different user environments automatically

**Example: Share a read-only data directory**

```bash
# Mount a shared data directory
./app.flatimage fim-bind add /mnt/shared-data:/data:ro

# Access it from the container
./app.flatimage fim-exec ls /data
```

### Bind a Read-Write Directory

Use read-write bindings when the container needs to modify host files:

```bash
# Bind your Documents folder with write access
./app.flatimage fim-bind add '$HOME/Documents:/Documents:rw'
```

The container can now read from and write to `~/Documents` through the `/Documents` path.

**Example: Working with project files**

```bash
# Mount your project directory
./app.flatimage fim-bind add '$HOME/projects/myapp:/workspace:rw'

# Edit files from the container
./app.flatimage fim-exec vim /workspace/main.cpp
```

**Warning:** Be cautious with read-write bindings. The container has full access to modify or delete files in the bound directory.

### Add Multiple Bindings at Once

Both `add` and `set` accept multiple tokens in one invocation:

```bash
# Add three bindings at once
./app.flatimage fim-bind add \
  '$HOME/Music:/Music:ro' \
  '$HOME/Documents:/Documents:rw' \
  /dev/video0:/dev/video0:dev
```

### Replace the Whole Set

Use `set` to overwrite the existing list with a new one (existing bindings are removed first):

```bash
# Replace all bindings with these two
./app.flatimage fim-bind set \
  /etc/resolv.conf:/etc/resolv.conf:ro \
  '$HOME:/home:rw'
```

### List Current Bindings

View all configured bindings:

```bash
./app.flatimage fim-bind list
```

**Example output** (default `plain` format — dotted `KEY=VALUE` under the `bind` namespace, keys lex-sorted):

```
bind.0.dst=/dev/video0
bind.0.src=/dev/video0
bind.0.type=dev
bind.1.dst=/Music
bind.1.src=$HOME/Music
bind.1.type=ro
bind.2.dst=/Documents
bind.2.src=$HOME/Documents
bind.2.type=rw
```

Pass `--format=json` for the namespaced JSON form (`{"bind":[{…}]}`, an array).

The output shows, for each binding:

- **Index** - The position (`bind.<N>.`) used to reference this binding (for deletion)
- **src** - The host path being bound
- **dst** - Where it appears in the container
- **type** - The binding type (ro, rw, or dev)

### Delete a Binding

Remove a binding using its index:

```bash
# Delete binding at index 1
./app.flatimage fim-bind del 1

# Verify it's removed
./app.flatimage fim-bind list
```

**Example:**

```bash
# Before deletion
./app.flatimage fim-bind list
bind.0.dst=/dev/video0
bind.0.src=/dev/video0
bind.0.type=dev
bind.1.dst=/Music
bind.1.src=$HOME/Music
bind.1.type=ro

# Delete the Music binding
./app.flatimage fim-bind del 1

# After deletion
./app.flatimage fim-bind list
bind.0.dst=/dev/video0
bind.0.src=/dev/video0
bind.0.type=dev
```

### Clear All Bindings

Remove every binding at once:

```bash
./app.flatimage fim-bind clear

# Verify
./app.flatimage fim-bind list
```

### Bindings vs Permissions

**When to use bindings:**

- Need access to specific paths not covered by permissions
- Want fine-grained control over what's accessible
- Need to mount paths at custom locations in the container
- Working with specific hardware devices

**When to use permissions:**

- Need common functionality (display, audio, network, etc.)
- Want simple, predefined access patterns
- Prefer standard behavior across different systems

**Example:** Instead of binding `/run/user/1000/pulse/native` manually, use the `audio` permission which handles this automatically.

### Tips and Best Practices

**Use Variable Expansion for Portability**

```bash
# Good - adapts to different users
./app.flatimage fim-bind add '$HOME/data:/data:ro'

# Less portable - hardcoded to specific user
./app.flatimage fim-bind add /home/john/data:/data:ro
```

**Prefer Read-Only When Possible**

```bash
# If you only need to read, use ro
./app.flatimage fim-bind add '$HOME/photos:/photos:ro'
```

This prevents accidental modification and improves security.

**Bind Only What You Need**

```bash
# Good - specific access
./app.flatimage fim-bind add '$HOME/Documents/work:/work-docs:ro'

# Overly broad - exposes everything
./app.flatimage fim-bind add '$HOME:/home:rw'
```

**Limitation: Colons in Paths**

Source or destination paths containing a literal `:` cannot be expressed in this token format. This matches docker's convention. If you have such a path, rename or symlink it first.

## How it Works

FlatImage uses [bubblewrap's](https://github.com/containers/bubblewrap) bind mount mechanisms to make host resources available in the container. When you create a binding:

1. The binding configuration is saved to the FlatImage binary
2. On startup, FlatImage passes the binding to bubblewrap
3. Bubblewrap creates the bind mount using Linux kernel facilities
4. The resource appears at the specified path inside the container

**Technical Details:**
- Read-only bindings use `--ro-bind`
- Read-write bindings use `--bind`
- Device bindings use `--dev-bind` which also sets up device nodes properly
- All bindings respect existing container security boundaries
