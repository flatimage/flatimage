---
tags:
  - architecture
  - directories
---

# Directories

## Overview

FlatImage organizes its runtime files into a well-defined directory structure. This document describes the complete directory hierarchy, including temporary directories in `/tmp/fim` and host-side data directories alongside the FlatImage binary.

## Complete Directory Structure

The following shows the complete directory structure with corresponding environment variables in brackets:

```
/tmp/fim/                                    [FIM_DIR_GLOBAL]
├── app/
│   └── {COMMIT}_{TIMESTAMP}/                [FIM_DIR_APP]
│       ├── bin/                             [FIM_DIR_APP_BIN]
│       │   ├── bash                         (embedded bash shell)
│       │   ├── dwarfs                        (symlink → dwarfs_aio)
│       │   ├── mkdwarfs                      (symlink → dwarfs_aio)
│       │   ├── dwarfsck                      (symlink → dwarfs_aio)
│       │   ├── dwarfsextract                 (symlink → dwarfs_aio)
│       │   ├── flatroot                     (rootfs bootstrapper)
│       │   ├── flatcapsule                  (host GPU/audio driver capture)
│       │   ├── fim_janitor                  (cleanup daemon)
│       │   ├── fim_portal                   (portal dispatcher)
│       │   └── fim_portal_daemon            (portal daemon)
│       ├── sbin/                            [FIM_DIR_APP_SBIN]
│       └── instance/
│           └── {PID}/                       [FIM_DIR_INSTANCE]
│               ├── bashrc                   (instance-specific bashrc)
│               ├── passwd                   (instance-specific passwd)
│               ├── portal/
│               │   ├── daemon/
│               │   │   ├── host.fifo             (host daemon listen FIFO)
│               │   │   ├── host.heartbeat.fifo   (host daemon heartbeat)
│               │   │   ├── guest.fifo            (guest daemon listen FIFO)
│               │   │   └── guest.heartbeat.fifo  (guest daemon heartbeat)
│               │   └── dispatcher/
│               │       └── fifo/
│               │           └── {DISPATCHER_PID}/  (per-command FIFOs)
│               │               ├── stdin.fifo
│               │               ├── stdout.fifo
│               │               ├── stderr.fifo
│               │               ├── exit.fifo
│               │               ├── pid.fifo
│               │               ├── heartbeat.fifo
│               │               └── signal.fifo
│               ├── logs/
│               │   ├── boot.log             (boot initialization)
│               │   ├── sandbox/             (sandbox logs)
│               │   ├── daemon/
│               │   │   ├── host/
│               │   │   │   ├── daemon.log
│               │   │   │   └── {PID}/
│               │   │   │       ├── child.log
│               │   │   │       └── grand.log
│               │   │   └── guest/
│               │   │       ├── daemon.log
│               │   │       └── {PID}/
│               │   │           ├── child.log
│               │   │           └── grand.log
│               │   ├── dispatcher/
│               │   │   ├── host/
│               │   │   │   └── {PID}.log
│               │   │   └── guest/
│               │   │       └── {PID}.log
│               │   └── fuse/
│               │       ├── dwarfs.log       (DwarFS filesystem)
│               │       ├── ciopfs.log       (case-insensitive FS)
│               │       ├── overlayfs.log    (OverlayFS)
│               │       ├── unionfs.log      (UnionFS)
│               │       └── janitor.log      (cleanup daemon)
│               ├── mount/                   (merged root filesystem)
│               └── layers/                  (layer mount points)
│                   ├── 0/                   (base layer)
│                   ├── 1/                   (layer 1)
│                   └── N/                   (layer N)
│
└── run/                                     [FIM_DIR_RUNTIME]
    └── host/                                [FIM_DIR_RUNTIME_HOST]

{BINARY_DIR}/                                (directory containing the binary)
└── .{BINARY_NAME}.data/                     [FIM_DIR_DATA]
    ├── tmp/                                 (temporary files)
    ├── work/
    │   └── {PID}/                           (overlay work directory)
    ├── roots/                               (overlay upper — all root systems)
    │   ├── debian-bookworm/                 (one root system)
    │   └── arch-rolling/                    (another root system)
    ├── casefold/                            (case-insensitive mount point)
    ├── layers/                              [FIM_DIR_LAYERS]
    │   ├── layer-000.layer                  (committed layer)
    │   └── layer-001.layer                  (committed layer)
    ├── flatroot/
    │   └── cache/                           (flatroot package download cache)
    └── flatcapsule/                         (captured host driver tree, per active root)
```

## Directory Descriptions

### Global Directory (`/tmp/fim`)

The `/tmp/fim` directory is the root for all FlatImage temporary files. It contains:

- **`app/`**: Application-specific directories organized by build version
- **`run/`**: Runtime access to host filesystem (read-only)

### Application Directory (`{COMMIT}_{TIMESTAMP}`)

Each FlatImage build has a unique identifier composed of:

- **Git commit hash** (first 7 characters)
- **Build timestamp** in `YYYYMMDDHHMMSS` format

Example: `119216d_20241019145954` represents:

- Commit: `119216d`
- Built: 2024-10-19 at 14:59:54

This directory contains:

#### `bin/` - Embedded Binaries
Static binaries extracted from the FlatImage on first run:

- `bash` - Embedded bash shell for container
- `dwarfs` - DwarFS FUSE mounter (symlink to `dwarfs_aio`)
- `mkdwarfs` - DwarFS image creator (symlink to `dwarfs_aio`)
- `dwarfsck` - DwarFS filesystem checker (symlink to `dwarfs_aio`)
- `dwarfsextract` - DwarFS filesystem extractor (symlink to `dwarfs_aio`)
- `flatroot` - Rootfs bootstrapper for initializing root systems
- `flatcapsule` - Captures the host GPU/audio userspace stacks for the capsule feature
- `fim_janitor` - Cleanup daemon that unmounts filesystems on parent death
- `fim_portal` - Portal dispatcher for sending commands
- `fim_portal_daemon` - Portal daemon for receiving and executing commands

Referenced by: `FIM_DIR_APP_BIN`

#### `sbin/` - Symbolic Binaries
Symlinks to busybox tools.

Referenced by: `FIM_DIR_APP_SBIN`

#### `instance/{PID}/` - Process Instances
Each running FlatImage instance creates a PID-specific directory. Multiple instances of the same FlatImage can run simultaneously on separate data directories.

Referenced by: `FIM_DIR_INSTANCE`

**Instance-specific files:**
- `bashrc` - Bash configuration for this instance
- `passwd` - User/group configuration for this instance

### Portal Directory

The portal system enables transparent IPC between host and container. See [Portal Architecture](portal.md) for details.

**Structure:**
```
portal/
├── daemon/
│   ├── host.fifo             - Listen FIFO for host daemon
│   ├── host.heartbeat.fifo   - Heartbeat FIFO (flatimage → host daemon)
│   ├── guest.fifo            - Listen FIFO for guest daemon
│   └── guest.heartbeat.fifo  - Heartbeat FIFO (flatimage → guest daemon)
└── dispatcher/
    └── fifo/
        └── {DISPATCHER_PID}/  - Per-command FIFOs (created by fim_portal)
            ├── stdin.fifo      - Dispatcher terminal → grandchild stdin
            ├── stdout.fifo     - Grandchild stdout → dispatcher terminal
            ├── stderr.fifo     - Grandchild stderr → dispatcher terminal
            ├── exit.fifo       - Fork child → dispatcher (exit code)
            ├── pid.fifo        - Fork child → dispatcher (grandchild PID)
            ├── heartbeat.fifo  - Fork child → sentinel (liveness)
            └── signal.fifo     - Dispatcher → fork child (signal forwarding)
```

### Logs Directory

Comprehensive logging structure for all FlatImage subsystems. Each component has dedicated log files for debugging and monitoring.

**Log categories:**

- **`boot.log`**: Initialization and configuration loading
- **`sandbox/`**: Sandbox operations (AppArmor)
- **`daemon/`**: Portal daemon logs (separate for host/guest modes)
- **`dispatcher/`**: Portal dispatcher logs
- **`fuse/`**: Filesystem operations (DwarFS, overlays, casefold)

### Mount Directory

The `mount/` directory serves as the **merged root filesystem** for the container. It combines:

1. Base DwarFS layer(s)
2. Committed layers
3. Writable overlay
4. Optional case-insensitive layer

This is what the container sees as its root `/`.

### Layers Directory

Contains mount points for individual DwarFS compressed layers:

- **Layer 0**: Base filesystem (always present)
- **Layer 1-N**: Committed layers created with `fim-layer overlay save`

Layers are stacked in order, with higher numbers taking precedence.

### Runtime Host Directory

The `run/host/` directory provides **read-only access** to the host filesystem from within the container. This is used internally by FlatImage for:

- GPU permission: Symlinks to NVIDIA drivers (`/usr/lib`, `/usr/bin`)
- Library access: Accessing host libraries when needed
- Socket access: Connecting to host services

Referenced by: `FIM_DIR_RUNTIME_HOST`

This directory is **NOT** visible from the host - only from inside the container.

## Host Data Directory

FlatImage creates a `.{BINARY_NAME}.data/` directory alongside the binary for persistent storage.

**Example:** If your binary is named `firefox.flatimage`, the data directory is `.firefox.flatimage.data/`

Referenced by: `FIM_DIR_DATA`

### Data Directory Structure

```
.{BINARY_NAME}.data/
├── tmp/           - Temporary files
├── work/{PID}/    - Overlay work directory (per-instance)
├── roots/         - Overlay upper layer (all root systems as subdirectories)
├── casefold/      - Case-insensitive mount point
├── layers/        - Managed layers directory (automatically mounted)
├── flatroot/cache/ - Flatroot package download cache
└── flatcapsule/   - Captured host GPU/audio driver tree (when capsules are enabled)
```

**Purposes:**

- **`tmp/`**: Temporary files that can be safely deleted
- **`work/{PID}/`**: Per-instance overlay metadata, and the registry the startup busy-check scans — a live `work/{PID}/` means an instance already holds this data directory.
- **`roots/`**: Writable overlay upper layer — each root system is a subdirectory (e.g., `roots/debian-bookworm/`)
- **`casefold/`**: Mount point when case-insensitivity is enabled
- **`layers/`**: Managed layers that are automatically mounted on every run (accessed via `FIM_DIR_LAYERS`)
- **`flatroot/cache/`**: Flatroot package download cache (shared across all roots)
- **`flatcapsule/`**: Host GPU/audio driver tree captured at launch when [capsules](../reference/cmd/capsule.md) are enabled (one subtree per active root)

## Application ID Format

The application directory name follows the format: `{COMMIT}_{TIMESTAMP}`

- **COMMIT**: First 7 characters of git commit hash (from `FIM_COMMIT`)
- **TIMESTAMP**: Build time in `YYYYMMDDHHMMSS` format (from `FIM_TIMESTAMP`)

This ensures:

1. Each build is uniquely identifiable
2. Multiple versions can coexist in `/tmp/fim/app/`
3. Binaries are shared across instances of the same build
4. Different builds don't interfere with each other

## Environment Variable Summary

| Environment Variable | Path | Description |
|---------------------|------|-------------|
| `FIM_BIN_SELF` | `/absolute/path/to/app.flatimage` | Absolute path to the FlatImage binary |
| `FIM_DIR_SELF` | `/absolute/path/to` | Directory containing the FlatImage binary |
| `FIM_DIR_GLOBAL` | `/tmp/fim` | Global temporary directory |
| `FIM_DIR_APP` | `/tmp/fim/app/{COMMIT}_{TIMESTAMP}` | Application directory |
| `FIM_DIR_APP_BIN` | `{FIM_DIR_APP}/bin` | Application binaries |
| `FIM_DIR_APP_SBIN` | `{FIM_DIR_APP}/sbin` | System binaries |
| `FIM_DIR_INSTANCE` | `{FIM_DIR_APP}/instance/{PID}` | Instance directory |
| `FIM_DIR_RUNTIME` | `/tmp/fim/run` | Runtime directory |
| `FIM_DIR_RUNTIME_HOST` | `/tmp/fim/run/host` | Host filesystem access |
| `FIM_DIR_DATA` | `{BINARY_DIR}/.{BINARY_NAME}.data` | Host-side data directory |
| `FIM_DIR_LAYERS` | `{FIM_DIR_DATA}/layers` | Managed layers directory (automatically mounted) |