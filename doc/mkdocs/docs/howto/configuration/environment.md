---
tags:
  - howto
  - environment
---

# Environment Variables

Control application behavior by setting environment variables in your FlatImage.

## Methods to Set Environment Variables

FlatImage supports three ways to pass environment variables to containerized applications, each with different precedence and use cases.

### Method 1: Runtime Environment Variables

Pass environment variables when executing the FlatImage:

```bash
# Single variable
FOO=bar ./app.flatimage fim-exec sh -c 'echo $FOO'
# Output: bar

# Multiple variables
FOO=bar BAZ=qux ./app.flatimage fim-exec sh -c 'echo $FOO $BAZ'
# Output: bar qux

# With exported variables
export MY_VAR=hello
./app.flatimage fim-exec sh -c 'echo $MY_VAR'
# Output: hello
```

**Characteristics:**
- Not persistent across runs
- Available to host shell before execution

### Method 2: Baked Environment Variables (fim-env)

Store environment variables permanently in the FlatImage binary:

```bash
# Add persistent variables
./app.flatimage fim-env add 'APP_MODE=production' 'LOG_LEVEL=info'

# Verify configuration
./app.flatimage fim-env list
# Output (one record per variable, sorted by name):
# env.list.0.name=APP_MODE
# env.list.0.value=production
# env.list.1.name=LOG_LEVEL
# env.list.1.value=info

# Variables are automatically available
./app.flatimage fim-exec sh -c 'echo $APP_MODE'
# Output: production
```

**Characteristics:**

- Overrides host's environment variables (Method 1)
- Stored in the binary's reserved space
- Persistent across container restarts

### Method 3: Container Default Variables

FlatImage automatically sets several variables for the container environment:

```bash
./app.flatimage fim-exec env | grep -E 'USER|HOME|SHELL|TERM|XDG'
# Output:
# USER=yourname
# HOME=/home/yourname
# SHELL=/bin/bash
# TERM=xterm
# XDG_RUNTIME_DIR=/run/user/1000
```

**Auto-configured variables:**
- `USER` - Username from container user configuration
- `HOME` - Home directory path
- `SHELL` - Shell path (typically `/bin/bash`)
- `TERM` - Terminal type (set to `xterm`)
- `XDG_RUNTIME_DIR` - Runtime directory for the user

**Characteristics:**
- Lowest precedence (overridden by all other methods)
- Automatically configured by FlatImage at launch (passed to bubblewrap as `--setenv` arguments)
- Based on user identity (UID/GID)

## Variable Precedence

When the same variable is set by multiple methods, this order determines which value wins:

```
1. fim-env baked variables
   ↓ overrides
2. Runtime environment
   ↓ overrides
3. Container defaults
```

**Example:**

```bash
# Container default variable
./app.flatimage fim-exec sh -c 'echo $USER'
# Output: user

# Environment
USER=foo ./app.flatimage fim-exec sh -c 'echo $USER'
# Output: foo

# Check the default
./app.flatimage fim-env set 'USER=bar'
USER=foo ./app.flatimage fim-exec sh -c 'echo $USER'
# Output: bar
```

### Define the Data Directory Location

To change the persistent data directory of FlatImage, store `FIM_DIR_DATA` with `fim-env add`:

```bash
./app.flatimage fim-env add 'FIM_DIR_DATA=/srv/appdata'
```

Another alternative is to set `FIM_DIR_DATA` explicitly, which overrides the `fim-env` stored value.

```bash
FIM_DIR_DATA=/mnt/usb/appdata ./app.flatimage fim-exec sh -c 'pwd'
```

It is also possible to use a path relative to the directory of the application, so moving the FlatImage moves the data directory with it.

```bash
./app.flatimage fim-env add 'FIM_DIR_DATA="$FIM_DIR_SELF"/.app.data.alt'
```

### Select the Root System

A FlatImage may carry several root systems, with one of them active. To run the application on another one without changing the active root, set `FIM_ROOT` to the root's name, as `fim-root system list` prints it:

```bash
FIM_ROOT=alpine-v3.21 ./app.flatimage fim-exec cat /etc/os-release
```

See the command [reference](../../reference/cmd/env.md) for how the variable resolves.

## Variable Expansion and Expressions

FlatImage expands the baked `fim-env` values with `wordexp` **on the host, each
time it launches** (when it reads the values to build the sandbox environment) —
not inside the container. So `$HOME` resolves to the host's `HOME` at launch and
`$(...)` command substitutions run on the host. These usually match the
container's view (same UID, same kernel), but the expansion is host-side.

### Basic Variable Expansion

```bash
# Store a variable reference (single quotes keep $HOME literal in the binary)
./app.flatimage fim-env add 'MY_HOME=$HOME'

# At each launch FlatImage expands $HOME host-side, then injects the result
./app.flatimage fim-exec sh -c 'echo $MY_HOME'
# Output: /home/yourname (host's HOME at launch time)
```

### Command Substitution

Execute commands during the host-side expansion:

```bash
# Store command expression
./app.flatimage fim-env add 'USER_INFO=$(id -u)'

# $(id -u) runs on the host when FlatImage expands the value at launch
./app.flatimage fim-exec sh -c 'echo "USER: $USER_INFO"'
# Output: USER: 1000

# More complex expressions
./app.flatimage fim-env add 'SYS_INFO=$(uname -r)'
./app.flatimage fim-exec sh -c 'echo "Kernel: $SYS_INFO"'
# Output: Kernel: 6.1.0-40-amd64
```

### Quoting Rules

There are two expansion moments: your interactive shell when you run `fim-env
add`, and FlatImage's host-side `wordexp` at each launch. Quoting controls the
first.

**Use single quotes to store the reference literally (expanded fresh each launch):**

```bash
# Correct - the literal "$HOME/data" is stored; FlatImage expands it host-side
# at every launch
./app.flatimage fim-env add 'MY_PATH=$HOME/data'

# fim-env list resolves references when printing, so it shows the *expanded*
# value -- not the literal "$HOME/data" that is actually stored
./app.flatimage fim-env list
# Output:
# env.list.0.name=MY_PATH
# env.list.0.value=/home/yourname/data

# Resolved at launch (re-expanded each time from the host's current $HOME)
./app.flatimage fim-exec sh -c 'echo $MY_PATH'
# Output: /home/yourname/data (host's HOME, expanded at launch)
```

**Double quotes let your current shell expand it once, hardcoding the value:**

```bash
# Your shell expands $HOME before fim-env ever sees it
./app.flatimage fim-env add "MY_PATH=$HOME/data"

# The expanded path is now baked in permanently
./app.flatimage fim-env list
# Output (host's path, now hardcoded):
# env.list.0.name=MY_PATH
# env.list.0.value=/home/yourname/data
```

Because `fim-env list` prints resolved values, single- and double-quoted entries
usually look identical there. The difference is *when* the value is fixed: a
single-quoted reference is stored literally and re-expanded on every launch (so it
follows the host's current `$HOME`), while a double-quoted one is frozen at `add`
time.

### Expression Examples

**Get current user ID:**

```bash
./app.flatimage fim-env add 'UID_INFO="$(id -u)"'
./app.flatimage fim-exec sh -c 'echo $UID_INFO'
```

**Get timestamp:**

```bash
./app.flatimage fim-env add 'BOOT_DATE="$(date +%Y-%m-%d)"'
./app.flatimage fim-exec sh -c 'echo "Boot date: $BOOT_DATE"'
```

**Compute derived values:**

```bash
./app.flatimage fim-env add 'CORES="$(nproc)"'
./app.flatimage fim-exec sh -c 'echo "CPU cores: $CORES"'
```

**Multi-line output:**

```bash
./app.flatimage fim-env add 'DISTRO="$(cat /etc/os-release | grep PRETTY_NAME | cut -d= -f2)"'
./app.flatimage fim-exec sh -c 'echo $DISTRO'
```

## Managing Variables

### View All Variables

```bash
# List all configured variables
./app.flatimage fim-env list

# View specific variable
./app.flatimage fim-exec sh -c 'echo $MY_VAR'
```

### Add Variables

```bash
# Add single variable
./app.flatimage fim-env add 'NEW_VAR=value'

# Add multiple variables
./app.flatimage fim-env add 'VAR1=val1' 'VAR2=val2' 'VAR3=val3'
```

### Update Variables

```bash
# Use 'add' to update existing variables
./app.flatimage fim-env add 'EXISTING_VAR=new_value'
```

### Replace All Variables

```bash
# Clear and set new configuration
./app.flatimage fim-env set 'ENV=production' 'DEBUG=false'
```

### Delete Variables

```bash
# Delete specific variables (a key that is not stored is an error)
./app.flatimage fim-env del ENV DEBUG

# Delete all variables
./app.flatimage fim-env clear
```

## Learn More

- [fim-env](../../reference/cmd/env.md) - Complete fim-env command documentation
- [fim-exec](../../reference/cmd/exec.md) - Execute commands with environment variables
- [Configuration](../../reference/configuration/user-identity.md) - User identity and environment setup