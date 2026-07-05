---
tags:
  - howto
  - layers
---

# External Layer Files

Create reusable, shareable layer files that can be loaded on demand without embedding them in the binary.

## What are External Layers?

External layers are compressed filesystem layers stored as separate files. They allow you to:

- Build modular application stacks
- Share layers between multiple FlatImages
- Load different combinations of software on demand
- Keep binaries small while maintaining flexibility
- Version control individual layers

## FIM_LAYERS: Base + Applications

This example creates a base layer with common packages, then separate layers for Firefox and GIMP.

### Step 1: Download and Setup

```bash
# Download core FlatImage
wget -O app.flatimage {{ FLATIMAGE_RELEASE_URL }}/core-x86_64.flatimage
chmod +x app.flatimage

# Initialize Alpine root
./app.flatimage fim-root builder --from alpine:v3.21 install busybox

# Configure permissions
./app.flatimage fim-perms add network xorg wayland audio gpu

# Create layers directory
mkdir -p layers
```

### Step 2: Create Base Layer

Install common dependencies that both applications need:

```bash
# Install base packages
./app.flatimage fim-root builder --from alpine:v3.21 install mesa-dri-gallium font-dejavu

# Commit to external file
./app.flatimage fim-layer overlay save --to=./layers/base.layer
```

The base layer is now saved as `./layers/base.layer`.

### Step 3: Create Firefox Layer

Install Firefox into its own layer:

```bash
# Install Firefox
./app.flatimage fim-root builder --from alpine:v3.21 install firefox

# Commit to external file
./app.flatimage fim-layer overlay save --to=./layers/firefox.layer
```

The Firefox layer is built independently of the base layer; the two are combined at run time (Step 5).

### Step 4: Create GIMP Layer

Install GIMP into its own layer:

```bash
# Install GIMP
./app.flatimage fim-root builder --from alpine:v3.21 install gimp

# Commit to external file
./app.flatimage fim-layer overlay save --to=./layers/gimp.layer
```

### Step 5: Run with Base + Firefox

Load base and Firefox layers together:

```bash
# Create the data directory
mkdir -p data/firefox
# Run with base + firefox layers
FIM_DIR_DATA=$PWD/data/firefox FIM_LAYERS="$PWD/layers/base.layer:$PWD/layers/firefox.layer" \
  ./app.flatimage fim-exec firefox
# Or alternatively
export FIM_LAYERS="$PWD/layers/base.layer"
FIM_DIR_DATA=$PWD/data/firefox FIM_LAYERS="$FIM_LAYERS:$PWD/layers/firefox.layer" \
  ./app.flatimage fim-exec firefox
```

Firefox launches with all base dependencies available!

### Step 6: Run with Base + GIMP

Switch to GIMP by loading different layers:

```bash
# Create the data directory
mkdir -p data/gimp
# Run with base + gimp layers
FIM_DIR_DATA=$PWD/data/gimp FIM_LAYERS="$PWD/layers/base.layer:$PWD/layers/gimp.layer" \
  ./app.flatimage fim-exec gimp
# Or alternatively
export FIM_LAYERS="$PWD/layers/base.layer"
FIM_DIR_DATA=$PWD/data/gimp FIM_LAYERS="$FIM_LAYERS:$PWD/layers/gimp.layer" \
  ./app.flatimage fim-exec gimp
```

GIMP launches with the same base dependencies!

## Understanding FIM_LAYERS

The `FIM_LAYERS` environment variable specifies external layers to load:

```bash
# Single layer
FIM_LAYERS="./layer.layer" ./app.flatimage

# Multiple layers (colon-separated)
FIM_LAYERS="./base.layer:./app.layer" ./app.flatimage

# Absolute paths work too
FIM_LAYERS="/opt/layers/base.layer:/opt/layers/firefox.layer" ./app.flatimage
```

**Layer Order**: Layers are applied left-to-right, with later layers taking precedence over earlier ones.

## Creating Launcher Scripts

Make layer combinations easy to launch:

### Firefox Launcher

Create `firefox.sh`:

```bash
#!/bin/sh
DIR_SCRIPT="$(cd "$(dirname "$0")" && pwd)"
export FIM_DIR_DATA="$DIR_SCRIPT/data/firefox"
export FIM_LAYERS="$DIR_SCRIPT/layers/base.layer:$DIR_SCRIPT/layers/firefox.layer"
"$DIR_SCRIPT/app.flatimage" fim-exec firefox "$@"
```

### GIMP Launcher

Create `gimp.sh`:

```bash
#!/bin/sh
DIR_SCRIPT="$(cd "$(dirname "$0")" && pwd)"
export FIM_DIR_DATA="$DIR_SCRIPT/data/gimp"
export FIM_LAYERS="$DIR_SCRIPT/layers/base.layer:$DIR_SCRIPT/layers/gimp.layer"
"$DIR_SCRIPT/app.flatimage" fim-exec gimp "$@"
```

### Make Executable and Run

```bash
# Create data directories
mkdir -p data/firefox data/gimp

# Make scripts executable
chmod +x firefox.sh gimp.sh

# Launch Firefox (can be run from any directory)
./firefox.sh &

# Launch GIMP (can be run from any directory)
./gimp.sh &
```

## Learn More

- [fim-layer](../../reference/cmd/layer.md) - Complete layer management documentation
- [Mount a Layer at a Path](mount-a-layer.md) - Bind a layer at a fixed container path instead of merging it
- [Commit Changes](../getting-started/commit-changes.md) - Different commit modes explained
- [Architecture: Layers](../../architecture/layers.md) - Technical details of layered filesystem
- [Architecture: Filesystem](../../architecture/filesystem.md) - Filesystem architecture overview