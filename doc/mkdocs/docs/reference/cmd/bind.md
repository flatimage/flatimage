---
tags:
  - reference
  - bindings
---

# Bind Host Paths

A binding makes one path from the host — a directory, a file, or a device — visible inside the container, at a path of your choosing and with the access you grant it. Bindings are stored inside the FlatImage file, so they travel with the application, and they are applied to the container on every launch.

## Binding Token

One binding is one token, `<src>:<dst>:<mode>`, with exactly two colons and no empty part.

| Part | Meaning |
|---|---|
| `<src>` | The path on the host |
| `<dst>` | The path it appears at inside the container.
| `<mode>` | `ro`, `rw`, or `dev`, matched case-insensitively |

The three modes:

- **`ro`** — the application reads the path, and writes to it fail.
- **`rw`** — the application reads and writes the path, and what it writes lands on the host. A deletion inside the container deletes the host's file.
- **`dev`** — the path is a device node, and the application drives the device behind it.

Both paths are shell-expanded at launch, so `$HOME` in a token resolves to the home directory of whoever runs the application, on whichever machine they run it. Quote the token when configuring it, so that the configuring shell leaves the variable intact:

```bash
./app.flatimage fim-bind add '$HOME/Music:/Music:ro'
```

A source that is absent at launch is skipped, and the container starts without it. A path with a literal `:` in it has no representation in this token, which follows Docker's convention.

## Commands

The commands govern the list of bindings the container is launched with: which host paths it carries, where they land, and their operation mode.

```txt
fim-bind
├── add <src:dst:mode>...          Append bindings to the list
├── set <src:dst:mode>...          Replace the list with these bindings
├── del <index>                    Remove the binding at an index
├── list [--format=<plain|json>]   Print the configured bindings
└── clear                          Empty the list
```

**Adding Bindings**

Takes one or more arguments and appends them to the list, keeping the previous ones. Each new binding lands at the end, which is where its index comes from.

```bash
./app.flatimage fim-bind add /dev/video0:/dev/video0:dev
./app.flatimage fim-bind add '$HOME/Music:/Music:ro' '$HOME/Documents:/Documents:rw'
```

**Replacing the Bindings**

Takes one or more arguments and makes them the whole list, so the bindings configured before it are gone.

```bash
./app.flatimage fim-bind set /etc/resolv.conf:/etc/resolv.conf:ro '$HOME:/home:rw'
```

**Deleting a Binding**

Takes the index of one binding, as printed by `list`, and removes it. The bindings after it move up to fill the gap, so their indices change. An index past the end of the list is an error: `No element with index '<index>' found`.

```bash
./app.flatimage fim-bind del 1
```

**Listing the Bindings**

Prints the bindings in [Shout](../../architecture/cli.md) form by default, and as JSON under `--format=json`. An empty list prints zero bytes. The index in each key is the one `del` takes.

```bash
$ ./app.flatimage fim-bind list
bind.list.0.dst=/dev/video0
bind.list.0.src=/dev/video0
bind.list.0.type=dev
bind.list.1.dst=/Music
bind.list.1.src=$HOME/Music
bind.list.1.type=ro
```

`--format=json` carries the same bindings as an array of records:

```bash
$ ./app.flatimage fim-bind list --format=json
[
  {
    "src": "/dev/video0",
    "dst": "/dev/video0",
    "type": "dev"
  },
  {
    "src": "$HOME/Music",
    "dst": "/Music",
    "type": "ro"
  }
]
```

The stored source is printed as it was configured, unexpanded: `$HOME/Music` is what the container expands at launch.

**Clearing the Bindings**

Empties the list, so the container is launched with the permissions alone.

```bash
./app.flatimage fim-bind clear
```

## Examples

**A Webcam**

The device node the application opens, at the same path it expects it on:

```bash
./app.flatimage fim-bind add /dev/video0:/dev/video0:dev
```

**A Read-Only Music Library**

The library is readable inside the container, and writes to it fail. The token is quoted so that `$HOME` reaches the FlatImage intact, and expands to the home directory at runtime:

```bash
./app.flatimage fim-bind add '$HOME/Music:/Music:ro'
./app.flatimage fim-exec ls /Music
```

**A Read-Write Project Directory**

The editor inside the container writes to the project on the host:

```bash
./app.flatimage fim-bind add '$HOME/projects/myapp:/workspace:rw'
./app.flatimage fim-exec vim /workspace/main.cpp
```

**Several Bindings at Once**

`add` and `set` both take as many tokens as you pass them:

```bash
./app.flatimage fim-bind add \
  '$HOME/Music:/Music:ro' \
  '$HOME/Documents:/Documents:rw' \
  /dev/video0:/dev/video0:dev
```

**Removing One Binding**

The index comes from `list`, and the list closes the gap afterwards:

```bash
$ ./app.flatimage fim-bind list
bind.list.0.dst=/dev/video0
bind.list.0.src=/dev/video0
bind.list.0.type=dev
bind.list.1.dst=/Music
bind.list.1.src=$HOME/Music
bind.list.1.type=ro

$ ./app.flatimage fim-bind del 1
$ ./app.flatimage fim-bind list
bind.list.0.dst=/dev/video0
bind.list.0.src=/dev/video0
bind.list.0.type=dev
```
