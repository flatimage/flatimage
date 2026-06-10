---
tags:
  - architecture
  - overlay
  - filesystem
---

# Overlays

## Overview

The overlay is the writable layer of the filesystem stack: it sits on top of the read-only DwarFS layers and receives every change the container makes, with `host_data/roots/` as the upper (write) directory. FlatImage supports three overlay backends, selected permanently with [`fim-overlay`](../reference/cmd/overlay.md) or overridden per run with `FIM_OVERLAY`. This page covers the backends and how each one maps the layer stack onto the container root; configuration, troubleshooting, and benchmarks live in the [Overlays reference](../reference/configuration/overlays.md).

## Backends

**UnionFS-FUSE (Type: UNIONFS)**

**Advantages:**

- Most compatible across kernel versions
- Works with case-insensitive layer (CIOPFS)
- Widely tested and stable

**Disadvantages:**

- Slower than OverlayFS
- Requires FUSE (userspace overhead)

**Usage:**
```bash
./app.flatimage fim-overlay set unionfs
```

**FUSE-OverlayFS (Type: OVERLAYFS)**

**Advantages:**

- Faster than UnionFS
- Better performance for large filesystems
- Works with case-insensitive layer

**Disadvantages:**

- Broken for several applications due to [this](https://github.com/containers/fuse-overlayfs/issues/432) change.
- Requires fuse-overlayfs binary
- Slightly less compatible than UnionFS

**Usage:**
```bash
./app.flatimage fim-overlay set overlayfs
```

**Sandbox Native (Type: BUILTIN)**

**Advantages:**

- Fastest option (native overlay)
- No FUSE overhead
- Minimal dependencies

**Disadvantages:**

- **Cannot be used with casefold** (incompatible)
- Requires kernel overlay support
- Less flexible

**Usage:**
```bash
./app.flatimage fim-overlay set builtin
```

## Multi-Root Mapping

Each backend handles [multi-root](multiroot.md) identically in principle but differs in how the overlay-to-root mapping works:

**UNIONFS / OVERLAYFS (FUSE-based)**

The FUSE overlay daemon merges the full `roots/` structure:

1. **Lower**: DwarFS layer mount points (contain `<name>/usr/...` at top level)
2. **Upper**: `host_data/roots/` (writable, same structure)
3. **Merged at**: `instance/{PID}/mount/`

The merged mount shows all root systems: `mount/debian-bookworm/`, `mount/arch-rolling/`, etc.

bwrap then binds the **subdirectory** of the merged mount as the container root:

```
--bind  instance/{PID}/mount/debian-bookworm  /
```

**BUILTIN (native overlay)**

bwrap's `--overlay` handles overlay natively. Since `--overlay ... /` replaces the container root entirely, the overlay sources must point at the active root's subdirectory within each layer:

```
--overlay-src  instance/layers/0/debian-bookworm
--overlay-src  instance/layers/1/debian-bookworm
--overlay      roots/debian-bookworm  work/{PID}  /
```

This overlays only the active root's slice from each DwarFS layer with the active root's writable directory. The container sees `/usr/bin/bash` directly.

## Constraints and Fallbacks

- **Casefold requires a FUSE backend.** CIOPFS wraps a FUSE mount point, which the native overlay does not expose — `casefold` with `builtin` is a hard boot error, with no automatic backend switch. See [Casefold Incompatibility](../reference/configuration/overlays.md#casefold-incompatibility).
- **BUILTIN retries as UNIONFS on `SYS_mount` failure.** When a `builtin` launch fails specifically with a bwrap `SYS_mount` error, the whole launch transparently retries with UNIONFS — per launch, never persisted. See [Troubleshooting](../reference/configuration/overlays.md#builtin-fails-to-mount).
- **The package builder maps BUILTIN to UNIONFS.** `fim-root builder install` on a layered image needs a host-side writable merge, and bwrap's native overlay exists only inside the sandbox — so a BUILTIN configuration uses unionfs for the install's [merged build view](layers.md#layers-and-the-package-builder-merged-build-view); explicit FUSE choices are kept.