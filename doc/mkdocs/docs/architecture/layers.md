---
tags:
  - architecture
  - layers
  - filesystem
---

# Filesystem Layers

## Overview

FlatImage uses a **layered filesystem architecture** to provide:

- **Compressed read-only base layers** (DwarFS)
- **Writable overlay layer** for temporary changes
- **Optional case-insensitive layer** for Windows compatibility
- **Incremental layer commits** for persistent changes

This architecture enables efficient storage, fast startup, and flexible layer management.

## Filesystem Stack

The complete filesystem stack (from top to bottom):

```
┌─────────────────────────────────────┐
│  Container Root (/)                 │ ← What the container sees
├─────────────────────────────────────┤
│  CIOPFS (optional)                  │ ← Case-insensitive layer
│  Case-folding overlay               │ ← Only if casefold enabled
├─────────────────────────────────────┤
│  Overlay Layer                      │ ← Writable layer
│  (UnionFS / OverlayFS / BUILTIN)    │ ← Selected by fim-overlay
├─────────────────────────────────────┤
│  DwarFS Layers (managed)            │ ← $FIM_DIR_DATA/layers/ (auto-mounted)
├─────────────────────────────────────┤
│  DwarFS Layers (external)           │ ← FIM_LAYERS
├─────────────────────────────────────┤
│  DwarFS Layer 2 (committed)         │ ← fim-layer overlay save
├─────────────────────────────────────┤
│  DwarFS Layer 1 (committed)         │ ← fim-layer overlay save
├─────────────────────────────────────┤
│  DwarFS Layer 0 (base)              │ ← Built-in base filesystem
└─────────────────────────────────────┘
```

**Data flow:** When the container reads a file, it searches from top to bottom. The first layer containing the file wins. This enables **copy-on-write** behavior.

**Layer sources and stack order**

Every run gathers layers from three sources, in this fixed order (bottom of the stack first):

1. **In-binary layers** — the length-prefixed chain appended to the ELF after the reserved space: the base filesystem plus every `fim-layer overlay save` / `fim-layer stack add` commit, in append order.
2. **External layers** — the colon-separated files and directories named by `FIM_LAYERS`, in the order given.
3. **Managed layers** — every layer file in `$FIM_DIR_DATA/layers/` (`FIM_DIR_LAYERS`), mounted automatically on every run.

A later source mounts higher in the stack, so for any path that exists in several layers the topmost copy wins. The same gathered stack serves every consumer of the filesystem: the sandbox launch, the read-only capsule-scan merge, and the package builder's merged build view (below).

## Layer Types

### DwarFS Compressed Layers

**DwarFS** is a high-compression read-only filesystem that provides:

- **Extreme compression ratios** (better than squashfs)
- **Fast on-the-fly decompression** via FUSE
- **Metadata caching** for improved performance

**Layer Mounting**

DwarFS layers are mounted with offset parameters:

```bash
dwarfs -o offset={OFFSET} -o imagesize={SIZE} {BINARY} {MOUNTPOINT}
```

- **offset:** Byte position in binary where filesystem begins
- **imagesize:** Size of the filesystem in bytes
- **BINARY:** The FlatImage executable itself
- **MOUNTPOINT:** Where to mount (e.g., `/tmp/fim/app/.../layers/0/`)

**Magic Number Validation**

Embedded layers are stored as a **length-prefixed chain** on the binary's tail:
each entry is an 8-byte little-endian size followed by that many bytes of DwarFS
data. The mounting code walks the chain — read the 8-byte size, validate the
`DWARFS` magic (6 bytes) at the data offset, advance by `8 + size`, repeat — so
offsets come from the size prefixes, and the magic is a per-layer integrity check
rather than a locator:

```cpp
bool is_dwarfs = (bytes[0..5] == "DWARFS");
```

**Layer Locations**

1. **Embedded layers:** Stored in binary after reserved space
    - Offset: `FIM_RESERVED_OFFSET + FIM_RESERVED_SIZE`
    - Created during build or with `fim-layer overlay save`

2. **External layers:** `FIM_LAYERS` environment variable
    - Accepts both directories and specific files (colon-separated)
    - Directories are scanned non-recursively for all regular files in alphabetical
      order, each validated by DwarFS magic (no extension filtering)
    - Files are mounted in the exact order specified

3. **Managed layers:** `$FIM_DIR_DATA/layers/` (`FIM_DIR_LAYERS`)
    - Auto-numbered files written by `fim-layer overlay save --to="$FIM_DIR_LAYERS"`
    - Mounted automatically on every run, after the embedded and `FIM_LAYERS` sources

### Overlay Filesystems

The overlay layer provides **writable storage** on top of the read-only DwarFS layers. FlatImage supports three backends — UnionFS-FUSE, FUSE-OverlayFS, and the sandbox-native BUILTIN — selected by `fim-overlay`. See [Overlays](overlays.md) for the backends, their trade-offs, and how each maps the stack onto the container root.

### Case-Insensitive Layer (CIOPFS)

**CIOPFS** (Case-Insensitive On Purpose FS) provides Windows-compatible filesystem behavior.

**Why It's Needed**

**Linux filesystems** are **case-sensitive:**
```bash
$ touch readme.txt README.txt
$ ls
readme.txt  README.txt  # Both files exist
```

**Windows filesystems** are **case-insensitive:**
```
C:\> echo test > readme.txt
C:\> type README.TXT
test  # Same file
```

**Problem:** Wine/Proton applications expect case-insensitive behavior. Without it, games may fail to find assets like `Textures/Sky.DDS` if the code references `textures/sky.dds`.

**How It Works**

CIOPFS is mounted **on top of** the overlay layer:

```
┌─────────────────────────────────┐
│ CIOPFS Mount                    │ ← /tmp/fim/app/.../instance/{PID}/mount/
│ (case-insensitive view)         │
├─────────────────────────────────┤
│ Overlay Layer                   │ ← .{BINARY}.data/casefold/
│ (case-sensitive storage)        │
└─────────────────────────────────┘
```

**Access:**

- Writing: `file.TXT` is stored as `file.txt` (lowercase)
- Reading: `FILE.txt`, `file.TXT`, `File.Txt` all access the same file

**Limitations**

- **Not case-preserving:** Files are stored in lowercase
- **Cannot be used with BUILTIN overlay**
- Adds slight FUSE overhead

**Example:**
```bash
# Enable casefold
$ ./app.flatimage fim-options add casefold

# Create file
$ ./app.flatimage fim-exec touch /MyFile.TXT

# Access with different casing
$ ./app.flatimage stat /myfile.txt    # Works
$ ./app.flatimage stat /MYFILE.TXT    # Works
$ ./app.flatimage stat /MyFile.TXT    # Works

# Disable casefold
$ ./app.flatimage fim-options del casefold

# Now only lowercase works
$ ./app.flatimage stat /myfile.txt    # Works
$ ./app.flatimage stat /MyFile.TXT    # Not found
```

## Layer Management Operations

### Creating External Layers

Compress a directory into a standalone DwarFS layer file via `--from`/`--to`:

```bash
./app.flatimage fim-layer overlay save --from=/path/to/directory --to=./layer.dwarfs
```

**Compression level** (0-9) can be controlled via `FIM_COMPRESSION_LEVEL`:

```bash
FIM_COMPRESSION_LEVEL=9 ./app.flatimage fim-layer overlay save --from=/path/to/directory --to=./file.layer
```

- **Lower (0-3):** Faster compression, larger files
- **Medium (4-7):** Balanced (default: 7)
- **Higher (8-9):** Slower compression, smaller files

### Saving the Overlay

`fim-layer overlay save` provides three destination forms by varying `--to`, each suited to different workflows:

**Form 1: Default — Embed in Executable**

Append the overlay directly to the FlatImage binary for a self-contained deployment:

```bash
./app.flatimage fim-layer overlay save
```

**What happens:**

1. Overlay directory (`.{BINARY}.data/roots/`) is compressed to DwarFS
2. DwarFS layer is appended to the binary
3. Overlay directory is cleared
4. Next run mounts the new committed layer

**Effect:** Changes become permanent and portable within the single executable.

**Use cases:**

- Creating standalone portable applications
- Distributing self-contained binaries
- Permanent installations that should always be available
- Simple deployments where everything is in one file

---

**Form 2: Managed Directory — Auto-numbered**

Save the layer to the managed layers directory (`$FIM_DIR_DATA/layers/`) with automatic naming. When `--to` resolves to an existing directory, the parser writes an auto-numbered file inside it:

```bash
./app.flatimage fim-layer overlay save --to="$FIM_DIR_LAYERS"
```

**What happens:**

1. Overlay directory is compressed to DwarFS
2. Layer is saved as `layer-XXX.layer` with auto-incremented number (e.g., `layer-000.layer`, `layer-001.layer`)
3. Layer is stored in `.{BINARY}.data/layers/` directory
4. Overlay directory is cleared
5. Layers in this directory are **automatically mounted** on every run

**Effect:** Creates organized, numbered layers in a standard location that are always available.

**Use cases:**

- Building modular layer collections
- Organizing layers systematically
- Easy layer management without manual naming
- Development and testing workflows

**Layer naming:**

- First layer: `layer-000.layer`
- Second layer: `layer-001.layer`
- The number is zero-padded to three digits (`layer-{:03d}.layer`). The maximum is
  `layer-999.layer`; attempting a 1000th managed layer fails with
  `E::Maximum number of layers exceeded`

**Automatic mounting:**

- All layers in `.{BINARY}.data/layers/` are automatically loaded on every run
- No need to specify them in `FIM_LAYERS`
- Available via `FIM_DIR_LAYERS` environment variable

---

**Form 3: Custom File Path**

Save the layer to a specific file path for maximum flexibility:

```bash
./app.flatimage fim-layer overlay save --to=./custom/path/my-layer.dwarfs
```

**What happens:**

1. Overlay directory is compressed to DwarFS
2. Layer is saved to the specified path (fails with `E::Destination file already
   exists` if the path is an existing regular file — `save` never overwrites)
3. Overlay directory is cleared

**Effect:** Creates a reusable layer file at your chosen location.

**Use cases:**

- Creating reusable layer packages for distribution
- Sharing layers with other users or systems
- Version control of individual layers
- Custom organization schemes

**Example workflow:**
```bash
# Install packages
./app.flatimage fim-root builder --from arch:rolling install nodejs npm

# Save to custom location
./app.flatimage fim-layer overlay save --to=./layers/nodejs-v20.layer

# Later, load this layer in another FlatImage
FIM_LAYERS=./layers/nodejs-v20.layer ./another-app.flatimage
```

---

**Comparison Table**

| Mode | Location | Naming | Portability | Best For |
|------|----------|--------|-------------|----------|
| **binary** | Inside executable | N/A (embedded) | ✅ Self-contained | Distribution, standalone apps |
| **layer** | `.data/layers/` | Auto-increment | ⚠️ External file | Development, modular builds |
| **file** | Custom path | User-defined | ⚠️ External file | Sharing, reusable packages |

### Loading External Layers

**Load from directory:**
```bash
FIM_LAYERS=/path/to/layers ./app.flatimage
```

All layer files in `/path/to/layers/` are mounted.

**Load specific files:**
```bash
FIM_LAYERS=/path/to/layer1.layer:/path/to/layer2.layer ./app.flatimage
```

Layers are mounted in the order specified.

i**Mix directories and files:**
```bash
FIM_LAYERS=/path/to/base-layers:/path/to/specific.layer:/another/dir ./app.flatimage
```

Directories and files can be freely mixed in any order.

**Use cases:**

- Sharing layers across multiple FlatImages
- Development: test layers without embedding
- Layer distribution: download and mount external layers

## Layers and the Package Builder (Merged Build View)

`fim-root builder install` runs flatroot as a host subprocess, outside the sandbox. Layers therefore matter to it differently than to a launch, and the builder handles each source state explicitly:

| Layer state | Builder behavior |
|---|---|
| **No layers at all** | flatroot installs directly into the upper (`roots/<name>/`). No mounts, no guard — the upper is the only truth. |
| **Any layers present** (in-binary, `FIM_LAYERS`, or managed) | The builder first mounts the full layer stack plus a **writable host-side merge** (the configured FUSE backend is kept; a BUILTIN configuration maps to unionfs for the install — the project's standard FUSE fallback — since bwrap's native overlay exists only inside the sandbox), and flatroot installs into `instance/{PID}/mount/<name>` — the merged view. Writes copy-up into `roots/` as usual. |
| **Layers that fail the DwarFS probe** | Skipped with a warning; if nothing mounts, the install falls back to the bare upper exactly like a layerless image. |
| **Foreign/bare layers** (content at the top level, no `<root>/` prefix) | Their files merge at the tree root, not under any root name; an install into a named root is unaffected by them. |

The merged view is what makes installs **incremental across commits**: flatroot's install record (`.flatroot/` inside each root) travels into every committed layer, so after `overlay save` prunes the upper, the next install still sees the record through the merge — already-installed packages are skipped, only the delta is downloaded and extracted, and flatroot's same-origin guardrail can again refuse a foreign source into an existing root. Post-install phases (ldconfig, maintainer-script replay) also run against the complete merged tree, so scripts of newly installed packages can execute base binaries that live in committed layers.

Each new install rewrites the cumulative record through the merge (a copy-up into the upper), and the next `overlay save` commits it — so the topmost layer always carries the freshest record, with no extra bookkeeping.

Because the merge shares the upper directory with sandbox sessions — and an overlay's upper must never be modified out-of-band — an `install` on a layered image takes the same single-instance guard a launch takes: it waits up to `FIM_INSTANCE_TIMEOUT` (seconds, default 60) for a running instance on the same data directory, and running instances likewise wait for it.