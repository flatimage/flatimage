---
tags:
  - architecture
  - multi-root
---

# Multi-Root Architecture

## Overview

Multi-root allows a single FlatImage binary to host multiple Linux distribution root filesystems (e.g., Debian Bookworm, Arch Rolling, Alpine Edge) side by side. Each root system is a subdirectory under `roots/` in the host data directory. The active root is selected by name, stored in the binary's reserved space, and determines which subdirectory bwrap mounts as the container's `/`.

Root systems are initialized at runtime using [flatroot](https://github.com/flatimage/flatroot), a Rust tool that fetches packages from upstream distribution repositories, resolves dependencies, and extracts them — all without root privileges.

## Directory Structure

```
{BINARY_DIR}/.{BINARY_NAME}.data/           [FIM_DIR_DATA]
├── roots/                                   (overlay upper — contains ALL root systems)
│   ├── debian-bookworm/                     (one root system)
│   │   ├── usr/
│   │   ├── bin/
│   │   ├── etc/
│   │   └── ...
│   └── arch-rolling/                        (another root system)
│       ├── usr/
│       ├── bin/
│       └── ...
├── layers/                                  [FIM_DIR_LAYERS] (committed DwarFS layers — shared)
│   ├── layer-000.layer
│   └── layer-001.layer
├── work/{PID}/                              (overlayfs work directory — shared, per-PID)
├── casefold/                                (CIOPFS mount point — shared)
├── tmp/                                     (temporary files)
└── flatroot/cache/                          (flatroot package download cache — shared)
```

### Key Design Decisions

- **`roots/` is the overlay upper directory.** The entire `roots/` directory is the writable layer in the overlay. All root systems live as subdirectories within it. When changes are written inside the container, they land in `roots/<active>/`.

- **`layers/` is shared across all roots.** Committed DwarFS layers contain the full `roots/` tree (all systems). Every root system benefits from the same committed layers.

- **`work/` and `casefold/` are shared.** Only one overlay is active at a time, so one work directory and one casefold mount suffice.

- **The active root is a subdirectory, not a symlink.** bwrap (or the FUSE overlay mount point) roots into `<merged>/debian-bookworm/` — the subdirectory for the active system. Inside the container, `/` = the active root's content.

## Overlay Model

### How the Layers Stack

```mermaid
graph LR
    Stack["CIOPFS optional<br/>━━━━━━━━━━━━━━━━━━━━<br/>Overlay RW<br/>UnionFS, OverlayFS, or BUILTIN<br/>━━━━━━━━━━━━━━━━━━━━<br/>DwarFS Layer N<br/>━━━━━━━━━━━━━━━━━━━━<br/>DwarFS Layer 1<br/>━━━━━━━━━━━━━━━━━━━━<br/>DwarFS Layer 0"]
    -->|"merge into"| Mount["Merged mount<br/>━━━━━━━━━━━━━━━━━━━━<br/>debian-bookworm<br/>arch-rolling<br/>alpine-v3.21<br/>━━━━━━━━━━━━━━━━━━━━<br/>All roots visible"]
    -->|"bind active root"| Container["Container root<br/>━━━━━━━━━━━━━━━━━━━━<br/>usr, bin, etc, lib ..."]

    style Stack fill:#E3F2FD
    style Mount fill:#E8F5E9
    style Container fill:#FFF3E0
```

### Overlay Modes

FlatImage supports three overlay backends (UNIONFS, OVERLAYFS, BUILTIN). Each handles multi-root identically in principle but differs in how the merged structure maps onto the active root: the FUSE backends merge the whole `roots/` tree and bind the active subdirectory, while BUILTIN overlays only the active root's slice from each layer. See [Overlays](overlays.md) for the backends and the full mapping.

## Root Resolution

When FlatImage boots, `resolve_root()` in `sandbox.hpp` determines which filesystem path becomes the container's `/`. The decision depends on the overlay mode, whether casefold is enabled, and whether committed layers exist.

### Decision tree

![](multiroot/root-resolution.drawio)

### Resolution logic

| Condition | Root path | Why |
|---|---|---|
| Casefold + non-BUILTIN overlay | `ciopfs_dir/active_root` | CIOPFS provides the case-insensitive view on top of the FUSE overlay |
| BUILTIN overlay (any layer state) | `roots/active_root` | BUILTIN has no FUSE overlay at `mount/`. If the root exists in committed layers, `Bwrap::setup()` overrides with `--overlay` args. If only in upper, `run()` uses `--bind roots/name /` |
| Non-BUILTIN with committed layers | `mount/active_root` | UnionFS/OverlayFS FUSE overlay merges layers + upper at `mount/`. All roots visible. |
| No layers, no casefold | `roots/active_root` | No overlay needed. Container boots directly from the writable upper directory. |

??? note "Overlay-backend constraints interacting with this table"
    The first row (casefold) assumes a **non-BUILTIN** overlay on purpose:
    casefold over `builtin` is a **hard error** at boot
    (`E::casefold is incompatible with builtin overlay`) with no automatic
    backend switch — set `overlayfs`/`unionfs` first. Separately, if a `builtin`
    launch fails specifically with a `SYS_mount` error, FlatImage transparently
    retries the whole launch with UNIONFS (per-launch, not persisted). See
    [Overlays](../reference/configuration/overlays.md).

### BUILTIN two-stage resolution

For BUILTIN mode, `resolve_root()` always returns `roots/active_root`. Then `Bwrap::setup()` refines this based on whether the root exists in committed layers.

This two-stage approach is necessary because BUILTIN mode doesn't mount a FUSE overlay at `mount/`. The `mount/` directory is empty in BUILTIN mode — the sandbox handles overlays natively.

**Case: root exists in committed layers**

`setup()` finds the root's subdirectory in each DwarFS layer, sets `m_overlay` with `--overlay-src` for each layer + `--overlay roots/name work/ /`. The `path_dir_root` from `resolve_root()` is unused — bwrap handles the root via native overlay.

![](multiroot/builtin-with-layers.drawio)

**Case: root only in upper directory**

`setup()` finds no matching layers, leaves `m_overlay` as nullopt. `run()` falls through to `--bind roots/name /`. The path from `resolve_root()` is used directly. This is the case for a newly installed root that hasn't been committed yet.

![](multiroot/builtin-without-layers.drawio)

## Lifecycle

### Fresh Image

```mermaid
flowchart LR
    Boot["Boot"] --> Check{"Root name\nin reserved\nspace?"}
    Check -->|Empty| Error["Error:<br/>No root system configured.<br/>Use fim-root builder install"]
    Check -->|Set| Validate{"roots/name/<br/>exists?"}
    Validate -->|No| Recreate["Recreate empty<br/>roots/name/"]
    Validate -->|Yes| Continue["Continue boot"]
    Recreate --> Continue
```

On first launch, the reserved space has no root name. The user must run `fim-root builder install` to create one.

### Initializing a Root

```
./app.flatimage fim-root builder --from debian:bookworm install bash firefox
```

This runs **outside bwrap** (before sandbox entry). The install target depends on whether the image carries layers — with layers present, the builder first assembles a **merged build view** so flatroot sees every committed root:

```mermaid
sequenceDiagram
    actor User
    participant Builder as fim-root builder
    participant Controller as Filesystem controller
    participant Flatroot as flatroot
    participant Upper as Upper dir roots/
    participant Reserved as Reserved space

    User->>Builder: fim-root builder --from debian:bookworm install bash firefox
    Builder->>Builder: derive root name debian-bookworm
    Builder->>Upper: create roots/
    alt image carries layers
        Builder->>Builder: single-instance guard (FIM_INSTANCE_TIMEOUT)
        Builder->>Controller: mount layer stack and writable merge with upper roots/
        Builder->>Flatroot: spawn with install output instance/PID/mount/debian-bookworm
    else no layers
        Builder->>Flatroot: spawn with install output roots/debian-bookworm/
    end
    Flatroot->>Upper: resolve, fetch, extract packages (copy-up through the merge when mounted)
    Flatroot->>Flatroot: postinstall (ldconfig, scripts, hooks) against the full visible tree
    Flatroot-->>Builder: exit 0
    opt first root (reserved space empty)
        Builder->>Reserved: write debian-bookworm
    end
    Builder->>Controller: unmount merge (RAII, janitor covers crashes)
```

After init:

```
roots/
└── debian-bookworm/
    ├── usr/bin/bash
    ├── usr/bin/firefox
    ├── lib/x86_64-linux-gnu/libc.so.6
    └── etc/os-release
layers/                    (empty — nothing committed yet)
```

### Booting an Uncommitted Root

When `layers/` is empty, no DwarFS is mounted and no FUSE overlay is created. The controller skips the overlay step entirely.

For **BUILTIN mode**: no `--overlay` is emitted. bwrap falls back to:

```
--bind  roots/debian-bookworm  /
```

For **UNIONFS/OVERLAYFS mode**: no FUSE overlay is mounted. bwrap binds the upper subdirectory directly.

The container boots directly from the writable `roots/<name>/` directory. All changes are immediate and persistent.

### Saving the Overlay

```
./app.flatimage fim-layer overlay save --to="$FIM_DIR_LAYERS"
```

The save source is `path_dir_upper` = `host_data/roots/`. The **entire `roots/` directory** is compressed into a DwarFS layer:

```mermaid
flowchart LR
    Source["roots/\n├── debian-bookworm/usr/...\n└── (other roots if any)"]
    -->|mkdwarfs| Layer["layers/layer-000.layer"]
    Layer --> Clear["Clear roots/\n(files removed)"]
```

After save:

```
roots/                     (empty — pruned by save)
layers/
└── layer-000.layer        (contains debian-bookworm/usr/...)
```

The committed layer also carries each root's `.flatroot/` install record, which is what lets a later `fim-root builder install` into the same root be incremental instead of starting from scratch (see [Installing After a Commit](#installing-after-a-commit)).

**Binary save** (`fim-layer overlay save`, default destination) works the same way but appends the layer to the FlatImage ELF binary itself instead of saving to `layers/`.

### Booting After a Commit

The overlay now has content:

```mermaid
flowchart LR
    subgraph DwarFS["DwarFS Layer (RO)"]
        D["layer-000.layer\nmounted at layers/0/\nContains: debian-bookworm/usr/..."]
    end
    subgraph Upper["Upper Dir (RW)"]
        U["roots/\n(empty after commit)"]
    end
    subgraph Merged["Merged view"]
        M["debian-bookworm/usr/bin/bash\nFUSE: mount/. BUILTIN: assembled by bwrap"]
    end

    DwarFS --> Merged
    Upper --> Merged
    Merged -->|"root into debian-bookworm/\nFUSE: bind. BUILTIN: native overlay"| Container["Container: /usr/bin/bash"]
```

New changes (installing packages, editing files) go to `roots/debian-bookworm/` through the overlay's copy-on-write mechanism.

### Installing After a Commit

Committed layers carry more than file content: flatroot writes its **install record** (`.flatroot/` inside each root — package inventory, per-package file ledgers, the origin it was built from) into the root, and `overlay save` commits it along with everything else. The builder's merged view is what makes that record reachable again after the save pruned the upper:

```
./app.flatimage fim-root builder --from debian:bookworm install bash        # 69 packages
./app.flatimage fim-layer overlay save                                      # commit + prune upper
./app.flatimage fim-root builder --from debian:bookworm install bash jq     # delta install
```

On the third command the builder mounts the layer stack plus the writable merge, and flatroot — pointed at `instance/{PID}/mount/debian-bookworm` — finds the committed record through the overlay:

- **Already-installed packages are skipped** (`Downloaded 3 packages (69 already current)`): only the genuinely new closure is fetched and extracted, and the copy-ups land in `roots/debian-bookworm/` as a pure delta.
- **The same-origin guardrail works again**: a request whose source differs from the recorded origin is refused by flatroot instead of being silently accepted into an empty-looking directory.
- **Post-install runs against the complete tree**: maintainer scripts of new packages execute interpreters and utilities (`bash`, `sed`, `find`, …) that physically live in the committed layers, and `ldconfig` sees every library.
- **The record stays cumulative**: flatroot merges the prior record with the new packages and rewrites it through the merge — a copy-up into the upper — so the next `overlay save` commits a complete record into the new topmost layer. Overlay precedence (topmost wins per path) then guarantees the freshest record is always the one visible, with no extra bookkeeping.

Because the merge shares `roots/` with sandbox sessions as the overlay upper — which must never be modified out-of-band — a layered install takes the same single-instance guard a launch takes (`FIM_INSTANCE_TIMEOUT` bounds the wait). A layerless install is unaffected and still writes the upper directly.

### Adding a Second Root

```
./app.flatimage fim-root builder --from arch:rolling install bash
```

Creates `roots/arch-rolling/` alongside the existing (possibly committed) debian root:

```
roots/
└── arch-rolling/
    ├── usr/bin/bash
    └── etc/os-release
layers/
└── layer-000.layer        (contains debian-bookworm/... from previous commit)
```

The overlay now merges:

- **Lower**: `layer-000.layer` (has `debian-bookworm/`, does NOT have `arch-rolling/`)
- **Upper**: `roots/` (has `arch-rolling/` — newly installed, not yet committed)

Because the image carries a layer, this install also ran through the merged build view — flatroot wrote into `mount/arch-rolling/`, and since no layer contains that root, every file copied up into `roots/arch-rolling/`. A fresh root through the merge and a fresh root into the bare upper produce the identical on-disk result.

### Switching Roots

```
./app.flatimage fim-root system use arch-rolling
```

Writes `arch-rolling` to reserved space. On next boot, bwrap roots into the `arch-rolling/` subdirectory instead of `debian-bookworm/`. The container only sees arch content at `/`.

Both systems coexist in the overlay — they don't interfere because they live in separate subdirectories.

### Committing Multiple Roots

After switching and making changes to both roots:

```
roots/
├── debian-bookworm/usr/bin/vim     (new change on debian)
└── arch-rolling/usr/bin/htop       (new change on arch)
```

`fim-layer overlay save --to="$FIM_DIR_LAYERS"` compresses ALL of `roots/` into a new layer:

```
layers/
├── layer-000.layer    (previous: debian-bookworm/...)
└── layer-001.layer    (new: debian-bookworm/usr/bin/vim + arch-rolling/usr/bin/htop)
```

The overlay stacks both layers. DwarFS deduplication means unchanged files are not stored twice.

### Data Directory Wipe

If the user deletes `.{name}.data/`:

- `roots/` and `layers/` are gone
- Reserved space still contains the active root name (e.g., "arch-rolling")
- Binary-committed layers (if any) are still in the ELF binary

On next boot:

- `roots/` is recreated (empty)
- `roots/arch-rolling/` is recreated (empty directory)
- Binary layers mount and provide the base content
- `fim-root system list` shows `arch-rolling` (the recreated dir)
- Other roots are lost — user must `fim-root builder install` them again

### Listing Roots

```
./app.flatimage fim-root system list
```

Discovers root systems from two sources and prints one dotted record per root under
the `root` namespace; the record whose `active=true` is the one named in reserved space.

```
root.0.active=true
root.0.name=debian-bookworm
root.1.active=false
root.1.name=arch-rolling
```

Root systems are discovered from:

1. **Upper directory** (`host_data/roots/`) — subdirectories present on disk
2. **Committed DwarFS layers** — top-level directories listed via `dwarfsck --image-size`

This means roots remain visible after a commit (when `roots/` is cleared), because `dwarfsck` can list the top-level directories inside committed layers without mounting them.

## Reserved Space

The active root name is stored in a 256-byte field in the binary's reserved space:

| Field | Offset | Size | Content |
|-------|--------|------|---------|
| Root selection | After unshare field | 256 bytes | UTF-8 string, null-terminated (e.g., "debian-bookworm") |

This field is read at boot to determine which subdirectory to use as the container root. It is written by `fim-root builder install` (first root auto-selects) and `fim-root system use`.

## Commands

**`fim-root builder <flatroot args...>`**

Initializes a new root system (or runs any other flatroot verb). All arguments after `builder` are passed directly to flatroot.

```bash
# Debian
fim-root builder --from debian:bookworm install bash firefox ca-certificates

# Alpine
fim-root builder --from alpine:v3.21 install busybox python3

# Fedora
fim-root builder --from fedora:42 install bash firefox
```

The root name is derived from the `--from` argument: `debian:bookworm` → `debian-bookworm`, `debian:bookworm@2024-06-15` → `debian-bookworm-2024-06-15`.

Run `flatroot remote list` to see all supported distributions.

Runs **outside** the sandboxed environment. An `install` on an image that carries layers first mounts the layer stack plus a writable host-side merge and installs through it, so flatroot sees every committed root — its install record (incremental installs, same-origin guardrail) and the base files its post-install phases execute. See [Installing After a Commit](#installing-after-a-commit) and the [merged build view](layers.md#layers-and-the-package-builder-merged-build-view).

**`fim-root system list`**

Lists available root systems from the `roots/` directory.

```
$ fim-root system list
root.0.active=true
root.0.name=debian-bookworm
root.1.active=false
root.1.name=arch-rolling
root.2.active=false
root.2.name=alpine-v3.21
```

**`fim-root system use <name>`**

Switches the active root. Takes effect on next launch.

```bash
fim-root system use arch-rolling
```

## Integration with Existing Features

**`fim-layer overlay save`**

Compresses `roots/` (the overlay upper) into a DwarFS layer. All root systems are included in one layer. After save, `roots/` is pruned. Behavior is unchanged from single-root — the save source path (`path_dir_upper`) simply points to `roots/` instead of the old `root/`.

**`fim-layer overlay save` (default destination)**

Appends the layer to the FlatImage binary. The layer is global (mounted for all roots on all boots). Contains all root systems from `roots/`.

**`fim-boot`**

The boot command runs inside the active root. If a boot command is set (e.g., `fim-boot set firefox`), it executes within whichever root is active.

**Permissions, bindings, environment**

These are stored in reserved space and apply globally — they are not per-root. Permissions like `gpu`, `network`, `audio` affect all root systems equally.

**Desktop integration**

Desktop entries, icons, and MIME types are stored in reserved space and are global. The application name and icon apply regardless of which root is active.
