---
tags:
  - howto
  - layers
---

# External Layer Directories

Load multiple layer files automatically by pointing to directories instead of individual files.

## What are Layer Directories?

Layer directories provide a convenient way to load multiple external layers by specifying directories rather than individual files. FlatImage automatically scans these directories and mounts all valid layer files found within them.

**Benefits:**

- **Batch loading**: Mount multiple layers with a single directory path
- **Simplified management**: Organize layers in directories by category or purpose
- **Automatic discovery**: New layers added to directories are automatically loaded

## Managed Layers Directory

FlatImage automatically maintains a **managed layers directory** at `.{BINARY}.data/layers/` (available via `FIM_DIR_LAYERS`). All layers in this directory are **automatically mounted** on every run without needing to specify them in `FIM_LAYERS`.

**Created by:**
- `fim-layer overlay save --to=@layers` - Saves layers here with auto-increment naming (layer-000.layer, layer-001.layer, etc.)

**Benefits:**
- Always available without manual configuration
- Survives across runs
- Perfect for building incremental layer stacks

## FIM_LAYERS: Additional Layer Discovery

The `FIM_LAYERS` environment variable accepts both directories and files for loading **additional** external layers beyond the managed directory.

### Basic Usage

```bash
# Single directory
FIM_LAYERS="./layers" ./app.flatimage

# Multiple directories (colon-separated)
FIM_LAYERS="./base-layers:./app-layers" ./app.flatimage

# Absolute paths
FIM_LAYERS="/opt/shared-layers:/home/user/custom-layers" ./app.flatimage
```

### How Directory Scanning Works

**Important characteristics:**

1. **Non-recursive**: Only scans direct children of each directory (subdirectories are ignored)
2. **Regular files only**: Excludes directories, symlinks, device files, and special files
3. **Alphabetical order**: Files within each directory are loaded in alphabetical order
4. **No extension filtering**: All regular files are validated as layer files (DWARFS type)
5. **Permissive errors**: Invalid files are skipped and processing continues; the skip warning is visible with `FIM_DEBUG=1`

**Example directory structure:**

```
~/layers/
├── 01-audio.layer           ← Mounted (alphabetical: first)
├── 02-networking.layer      ← Mounted (alphabetical: second)
├── 03-gpu-nvidia.layer      ← Mounted (alphabetical: third)
├── readme.txt               ← Scanned, skipped (not a valid layer)
├── backup.layer.bak         ← Scanned, skipped (not a valid layer)
├── subdir/                  ← Ignored (not a regular file)
│   └── nested.layer         ← NOT mounted (not in top level)
└── symlink.layer -> ...     ← Ignored (not a regular file)
```

**Result**: Only `01-audio.layer`, `02-networking.layer`, and `03-gpu-nvidia.layer` are mounted, in that order.

## Example: Organized Layer Directory Structure

### Step 1: Download and Setup

```bash
# Download core FlatImage
wget -O app.flatimage {{ FLATIMAGE_RELEASE_URL }}/core-x86_64.flatimage
chmod +x app.flatimage

# Initialize Alpine root
./app.flatimage fim-root builder --from alpine:v3.21 install busybox

# Configure permissions
./app.flatimage fim-perms add network xorg wayland audio gpu

# Create organized directory structure
mkdir -p layers/base
mkdir -p layers/desktop
```

### Step 2: Create Base System Layers

Build foundational layers with numbered prefixes for ordering:

```bash
# Create display layer
./app.flatimage fim-root builder --from alpine:v3.21 install mesa-dri-gallium
./app.flatimage fim-layer overlay save --to=./layers/base/00-display.layer

# Create audio layer
./app.flatimage fim-root builder --from alpine:v3.21 install alsa-lib
./app.flatimage fim-layer overlay save --to=./layers/base/01-audio.layer

# Create GPU layer
./app.flatimage fim-root builder --from alpine:v3.21 install mesa-vulkan-ati
./app.flatimage fim-layer overlay save --to=./layers/base/02-gpu.layer

# Create fonts layer
./app.flatimage fim-root builder --from alpine:v3.21 install font-dejavu
./app.flatimage fim-layer overlay save --to=./layers/base/03-fonts.layer
```

**Directory structure now:**
```
layers/base/
├── 00-display.layer
├── 01-audio.layer
├── 02-gpu.layer
└── 03-fonts.layer
```

### Step 3: Create Desktop Application Layers

Build the application layers (each is built independently; they are combined with the base at run time):

```bash
# Create Firefox layer
./app.flatimage fim-root builder --from alpine:v3.21 install firefox
./app.flatimage fim-layer overlay save --to=./layers/desktop/firefox.layer

# Create GIMP layer
./app.flatimage fim-root builder --from alpine:v3.21 install gimp
./app.flatimage fim-layer overlay save --to=./layers/desktop/gimp.layer

# Create LibreOffice layer
./app.flatimage fim-root builder --from alpine:v3.21 install libreoffice
./app.flatimage fim-layer overlay save --to=./layers/desktop/libreoffice.layer
```

**Directory structure now:**
```
layers/
├── base/
│   ├── 00-display.layer
│   ├── 01-audio.layer
│   ├── 02-gpu.layer
│   └── 03-fonts.layer
└── desktop/
    ├── firefox.layer
    ├── gimp.layer
    └── libreoffice.layer
```

### Step 4: Run with Different Layer Combinations

Load different combinations by specifying directories:

```bash
# Run Firefox with base + desktop layers
mkdir -p data/firefox
FIM_DIR_DATA=$PWD/data/firefox \
FIM_LAYERS="$PWD/layers/base:$PWD/layers/desktop" \
  ./app.flatimage fim-exec firefox

# Run GIMP with base + desktop layers
mkdir -p data/gimp
FIM_DIR_DATA=$PWD/data/gimp \
FIM_LAYERS="$PWD/layers/base:$PWD/layers/desktop" \
  ./app.flatimage fim-exec gimp

# Run LibreOffice with base + desktop layers
mkdir -p data/libreoffice
FIM_DIR_DATA=$PWD/data/libreoffice \
FIM_LAYERS="$PWD/layers/base:$PWD/layers/desktop" \
  ./app.flatimage fim-exec libreoffice
```

## Controlling Load Order with Naming

Since files within a directory are loaded alphabetically, use prefixes to control ordering:

### Numeric Prefixes

```
layers/
├── 00-base-system.layer      ← First
├── 01-audio-support.layer    ← Second
├── 02-gpu-drivers.layer      ← Third
├── 10-applications.layer     ← Fourth
└── 99-overrides.layer        ← Last
```

### Descriptive Prefixes

```
layers/
├── base-alpine.layer         ← Alphabetically first
├── drivers-audio.layer       ← Second
├── drivers-gpu.layer         ← Third
└── utils-system.layer        ← Last
```

### Date-Based Versioning

```
layers/base/
├── 2024-01-15-audio.layer
├── 2024-02-10-gpu.layer
└── 2024-03-05-fonts.layer
```

## Mixing Directories and Files

You can freely mix directories and files in `FIM_LAYERS`. They are processed in the order specified:

```bash
# Load base layers from directory, then specific override file
FIM_LAYERS="$PWD/layers/base:$PWD/overrides/custom-config.layer" \
  ./app.flatimage fim-exec bash
```

**Layer loading order:**

1. Embedded chain (base layer + committed layers, in binary order)
2. Managed `host_data/layers/` directory (the auto-mounted `<data>/layers/`)
3. **FIM_LAYERS** (directories and files, processed left-to-right)
4. Overlay layer (writable)

This allows precise control: the managed `host_data/layers/` directory holds the
layers an image always mounts, and `FIM_LAYERS` stacks on top of them for a single
launch, so a `FIM_LAYERS` file overrides the same path in the managed directory.

## Creating Launcher Scripts

Make layer combinations easy to launch with shell scripts:

### Firefox Launcher

Create `firefox.sh`:

```bash
#!/bin/sh
DIR_SCRIPT="$(cd "$(dirname "$0")" && pwd)"
export FIM_DIR_DATA="$DIR_SCRIPT/data/firefox"
export FIM_LAYERS="$DIR_SCRIPT/layers/base:$DIR_SCRIPT/layers/desktop"
"$DIR_SCRIPT/app.flatimage" fim-exec firefox "$@"
```

### GIMP Launcher

Create `gimp.sh`:

```bash
#!/bin/sh
DIR_SCRIPT="$(cd "$(dirname "$0")" && pwd)"
export FIM_DIR_DATA="$DIR_SCRIPT/data/gimp"
export FIM_LAYERS="$DIR_SCRIPT/layers/base:$DIR_SCRIPT/layers/desktop"
"$DIR_SCRIPT/app.flatimage" fim-exec gimp "$@"
```

### LibreOffice Launcher

Create `libreoffice.sh`:

```bash
#!/bin/sh
DIR_SCRIPT="$(cd "$(dirname "$0")" && pwd)"
export FIM_DIR_DATA="$DIR_SCRIPT/data/libreoffice"
export FIM_LAYERS="$DIR_SCRIPT/layers/base:$DIR_SCRIPT/layers/desktop"
"$DIR_SCRIPT/app.flatimage" fim-exec libreoffice "$@"
```

### Make Executable and Run

```bash
# Make scripts executable
chmod +x firefox.sh gimp.sh libreoffice.sh

# Launch applications (can be run from any directory)
./firefox.sh &
./gimp.sh &
./libreoffice.sh &
```

## Learn More

- [External Layer Files](layer-files.md) - Using specific files in FIM_LAYERS
- [Mount a Layer at a Path](mount-a-layer.md) - Bind a layer at a fixed container path instead of merging it
- [fim-layer](../../reference/cmd/layer.md) - Complete layer management documentation
- [Commit Changes](../getting-started/commit-changes.md) - Different commit modes explained
- [Architecture: Layers](../../architecture/layers.md) - Technical details of layered filesystem
- [Architecture: Filesystem](../../architecture/filesystem.md) - Filesystem architecture overview
- [Environment Variables](../../reference/environment.md) - Environment variables reference
