---
tags:
  - reference
  - environment
---

# Environment Variables

A variable stored in a FlatImage is set inside the container on every launch, for the application and everything it spawns. It is how an application is handed a configuration value — a locale, a library path, a cache directory — without wrapping the image in a launcher script.

## Variable Token

One variable is one `KEY=VALUE` token. The first `=` separates the key from the value, so the value may carry `=` of its own: `ARGS=--key=value` stores the key `ARGS` with the value `--key=value`.

The whole token is shell-expanded when the container is launched, the key as well as the value, and a token that fails to expand is applied as it was written. Quote the token with single quotes when configuring it, so the variable reaches the image intact and resolves on the machine that runs the application:

```bash
./app.flatimage fim-env add 'XDG_CACHE_HOME=$HOME/.cache'
```

A command substitution is evaluated the same way, on every launch: `PARENT=$(basename $PWD)` gives the application the directory it was started from.

## Commands

The commands govern the variables the container is launched with.

```txt
fim-env
├── add <KEY=VALUE>...            Store variables, keeping the stored ones
├── del <KEY>...                  Remove variables by key
├── set <KEY=VALUE>...            Replace the stored variables with these
├── list [--format=<plain|json>]  Print the stored variables
└── clear                         Remove every variable
```

**Adding Variables**

Takes one or more `KEY=VALUE` tokens and stores them alongside the ones already there. A key that is already stored takes the new value. A token with no `=` is rejected, and the stored variables stay as they are.

```bash
./app.flatimage fim-env add 'LANG=en_US.UTF-8' 'EDITOR=vim'
```

**Deleting Variables**

Takes one or more keys, without values, and removes them. A key that is not stored is an error, and the deletion is atomic: every key is validated before any is removed, so a single miss deletes nothing.

```bash
./app.flatimage fim-env del EDITOR
```

**Setting the Variables**

Takes one or more `KEY=VALUE` tokens and makes them the whole set, so the variables stored before it are gone. Every token is checked first, so a token with no `=` fails the command and leaves the stored variables untouched.

```bash
./app.flatimage fim-env set 'LANG=en_US.UTF-8' 'TERM=xterm-256color'
```

**Listing the Variables**

Prints the stored variables in [Shout](../../architecture/cli.md) form by default, and as JSON under `--format=json`. They come out sorted by key, and expanded as the launch will apply them. An image with no variables prints zero bytes.

```bash
$ ./app.flatimage fim-env list
env.list.0.name=EDITOR
env.list.0.value=vim
env.list.1.name=LANG
env.list.1.value=en_US.UTF-8
```

A variable's name is data, so it is a field of a record rather than a key:

```bash
$ ./app.flatimage fim-env list --format=json
[
  {
    "name": "EDITOR",
    "value": "vim"
  },
  {
    "name": "LANG",
    "value": "en_US.UTF-8"
  }
]
```

**Clearing the Variables**

Removes every variable, so the container launches with the environment its root filesystem and the runtime give it.

```bash
./app.flatimage fim-env clear
```

**Overriding FIM_DIR_DATA**

The `FIM_DIR_DATA` variable selects the data directory of FlatImage:

```bash
./app.flatimage fim-env add 'FIM_DIR_DATA="$FIM_DIR_SELF"/.app.data.alt'
```

The order of precedence is defined as follows:

- The process environment value of `FIM_DIR_DATA`.
- The stored `fim-env` value of `FIM_DIR_DATA`, shell-expanded at launch.
- The default `.{BINARY_NAME}.data` directory next to the binary.

An empty value in the process environment or in the stored entry yields an error.

See [Environment Variables](../environment.md) for every variable FlatImage reads and publishes.

**Overriding FIM_ROOT**

The `FIM_ROOT` variable is an override for the default root system:

```bash
./app.flatimage fim-env add 'FIM_ROOT=alpine-v3.21'
```

The order of precedence is defined as follows:

- The process environment value of `FIM_ROOT`, a name as `fim-root system list` prints it.
- The stored `fim-env` value of `FIM_ROOT`, shell-expanded at launch.
- The active root name stored in reserved space by the `fim-root system use` command.

An empty value in the process environment or in the stored entry is an error.

## Examples

**A Locale and an Editor**

```bash
./app.flatimage fim-env add 'LANG=en_US.UTF-8' 'EDITOR=vim'
./app.flatimage fim-exec env
```

**A Path That Follows the User**

The quotes keep `$HOME` intact through the configuring shell, and the container expands it for whoever runs the application:

```bash
./app.flatimage fim-env add 'XDG_CACHE_HOME=$HOME/.cache'
```

**A Value Carrying an Equals Sign**

```bash
$ ./app.flatimage fim-env add 'ARGS=--key=value'
$ ./app.flatimage fim-env list
env.list.0.name=ARGS
env.list.0.value=--key=value
```

**Replacing the Whole Set**

```bash
$ ./app.flatimage fim-env set 'LANG=C' 'TERM=xterm'
$ ./app.flatimage fim-env list
env.list.0.name=LANG
env.list.0.value=C
env.list.1.name=TERM
env.list.1.value=xterm
```
