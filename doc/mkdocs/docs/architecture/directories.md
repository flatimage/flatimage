---
tags:
  - architecture
  - directories
---

# Directories

## Overview

FlatImage organizes its runtime files into a well-defined directory structure, this document describes the complete directory hierarchy.

## Complete Directory Structure

The following shows the complete directory structure with corresponding environment variables in brackets:

```
/tmp/fim/                                    [FIM_DIR_GLOBAL]
├── app/
│   └── {COMMIT}_{TIMESTAMP}/                [FIM_DIR_APP]
│       ├── bin/                             [FIM_DIR_APP_BIN]
│       │   ├── fim_boot                     (extracted boot binary, re-exec target)
│       │   ├── bash                         (embedded bash shell)
│       │   ├── busybox                      (multi-call userland tools)
│       │   ├── bwrap                        (bubblewrap sandbox)
│       │   ├── ciopfs                       (case-insensitive FUSE layer)
│       │   ├── dwarfs_aio                   (DwarFS multi-call binary)
│       │   ├── dwarfs                        (symlink → dwarfs_aio)
│       │   ├── mkdwarfs                      (symlink → dwarfs_aio)
│       │   ├── dwarfsck                      (symlink → dwarfs_aio)
│       │   ├── dwarfsextract                 (symlink → dwarfs_aio)
│       │   ├── overlayfs                    (fuse-overlayfs)
│       │   ├── unionfs                      (unionfs-fuse)
│       │   ├── flatroot                     (rootfs bootstrapper)
│       │   ├── flatcapsule                  (host GPU/audio driver capture)
│       │   ├── fim_janitor                  (cleanup daemon)
│       │   ├── fim_portal                   (portal dispatcher)
│       │   ├── fim_portal_daemon            (portal daemon)
│       │   └── fim_bwrap_apparmor           (AppArmor profile installer, via pkexec)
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
│               ├── capsule/                 (read-only merge for the capsule scan,
│               │                             BUILTIN + layers only)
│               └── layers/                  (layer mount points)
│                   ├── 0/                   (first layer)
│                   ├── 1/                   (second layer)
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