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
│  DwarFS Layer N (external)          │ ← FIM_LAYERS
├─────────────────────────────────────┤
│  DwarFS Layer 2 (committed)         │ ← fim-layer overlay save
├─────────────────────────────────────┤
│  DwarFS Layer 1 (committed)         │ ← fim-layer overlay save
├─────────────────────────────────────┤
│  DwarFS Layer 0 (base)              │ ← Built-in base filesystem
└─────────────────────────────────────┘
```

**Data flow:** When the container reads a file, it searches from top to bottom. The first layer containing the file wins. This enables **copy-on-write** behavior.

## Layer Types

### 1. DwarFS Compressed Layers

**DwarFS** is a high-compression read-only filesystem that provides:

- **Extreme compression ratios** (better than squashfs)
- **Fast on-the-fly decompression** via FUSE
- **Metadata caching** for improved performance

#### Layer Mounting

DwarFS layers are mounted with offset parameters:

```bash
dwarfs -o offset={OFFSET} -o imagesize={SIZE} {BINARY} {MOUNTPOINT}
```

- **offset:** Byte position in binary where filesystem begins
- **imagesize:** Size of the filesystem in bytes
- **BINARY:** The FlatImage executable itself
- **MOUNTPOINT:** Where to mount (e.g., `/tmp/fim/app/.../layers/0/`)

#### Magic Number Validation

Embedded layers are stored as a **length-prefixed chain** on the binary's tail:
each entry is an 8-byte little-endian size followed by that many bytes of DwarFS
data. The mounting code walks the chain — read the 8-byte size, validate the
`DWARFS` magic (6 bytes) at the data offset, advance by `8 + size`, repeat — so
offsets come from the size prefixes, and the magic is a per-layer integrity check
rather than a locator:

```cpp
bool is_dwarfs = (bytes[0..5] == "DWARFS");
```

#### Layer Locations

1. **Embedded layers:** Stored in binary after reserved space
    - Offset: `FIM_RESERVED_OFFSET + FIM_RESERVED_SIZE`
    - Created during build or with `fim-layer overlay save`

2. **External layers:** `FIM_LAYERS` environment variable
    - Accepts both directories and specific files (colon-separated)
    - Directories are scanned non-recursively for all regular files in alphabetical
      order, each validated by DwarFS magic (no extension filtering)
    - Files are mounted in the exact order specified

### 2. Overlay Filesystems

The overlay layer provides **writable storage** on top of read-only DwarFS layers. FlatImage supports three overlay backends:

#### UnionFS-FUSE (Type: UNIONFS)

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

#### FUSE-OverlayFS (Type: OVERLAYFS)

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

#### Sandbox Native (Type: BUILTIN)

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

### 3. Case-Insensitive Layer (CIOPFS)

**CIOPFS** (Case-Insensitive On Purpose FS) provides Windows-compatible filesystem behavior.

#### Why It's Needed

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

#### How It Works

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

#### Limitations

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

#### Form 1: Default — Embed in Executable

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

#### Form 2: Managed Directory — Auto-numbered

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

#### Form 3: Custom File Path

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

#### Comparison Table

| Mode | Location | Naming | Portability | Best For |
|------|----------|--------|-------------|----------|
| **binary** | Inside executable | N/A (embedded) | ✅ Self-contained | Distribution, standalone apps |
| **layer** | `.data/layers/` | Auto-increment | ⚠️ External file | Development, modular builds |
| **file** | Custom path | User-defined | ⚠️ External file | Sharing, reusable packages |

### Loading External Layers

#### Load from directory:
```bash
FIM_LAYERS=/path/to/layers ./app.flatimage
```

All layer files in `/path/to/layers/` are mounted.

#### Load specific files:
```bash
FIM_LAYERS=/path/to/layer1.layer:/path/to/layer2.layer ./app.flatimage
```

Layers are mounted in the order specified.

#### Mix directories and files:
```bash
FIM_LAYERS=/path/to/base-layers:/path/to/specific.layer:/another/dir ./app.flatimage
```

Directories and files can be freely mixed in any order.

**Use cases:**

- Sharing layers across multiple FlatImages
- Development: test layers without embedding
- Layer distribution: download and mount external layers