---
tags:
  - reference
  - cli
---

# CLI Reference

The tree below summarises every `fim-*` admin verb at a glance; the sections that follow document each command, its options, the closed-enum values it accepts, and the environment variables FlatImage reads and writes. For the reasoning behind each command's shape — why some take positionals and others take flags, why help and version are subcommands instead of global flags, why env vars are split into inputs and outputs — see [CLI Design](../architecture/cli.md).

```
app.flatimage [APP_ARGS...]                      Run the configured boot command (default: bash)
└── fim-<COMMAND>                                Admin verbs (gated on fim- prefix in argv[1])
    ├── fim-bind
    │   ├── add <src>:<dst>:<mode>...            Add one or more bindings (mode: ro|rw|dev)
    │   ├── set <src>:<dst>:<mode>...            Replace all bindings
    │   ├── del <index>                          Remove a binding by index
    │   ├── list                                 Print current bindings (numbered)
    │   └── clear                                Remove all bindings
    ├── fim-boot
    │   ├── set <command> [args...]              Set the boot command
    │   ├── show                                 Print the current boot command
    │   └── clear                                Reset to bash
    ├── fim-capsule
    │   ├── add <caps...>                        Enable host driver capsules (gpu|audio|all)
    │   ├── del <caps...>                        Disable capsules
    │   ├── set <caps...>                        Replace the active set
    │   ├── list                                 Print currently enabled capsules
    │   └── clear                                Disable all capsules
    ├── fim-desktop
    │   ├── manifest <set <json> | show | clear>            JSON config (one-shot setup)
    │   ├── integrations <set <items...> | show | clear>    Active set: subset of {entry, mimetype, icon}
    │   ├── entry <set <.desktop> | show | clear>           .desktop file content
    │   ├── mimetype <set <xml> | show | clear>             MIME type XML content
    │   └── icon <set <file> | show | clear>                Icon bytes (PNG, JPG, SVG)
    ├── fim-env
    │   ├── add <KEY=VALUE>...                   Add environment variables
    │   ├── set <KEY=VALUE>...                   Replace the environment set
    │   ├── del <KEY>...                         Remove variables by key
    │   ├── list                                 Print configured variables
    │   └── clear                                Clear all variables
    ├── fim-exec [--uid <N>] [--gid <N>] [--] <program> [args...]
    │                                            Run a program inside the container
    ├── fim-help [<topic>]                       Show command help (omit for index)
    ├── fim-instance
    │   └── exec <args...>                       Run a command in the running instance
    ├── fim-layer
    │   ├── overlay
    │   │   └── save [--from=<dir>] [--to=<dst>]   Save the live overlay (or any
    │   │                                          directory) to a destination
    │   └── stack
    │       ├── add <file>                       Append an existing layer file to the stack
    │       └── list                             List embedded and external layers
    ├── fim-options
    │   ├── add <opts...>                        Enable options
    │   ├── del <opts...>                        Disable options
    │   ├── set <opts...>                        Replace the active set
    │   ├── list                                 Print currently enabled options
    │   └── clear                                Disable all options
    ├── fim-overlay
    │   ├── set <overlayfs | unionfs | builtin>  Set the overlay backend
    │   ├── show                                 Print the current backend
    │   └── clear                                Revert to the built-in default (builtin)
    ├── fim-perms
    │   ├── add <perms>                          Add permissions (space-separated)
    │   ├── del <perms>                          Remove permissions (space-separated)
    │   ├── set <perms>                          Replace the permission set (space-separated)
    │   ├── list                                 Print current permissions
    │   └── clear                                Clear all permissions
    ├── fim-root
    │   ├── builder <args...>                    Passthrough to flatroot (args forwarded verbatim):
    │   │     [--from <D:R>] [--arch <A>] [--http-retries <N>] install <packages>...   Install packages
    │   │     [--from <D:R>] [--arch <A>] [--http-retries <N>] search <pattern>        Search packages
    │   │     [--from <D:R>] [--arch <A>] [--http-retries <N>] query [file | -]        Run SQL against the package index
    │   │     remote list                                          List supported distributions
    │   │     [--from <D>] release list                            List releases for a distro
    │   └── system <list | use <name> | show>   Manage installed root systems (no flatroot)
    ├── fim-unshare
    │   ├── add <opts>                           Enable unshare options (space-separated)
    │   ├── del <opts>                           Remove unshare options (space-separated)
    │   ├── set <opts>                           Replace the unshare set (space-separated)
    │   ├── list                                 Print current options
    │   └── clear                                Clear all options
    └── fim-version [--format=<plain|short|json>]   Print version metadata
```

## Commands

| Command | Description |
|---------|-------------|
| [`fim-bind`](cmd/bind.md) | Bind host paths into the container |
| [`fim-boot`](cmd/boot.md) | Configure the default boot command |
| [`fim-capsule`](cmd/capsule.md) | Borrow host GPU/audio driver stacks into the sandbox |
| [`fim-desktop`](cmd/desktop.md) | Configure host desktop integration |
| [`fim-env`](cmd/env.md) | Manage container environment variables |
| [`fim-exec`](cmd/exec.md) | Run a program inside the container |
| [`fim-help`](#fim-help) | Show command help |
| [`fim-instance`](cmd/instance.md) | Run instance commands |
| [`fim-layer`](cmd/layer.md) | Manage the layer stack and save the live overlay |
| [`fim-options`](cmd/options.md) | Toggle runtime options (casefold, notify) |
| [`fim-overlay`](cmd/overlay.md) | Select the overlay backend |
| [`fim-perms`](cmd/perms.md) | Manage container permissions |
| [`fim-root`](cmd/root.md) | Manage root systems (passthrough to flatroot) |
| [`fim-unshare`](cmd/unshare.md) | Manage Linux namespace unsharing |
| [`fim-version`](cmd/version.md) | Print version metadata |

FlatImage has **no global flags** at the binary level — `argv[1]` that does not start with `fim-` is forwarded to the bundled application unchanged. Native flags appear at the verb level only and are documented in each command's section below.

---

## `fim-bind`

```
fim-bind add <src>:<dst>:<mode>...
fim-bind set <src>:<dst>:<mode>...
fim-bind del <index>
fim-bind list
fim-bind clear
```

Manage host→container bind mounts. Each binding is a single `<src>:<dst>:<mode>` token where `<mode>` is `ro`, `rw`, or `dev`. `add` and `set` are variadic in those tokens; `del` removes by index from `fim-bind list`.

| Verb | Args | Description |
|------|------|-------------|
| `add` | `<src>:<dst>:<mode>...` | Add one or more bindings. |
| `set` | `<src>:<dst>:<mode>...` | Replace all bindings with one or more new ones. |
| `del` | `<index>` | Remove the binding at the given numeric index. |
| `list` | — | Print bindings, one per line, with a leading index. |
| `clear` | — | Remove all bindings. |

```bash
fim-bind add /etc/resolv.conf:/etc/resolv.conf:ro
fim-bind add $HOME/Documents:/Documents:rw $PWD:/workspace:rw
fim-bind set /etc/resolv.conf:/etc/resolv.conf:ro $HOME:/home:rw
fim-bind list
fim-bind del 0
fim-bind clear
```

Source / destination paths containing literal `:` are not supported; this matches the docker convention.

---

## `fim-boot`

```
fim-boot set <command> [args...]
fim-boot show
fim-boot clear
```

Configure the program that runs when the container is launched without a `fim-*` argv. Defaults to `bash`.

| Verb | Args | Description |
|------|------|-------------|
| `set` | `<command> [args...]` | Set the boot program and any baked-in arguments (space-separated). |
| `show` | — | Print the current configured boot command. |
| `clear` | — | Reset to `bash`. |

```bash
fim-boot set firefox --private-window
fim-boot show
fim-boot clear
```

---

## `fim-capsule`

```
fim-capsule add <caps>...
fim-capsule del <caps>...
fim-capsule set <caps>...
fim-capsule list
fim-capsule clear
```

Toggle which host userspace driver stacks are captured into the sandbox at
launch. Closed enum: `gpu` (host GL/Vulkan/driver closure), `audio` (host
PulseAudio/ALSA/PipeWire client closure), and the special value `all`.

Each capsule layers on top of the matching [permission](cmd/perms.md): the
permission opens the device/socket, the capsule brings the host's userspace
libraries in behind it. Enable both.

```bash
fim-perms add gpu audio
fim-capsule add gpu audio
fim-capsule set audio                # replace
fim-capsule del audio
fim-capsule list
fim-capsule clear
```

The `all` capsule enables every capsule and cannot be combined with others. See
[`fim-capsule`](cmd/capsule.md) for details.

---

## `fim-desktop`

```
fim-desktop manifest set <json-file>
fim-desktop manifest show
fim-desktop manifest clear

fim-desktop integrations set <items...>
fim-desktop integrations show
fim-desktop integrations clear

fim-desktop entry set <.desktop-file>
fim-desktop entry show
fim-desktop entry clear

fim-desktop mimetype set <xml-file>
fim-desktop mimetype show
fim-desktop mimetype clear

fim-desktop icon set <png|svg|jpg-file>
fim-desktop icon show
fim-desktop icon clear
```

Manage the application's host-desktop integration (`.desktop` entries, MIME types, and icons under `$XDG_DATA_HOME`). Five Item sub-resources, each with `set`/`show`/`clear`:

| Sub-resource | What it holds | `set` takes |
|----------|---------------|-------------|
| `manifest` | The JSON config (name, icon, categories, integrations field) | a JSON file path |
| `integrations` | The active set (closed-enum subset of `entry`, `mimetype`, `icon`) | one or more item names (space-separated) |
| `entry` | The `.desktop` file content | a `.desktop` file path |
| `mimetype` | The MIME type XML content | an XML file path |
| `icon` | The icon image bytes | a PNG, JPG, or SVG file path |

`show` prints back exactly what `set` wrote. `clear` empties the slot. For binary `icon`, `show` writes raw bytes to stdout — pipe or redirect for inspection.

```bash
# Single-shot setup via JSON — populates every slot
fim-desktop manifest set ./desktop.json
fim-desktop manifest show

# Active set (decoupled from per-item content)
fim-desktop integrations set entry mimetype icon
fim-desktop integrations show
fim-desktop integrations clear

# Override / inspect individual items
fim-desktop entry show
fim-desktop entry set ./custom.desktop
fim-desktop entry clear

fim-desktop icon show > /tmp/icon.png   # binary; redirect to a file
fim-desktop icon show | file -          # introspect type via Unix tools
```

**Decoupling**: `integrations` declares what's *active on disk*; the per-item sub-resources (`entry`, `mimetype`, `icon`) control what *content* is stored. An item can be stored without being active or active without being explicitly stored — `manifest set <json>` is the convenience that writes every slot from one file (JSON `name`/`categories` populate `entry`/`mimetype` defaults, `icon` field populates the icon slot, `integrations` field populates the active set). Subsequent per-item `set` calls override individual slots.

**On-disk reconciliation**: `$XDG_DATA_HOME` syncs to the current active set on every container boot — files are generated for active items from their stored slots and removed for items dropped from the active set. There is no explicit cleanup verb.

---

## `fim-env`

```
fim-env add <KEY=VALUE>...
fim-env set <KEY=VALUE>...
fim-env del <KEY>...
fim-env list
fim-env clear
```

Manage environment variables exported into the container. `add` and `set` take `KEY=VALUE` strings (space-separated, variadic); `del` takes bare keys.

| Verb | Args | Description |
|------|------|-------------|
| `add` | `<KEY=VALUE>...` | Add or update one or more variables. |
| `set` | `<KEY=VALUE>...` | Replace the entire environment set. |
| `del` | `<KEY>...` | Remove variables by key. |
| `list` | — | Print current variables, one per line. |
| `clear` | — | Remove all configured variables. |

```bash
fim-env add APP_NAME=hello-world HOME=/home/my-app
fim-env del APP_NAME HOME
fim-env list
fim-env clear
```

---

## `fim-exec`

```
fim-exec [--uid <N>] [--gid <N>] [--] <program> [args...]
```

Run an arbitrary program inside the running container. The only command in the FlatImage CLI with native flags.

| Option | Description |
|--------|-------------|
| `--uid <N>` | Run as user ID `<N>` (e.g., `--uid 0` for root). |
| `--gid <N>` | Run as group ID `<N>`. |
| `--` | POSIX end-of-options separator. Everything after `--` reaches the program untouched. |
| `<program>` | Program name (looked up in `PATH`) or absolute path. |
| `[args...]` | Arguments forwarded to the program. |

```bash
fim-exec firefox
fim-exec --uid 0 --gid 0 id
fim-exec --uid 1000 -- ls -la
```

---

## `fim-help`

```
fim-help [<topic>]
```

Replaces what would otherwise be a global `--help` flag. With a topic, prints that command's usage block on stdout (exit 0). Without arguments, prints the index on stderr and exits non-zero — invoking `fim-help` with no topic is treated as a usage error, per [GNU convention](https://www.gnu.org/software/coreutils/manual/html_node/Exit-status.html).

**Topics:** `bind`, `boot`, `capsule`, `desktop`, `env`, `exec`, `instance`, `layer`, `options`, `overlay`, `perms`, `root`, `unshare`, `version`.

```bash
fim-help
fim-help bind
```

---

## `fim-instance`

```
fim-instance exec <args...>
```

Run a command inside the running container instance via the portal IPC system. One instance
runs per data directory, so no identifier is needed — `exec` targets the instance bound to the
invoking data directory (use a separate `FIM_DIR_DATA` to address a different instance). Fails
with `No instance is running` when none is live for that data directory.

| Verb | Args | Description |
|------|------|-------------|
| `exec` | `<args...>` | Run `<args...>` inside the running instance. |

```bash
fim-instance exec echo hello
```

---

## `fim-layer`

```
fim-layer overlay save [--from=<dir>] [--to=<dst>]
fim-layer stack add <file>
fim-layer stack list
```

Manage the compressed DwarFS layers stacked into the container. Two sub-resources of different grammar types:

| Sub-resource | Grammar | Holds |
|--------------|---------|-------|
| `overlay` | Item | The live runtime state — the writable working layer that accumulates changes during a container session |
| `stack` | Collection | The committed layer stack — the ordered list of read-only layers mounted under the overlay |

### `fim-layer overlay save`

Produce a layer artifact from the overlay (or, with `--from`, from any directory) and write it to a destination.

| Flag | Default | Forms |
|------|---------|-------|
| `--from` | live overlay state | a directory path |
| `--to` | the FlatImage binary | a literal file path |

When the `--to` path is an existing directory, `save` writes a new auto-numbered file inside it; otherwise the path is used as a literal file destination.

```bash
fim-layer overlay save                                  # live → in-binary stack (default)
fim-layer overlay save --to='$FIM_DIR_LAYERS'           # live → managed layers dir (auto-numbered)
fim-layer overlay save --to=./out.layer                 # live → explicit file
fim-layer overlay save --from=./mydir --to=./out.layer  # explicit dir → explicit file
```

### `fim-layer stack`

| Verb | Args | Description |
|------|------|-------------|
| `add` | `<file>` | Append `<file>` to the layer stack. |
| `list` | — | Print embedded and external layers (dotted `layer.stack.<N>.{index,offset,size,path}`). |

`del`/`set`/`clear` are reserved by the Collection grammar but not currently implemented for the stack.

```bash
fim-layer stack add ./mylayer.layer
fim-layer stack list
```

---

## `fim-options`

```
fim-options add <opts>
fim-options del <opts>
fim-options set <opts>
fim-options list
fim-options clear
```

Toggle runtime options stored as a single bitfield. Closed enum: `casefold` (case-insensitive path lookup via CIOPFS — useful for Wine / Proton), `notify` (`notify-send` on container start), and the special value `all`.

```bash
fim-options add casefold notify
fim-options set casefold              # replace
fim-options del notify
fim-options list
fim-options clear
```

The `all` option enables every option and cannot be combined with others. Per-invocation override via `FIM_OPTIONS=casefold:notify` (see [Environment variables](#environment-variables)).

---

## `fim-overlay`

```
fim-overlay set <overlayfs|unionfs|builtin>
fim-overlay show
fim-overlay clear
```

Choose which overlay filesystem stacks the writable layer on top of the read-only layers.

| Verb | Args | Description |
|------|------|-------------|
| `set` | `<overlayfs\|unionfs\|builtin>` | Set the overlay backend. |
| `show` | — | Print the current backend. |
| `clear` | — | Revert to the built-in default (`builtin`). |

**Backends:** `overlayfs` (fuse-overlayfs), `unionfs` (unionfs-fuse), `builtin` (sandbox's native overlay — default).

```bash
fim-overlay set overlayfs
fim-overlay show
fim-overlay clear                    # revert to builtin
```

`fim-overlay` is also overridable per-invocation via the `FIM_OVERLAY` env var (see [Environment variables](#environment-variables)).

---

## `fim-perms`

```
fim-perms add <perms>...
fim-perms del <perms>...
fim-perms set <perms>...
fim-perms list
fim-perms clear
```

Manage which host resources the container can access. The default permission set is empty — every permission is opt-in.

| Verb | Args | Description |
|------|------|-------------|
| `add` | `<perms>...` | Space-separated list of permissions to enable. |
| `del` | `<perms>...` | Space-separated list of permissions to remove. |
| `set` | `<perms>...` | Replace the entire permission set with the space-separated list. |
| `list` | — | Print the currently enabled permissions. |
| `clear` | — | Disable all permissions. |

**Permissions** (closed enum):

| Value | Effect |
|-------|--------|
| `audio` | Audio (PulseAudio / PipeWire socket) |
| `dbus_system` | D-Bus system bus |
| `dbus_user` | D-Bus session bus |
| `dev` | All `/dev` devices |
| `gpu` | GPU access (`/dev/dri`, NVIDIA driver symlinks) |
| `home` | Read-write `$HOME` |
| `input` | Input devices (`/dev/input`, `/dev/uinput`) |
| `media` | `/media`, `/run/media`, `/mnt` |
| `network` | Network resolver files (`/etc/resolv.conf`, etc.) |
| `optical` | Optical drives (`/dev/sr*`, `/dev/sg*`) |
| `shm` | POSIX shared memory (`/dev/shm`) |
| `udev` | `/run/udev` for hardware events |
| `usb` | USB devices (`/dev/usb`, `/dev/bus/usb`) |
| `wayland` | Wayland display socket |
| `xorg` | X11 (`$XAUTHORITY`) |
| `all` | Every permission above; cannot be combined with others |

```bash
fim-perms add home network gpu
fim-perms set wayland audio network
fim-perms del home network
fim-perms list
fim-perms clear
```

---

## `fim-root`

```
fim-root builder [--from <D:R>] [--arch <A>] [--http-retries <N>] install <packages>...
fim-root builder [--from <D:R>] [--arch <A>] [--http-retries <N>] search <pattern>
fim-root builder [--from <D:R>] [--arch <A>] [--http-retries <N>] query [file|-]
fim-root builder remote list
fim-root builder [--from <D>] release list
fim-root system list
fim-root system use <name>
fim-root system show
```

Manage root systems. `fim-root builder <args...>` is a passthrough to flatroot — every argument after `builder` is forwarded verbatim, including the verbs (`install`, `search`, `query`, `remote list`, `release list`) and the global flags. `fim-root system *` runs entirely inside FlatImage and manages roots already installed in the binary.

### Passthrough flags (after `builder`)

| Flag | Description |
|------|-------------|
| `--from <D:R>` | Distribution and release in `<distro>:<release>[@<date>]` form. |
| `--arch <A>` | Comma-separated target architectures (e.g., `x86_64,i686`). |
| `--http-retries <N>` | Max HTTP retry attempts on transient errors. |

For the full grammar of these flags and all flatroot-side options, see the [flatroot CLI Reference](https://flatroot.github.io/docs/reference/cli/).

### System subcommand

| Verb | Args | Description |
|------|------|-------------|
| `system list` | — | List installed root systems with the active marker. |
| `system use` | `<name>` | Select `<name>` as the active root. |
| `system show` | — | Print the active root system name (or empty stdout when none is configured). |

```bash
fim-root builder --from debian:bookworm install bash firefox
fim-root builder --from arch:rolling search 'firefox*'
fim-root system list
fim-root system use arch-rolling
```

---

## `fim-unshare`

```
fim-unshare add <opts>...
fim-unshare del <opts>...
fim-unshare set <opts>...
fim-unshare list
fim-unshare clear
```

Manage which Linux namespaces are unshared from the host. Each option maps to a `bwrap --unshare-*` flag.

| Verb | Args | Description |
|------|------|-------------|
| `add` | `<opts>...` | Space-separated list of options to enable. |
| `del` | `<opts>...` | Space-separated list of options to remove. |
| `set` | `<opts>...` | Replace the entire unshare set. |
| `list` | — | Print currently enabled options. |
| `clear` | — | Disable all unshares. |

**Options** (closed enum):

| Value | Bubblewrap flag |
|-------|-----------------|
| `user` | `--unshare-user-try` |
| `ipc` | `--unshare-ipc` |
| `pid` | `--unshare-pid` |
| `net` | `--unshare-net` |
| `uts` | `--unshare-uts` |
| `cgroup` | `--unshare-cgroup-try` |
| `all` | Every option above; cannot be combined with others |

`user` and `cgroup` use the `-try` bubblewrap variants for permissive fallback.

```bash
fim-unshare add ipc pid
fim-unshare set user ipc net
fim-unshare list
fim-unshare clear
```

---

## `fim-version`

```
fim-version [--format=<plain|short|json>]
```

Replaces what would otherwise be a global `--version` flag.

| `--format` | Output |
|------------|--------|
| (default) | One dotted line: `version.tag=<semver>` |
| `short` | Same as the default (alias) |
| `plain` | Full build metadata + dependency tree, dotted KEY=VALUE |
| `json` | Same content as JSON |

```bash
fim-version                         # version.tag=v1.4.2
fim-version --format=short          # version.tag=v1.4.2  (identical to default)
fim-version --format=plain          # version.tag=…, version.commit=…, version.dependencies.…
fim-version --format=json           # full tree as JSON
```