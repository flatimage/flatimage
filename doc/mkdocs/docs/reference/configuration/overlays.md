---
tags:
  - reference
  - overlay
  - filesystem
---

# Overlays

## Overview

FlatImage uses overlay filesystems to provide writable access on top of compressed read-only layers. The overlay system is crucial for allowing applications to modify files while preserving the immutable base layers.

## Available Overlay Types

FlatImage supports three overlay implementations, each with different characteristics:

### BUILTIN (Default)

**Sandbox Native Overlay** uses the sandbox backend's built-in overlay support (e.g., bubblewrap's `--overlay` option with the kernel's overlayfs).

**Advantages:**
- Fastest performance (no FUSE overhead)
- Native kernel implementation
- Direct syscall access

**Limitations:**
- Cannot be used with case-insensitive filesystem (casefold)
- Requires kernel overlayfs support
- May fail with `SYS_mount` syscall restrictions on some systems (FlatImage then
  auto-retries that launch with UNIONFS — see [Troubleshooting](#builtin-fails-to-mount))

**Use when:**
- Maximum performance is needed
- Not using Wine/Proton (which requires casefold)
- Running on modern kernels with overlayfs support

### OVERLAYFS

**FUSE-OverlayFS** is a userspace implementation of overlay filesystems. FlatImage
bundles the upstream `fuse-overlayfs` project as a tool named `overlayfs` and
searches PATH for `overlayfs`.

**Advantages:**
- Good performance
- Works with casefold enabled
- No special kernel requirements
- Compatible with restricted environments

**Limitations:**
- FUSE overhead (slower than BUILTIN)
- Requires the `overlayfs` binary in PATH

**Use when:**
- BUILTIN is incompatible (casefold enabled)
- Running in environments without overlayfs kernel support
- Need balance between performance and compatibility

### UNIONFS

**UnionFS-FUSE** is a userspace union filesystem using the `unionfs-fuse` binary.

**Advantages:**
- Maximum compatibility
- Works with casefold enabled
- The recommended fallback when BUILTIN is unavailable
- Reliable across different systems

**Limitations:**
- Slowest performance
- FUSE overhead
- Requires `unionfs` binary in PATH

**Use when:**
- Other overlays fail
- Running in highly restricted environments
- Compatibility is more important than performance

## Configuration Methods

### Permanent Configuration

Use the [`fim-overlay`](../cmd/overlay.md) command to set the overlay type permanently:

```bash
# Set to BUILTIN (default, fastest)
./app.flatimage fim-overlay set builtin

# Set to OVERLAYFS (good performance, compatible with casefold)
./app.flatimage fim-overlay set overlayfs

# Set to UNIONFS (maximum compatibility)
./app.flatimage fim-overlay set unionfs
```

The setting is stored in the FlatImage binary's reserved space (1 byte at offset 16) and persists across all executions.

### Temporary Override

Use the `FIM_OVERLAY` environment variable to override the overlay type for a single execution:

```bash
# Test with different overlays
FIM_OVERLAY=builtin ./app.flatimage fim-exec command
FIM_OVERLAY=overlayfs ./app.flatimage fim-exec command
FIM_OVERLAY=unionfs ./app.flatimage fim-exec command
```

This is useful for:
- Performance testing before committing to a permanent setting
- Troubleshooting overlay-related issues
- One-off executions with specific requirements

### Configuration Priority

FlatImage determines which overlay to use in this order (highest to lowest priority):

1. **Environment Variable:** `FIM_OVERLAY` (temporary override)
2. **Reserved Space:** Value set with `fim-overlay set` (permanent)
3. **Default:** BUILTIN if nothing is configured

## Casefold Incompatibility

The `casefold` option (CIOPFS) cannot stack on top of the BUILTIN overlay — CIOPFS
needs a FUSE mount point to wrap, which the native overlay does not expose. There
is **no automatic fallback**: if `casefold` is enabled while the overlay backend
is `builtin`, boot fails with a hard error:

```
E::casefold is incompatible with builtin overlay
```

To use casefold, set a FUSE backend explicitly first:

```bash
./app.flatimage fim-overlay set unionfs    # or overlayfs
./app.flatimage fim-options add casefold
```

## How Overlay Layers Work

FlatImage stacks multiple filesystem layers to create a unified view:

```
┌──────────────────────────────────────┐
│  Upper Directory (writable)          │  ← {BINARY_DIR}/.{BINARY_NAME}.data/roots/{ROOT}/
│  - New files and modifications       │  ← Persists across runs
│  - Per-instance changes              │
├──────────────────────────────────────┤
│  DwarFS Layer N (read-only)          │  ← Last commit
├──────────────────────────────────────┤
│  DwarFS Layer 1 (read-only)          │  ← Second commit
├──────────────────────────────────────┤
│  DwarFS Layer 0 (read-only)          │  ← Base system
└──────────────────────────────────────┘
         ↓ merged into ↓
┌──────────────────────────────────────┐
│  Mount Point (unified view)          │  ← /tmp/fim/app/.../instance/{PID}/mount/
└──────────────────────────────────────┘
```

### Layer Locations

- **Upper Directory (writable):** `{BINARY_DIR}/.{BINARY_NAME}.data/roots/{ROOT}/`
  (the active root system's `{ROOT}` subdirectory under `roots/`)
  - Stores all modifications
  - Persists across multiple runs
  - Can be committed to create new read-only layers

- **Work Directory (temporary):** `{BINARY_DIR}/.{BINARY_NAME}.data/work/{PID}/`
  - Overlay filesystem metadata
  - Per-instance (unique for each PID)
  - Cleaned up after exit

- **DwarFS Layers (read-only):** `/tmp/fim/app/{COMMIT}_{TIMESTAMP}/instance/{PID}/layers/{N}/`
  - Compressed with high ratio
  - Immutable after creation
  - Can be stacked infinitely

## Performance Comparison

Test the performance of different overlay types using this benchmark:

```bash
# Test BUILTIN performance
time env FIM_OVERLAY=builtin ./app.flatimage fim-exec bash -c \
  'for i in {1..1000}; do touch /tmp/test-$i; done'

# Test OVERLAYFS performance
time env FIM_OVERLAY=overlayfs ./app.flatimage fim-exec bash -c \
  'for i in {1..1000}; do touch /tmp/test-$i; done'

# Test UNIONFS performance
time env FIM_OVERLAY=unionfs ./app.flatimage fim-exec bash -c \
  'for i in {1..1000}; do touch /tmp/test-$i; done'
```

**Expected Results (approximate):**
- **BUILTIN:** 1.0x (baseline, fastest)
- **OVERLAYFS:** 1.2-1.5x slower than BUILTIN
- **UNIONFS:** 1.5-2.5x slower than BUILTIN

Actual performance varies based on:
- Workload type (many small files vs. few large files)
- Kernel version
- Filesystem configuration
- Hardware capabilities

## Best Practices

### Choosing an Overlay

1. **Start with BUILTIN** (default)
   - Best performance for most use cases
   - Works for standard applications

2. **Switch to OVERLAYFS if:**
   - Using Wine/Proton (requires casefold)
   - BUILTIN fails with SYS_mount errors
   - Need compatibility with more systems

3. **Use UNIONFS if:**
   - Both BUILTIN and OVERLAYFS fail
   - Running in highly restricted environments
   - Reliability is paramount

### Testing Before Committing

Always test with temporary override before setting permanently:

```bash
# Test the overlay first
export FIM_OVERLAY=overlayfs
./app.flatimage fim-exec your-application

# If it works well, make it permanent
./app.flatimage fim-overlay set overlayfs
```

### Verifying Configuration

Check your current overlay setting:

```bash
./app.flatimage fim-overlay show
```

## Troubleshooting

### BUILTIN Fails to Mount

**Symptom:** A bubblewrap `SYS_mount` error appears when the overlay backend is `builtin`.

**Cause:** Kernel overlay (`mount`) syscalls are restricted by security policies, or the kernel lacks unprivileged overlayfs support.

**Automatic recovery:** When BUILTIN fails specifically with a `SYS_mount` error,
FlatImage transparently retries the entire launch with UNIONFS (logging
`E::Bwrap failed SYS_mount, retrying with fuse-unionfs...`), so the application
still starts. This fallback applies only to the `SYS_mount` failure of the
`builtin` backend, it is per-launch, and it is not persisted to the binary. (Note
this is distinct from the casefold + `builtin` combination, which is a hard error
with no fallback — see [Casefold Incompatibility](#casefold-incompatibility).)

**Solution (make it permanent):** To skip the failing BUILTIN attempt on every run,
set a FUSE backend explicitly:
```bash
./app.flatimage fim-overlay set overlayfs
```

### Overlay Not Found

**Symptom:** Error about missing `overlayfs` or `unionfs` binary

**Cause:** Required overlay binary not in PATH

**Solution:**
- Install the missing package on your host system
- Switch to a different overlay type
- Use BUILTIN (no external binary needed)

### Poor Performance

**Symptom:** Slow file operations in container

**Cause:** Inefficient overlay implementation for your workload

**Solution:** Test different overlays and choose the fastest:
```bash
# Run benchmark with each overlay type
for overlay in builtin overlayfs unionfs; do
  echo "Testing $overlay..."
  time env FIM_OVERLAY=$overlay ./app.flatimage fim-exec your-workload
done
```

## Related Commands

- [`fim-overlay`](../cmd/overlay.md) - Configure overlay type
- [`fim-options`](../cmd/options.md) - Toggle runtime options (casefold, notify)
- [`fim-layer`](../cmd/layer.md) - Commit overlay changes to new layer
- [`fim-bind`](../cmd/bind.md) - Configure bind mounts

## Technical Details

### Storage in Binary

The overlay configuration is stored in the FlatImage binary's reserved space:
- **Offset:** 16 bytes from reserved space start (after the 8-byte permissions and 8-byte options bitfields)
- **Size:** 1 byte
- **Format:** Bitmask (1 << 1 = BUILTIN, 1 << 2 = OVERLAYFS, 1 << 3 = UNIONFS)

### BUILTIN Native Implementation

When using the builtin overlay, the overlay is configured via bubblewrap arguments:
```bash
bwrap --overlay-src {lower} --overlay {upper} {work} {mount} ...
```

The filesystem controller skips FUSE mount operations and passes overlay configuration directly to bubblewrap.

### FUSE Implementation

When using OVERLAYFS or UNIONFS, the filesystem controller mounts the overlay before starting bubblewrap:

**OVERLAYFS:**
```bash
overlayfs -f \
  -o squash_to_uid={uid} \
  -o squash_to_gid={gid} \
  -o lowerdir={layer0}:{layer1}:... \
  -o upperdir={upper} \
  -o workdir={work} \
  {mountpoint}
```

**UNIONFS:**
```bash
unionfs -f -o cow \
  {upper}=RW:{layerN}=RO:{layer1}=RO:{layer0}=RO \
  {mountpoint}
```

## See Also

- [Filesystem Architecture](../../architecture/filesystem.md)
- [Layers Architecture](../../architecture/layers.md)
- [How to Commit Changes](../../howto/getting-started/commit-changes.md)
