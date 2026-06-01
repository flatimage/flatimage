---
tags:
  - reference
  - multi-root
---

# Manage Root Systems

## What is it?

The `fim-root` command manages root systems inside a FlatImage. A root system is a Linux distribution filesystem (e.g., Debian Bookworm, Arch Linux, Alpine) that provides the container's `/` directory. Multiple root systems can coexist in a single FlatImage binary, and you can switch between them.

`fim-root` exposes two top-level subcommands:

- `fim-root builder <args...>` — passthrough to [flatroot](https://github.com/flatimage/flatroot). Used for installing, searching, querying, and listing remotes/releases. Args are forwarded verbatim.
- `fim-root system <list|use|show>` — runs in-process and manages the roots already installed in the binary.

**Use Cases:**

- Initialize a new root system from any supported distribution (`builder install`)
- List available root systems (`system list`)
- Switch between root systems (`system use`)
- Run different distributions side by side in the same FlatImage

**Supported Distributions:**

Root systems are bootstrapped at runtime using [flatroot](https://github.com/flatimage/flatroot), which supports:

- **Debian** (e.g., `debian:bookworm`)
- **Alpine Linux** (e.g., `alpine:v3.21`)
- **Fedora** (e.g., `fedora:42`)
- and more — run `fim-root builder remote list` to see all supported distributions

## How to Use

You can use `./app.flatimage fim-help root` to get the following usage details:

```txt
fim-root : Manage root systems
Usage: fim-root builder <args>...
  <builder> : Delegate to the package resolver. Args are passed verbatim.
  <args...> : Arguments forwarded to the package resolver (install/search/query/remote/release)
Example: fim-root builder --from debian:bookworm install bash firefox
Example: fim-root builder --from alpine:v3.21 search 'busybox*'
Example: fim-root builder remote list
Usage: fim-root system list
  <system> : Manage roots already installed on this image
  <list> : List installed root systems with the active marker
Usage: fim-root system use <name>
  <use> : Switch the active root system to <name>
  <name> : Name of an installed root (see system list)
Example: fim-root system use arch-rolling
Usage: fim-root system show
  <show> : Print the active root system name (or empty stdout when none is configured)
Note: Pass --help to fim-root builder for the package resolver's full grammar.
```

### Initialize a Root System

Create a new root system with packages via `builder install`:

```bash
# Debian with bash and firefox
./app.flatimage fim-root builder --from debian:bookworm install bash firefox ca-certificates

# Alpine with busybox
./app.flatimage fim-root builder --from alpine:v3.21 install busybox

# Fedora with bash
./app.flatimage fim-root builder --from fedora:42 install bash
```

The root name is derived from the `--from` argument: `debian:bookworm` → `debian-bookworm`.

If this is the first root system, it is automatically set as the active root.

### List Root Systems

View all available root systems:

```bash
$ ./app.flatimage fim-root system list
root.0.active=true
root.0.name=debian-bookworm
root.1.active=false
root.1.name=arch-rolling
root.2.active=false
root.2.name=alpine-v3.21
```

Output is the default `plain` format — dotted `KEY=VALUE` under the `root` namespace,
one record per root with `name` and `active` fields (keys lex-sorted). Pass
`--format=json` for `{"root":[…]}`. The record whose `active=true` is the currently
selected root. Root systems are discovered from:

1. Subdirectories in the host data directory (`roots/`)
2. Top-level directories in committed DwarFS layers (via `dwarfsck`)

### Switch Root Systems

Change the active root (takes effect on next launch):

```bash
./app.flatimage fim-root system use arch-rolling
```

### Show the Active Root

```bash
./app.flatimage fim-root system show
# root=debian-bookworm
```

`system show` prints a single dotted line `root=<name>` (default `plain` format).
When no root is configured it emits zero bytes on stdout (per the empty-Tree rule of
the CLI output spec). Use the exit code (always `0`) plus the absence of output to
detect the empty state.

## How it Works

Root systems are stored as subdirectories under `{FIM_DIR_DATA}/roots/`. Each subdirectory contains a complete Linux filesystem:

```
.app.flatimage.data/
└── roots/
    ├── debian-bookworm/
    │   ├── usr/
    │   ├── bin/
    │   ├── etc/
    │   └── ...
    └── arch-rolling/
        ├── usr/
        ├── bin/
        └── ...
```

**Technical Details:**

- **`fim-root builder install`** runs outside the sandbox (before bwrap). It invokes flatroot with `--from <distro:release> install <packages>` (install directory set via `FLATROOT_ARG_INSTALL_OUTPUT`). Flatroot handles package resolution, downloading, extraction, and post-install hooks (ldconfig, etc.) using FlatImage's embedded static bwrap.

- **The active root name** is stored in the binary's reserved space (256-byte field). It determines which `roots/<name>/` subdirectory bwrap mounts as the container's `/`.

- **All roots share the same overlay and layers.** When you save with `fim-layer overlay save`, the entire `roots/` directory is compressed — all root systems are included in one layer. After save, the overlay provides the saved content for all roots.

- **Root discovery** scans both the `roots/` directory on disk and committed DwarFS layers (using `dwarfsck --image-size`), so roots remain visible after commits.

For the full architectural details, see [Multi-Root Architecture](../../architecture/multiroot.md).
