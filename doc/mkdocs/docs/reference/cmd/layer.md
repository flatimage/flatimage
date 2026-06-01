---
tags:
  - reference
  - layers
---

# Manage FlatImage Layers

## What is it?

`fim-layer` manages the filesystem layers of a FlatImage. Layers allow you to incrementally add software and configurations without rebuilding from scratch — each layer stacks on top of the previous ones, with newer layers taking precedence over older ones.

The command groups two sub-resources of different grammar types:

| Sub-resource | Grammar | Holds |
|--------------|---------|-------|
| `overlay` | Item | The live runtime state — the writable working layer that accumulates changes during a container session |
| `stack` | Collection | The committed layer stack — the ordered list of read-only layers mounted under the overlay |

## How to Use

You can use `./app.flatimage fim-help layer` to get the following usage details:

```txt
fim-layer : Manage the layer stack and save the live overlay
Usage: fim-layer overlay save [--from=<dir>] [--to=<dst>]
  <overlay> : Operates on the live runtime overlay
  <save> : Save the overlay (or any directory) to a destination
  <--from> : Source directory; defaults to the live overlay
  <--to> : Destination; defaults to the FlatImage binary. When the path is an
           existing directory, an auto-numbered layer-NNN.layer is written
           inside it; otherwise it's used as a literal file path
Example: fim-layer overlay save
Example: fim-layer overlay save --to="$FIM_DIR_LAYERS"
Example: fim-layer overlay save --to=./out.layer
Example: fim-layer overlay save --from=./mydir --to=./out.layer
Usage: fim-layer stack <add|list>
  <stack> : Operates on the committed layer stack
  <add> : Append an existing layer file to the stack
  <list> : Print embedded and external layers (fields: index, offset, size, path)
```

### `fim-layer overlay save`

Produce a layer artifact and write it to a destination.

| Flag | Default | Forms |
|------|---------|-------|
| `--from` | live overlay state | a directory path |
| `--to` | the FlatImage binary | a literal file path; or shell-expand an env var (e.g. `--to="$FIM_DIR_LAYERS"`) to point at a managed directory |

When the resolved `--to` path is an existing directory, `save` writes a new auto-numbered file inside it (`layer-NNN.layer`); otherwise the path is used as a literal file destination. If `--to` points at a path that already exists as a regular file, `save` rejects the operation rather than overwriting.

When `--from` is unset (the default — the live overlay), the source files referenced by the produced layer are pruned from the overlay after a successful save. When `--from` is explicit, the source directory is left untouched.

#### Append the live overlay to the binary stack (default)

```bash
# Allow network access
./app.flatimage fim-perms add network wayland xorg audio

# Initialize an Arch root with Firefox
./app.flatimage fim-root builder --from arch:rolling install firefox

# Compress and append the overlay to the binary
./app.flatimage fim-layer overlay save
```

After this, the Firefox installation is permanently embedded in the FlatImage.

**Use cases:**

- Permanent installations that should always be available
- Self-contained portable binaries
- Simple deployments where everything is in one file

#### Save to the managed layers directory

```bash
# Initialize root with development tools
./app.flatimage fim-root builder --from arch:rolling install vim git gcc

# Save to the managed layers directory (auto-numbered)
./app.flatimage fim-layer overlay save --to="$FIM_DIR_LAYERS"
```

The layer is saved as `.app.flatimage.data/layers/layer-000.layer` (and `layer-001.layer`, `layer-002.layer`, etc. on subsequent saves) and is auto-mounted at boot.

**Use cases:**

- Organizing layers in a standard location
- Building modular layer collections without manual naming
- Easy layer management

#### Save to a custom file path

```bash
# Add more packages to the existing root
./app.flatimage fim-root builder --from arch:rolling install nodejs npm

# Save to an explicit location
./app.flatimage fim-layer overlay save --to=./layers/nodejs-layer.layer
```

**Use cases:**

- Reusable layer packages for distribution
- Sharing layers between users or systems
- Version control of individual layers

#### Save from an explicit directory

When `--from` is given, the source is the directory you provide rather than the live overlay. The overlay is left untouched.

```bash
# Create the directory structure that mirrors the FlatImage filesystem
mkdir -p ./root/usr/bin

# Create a custom script
cat > ./root/usr/bin/hello-world.sh << 'EOF'
#!/bin/bash
echo "hello world"
EOF
chmod +x ./root/usr/bin/hello-world.sh

# Compress the directory into a layer file
./app.flatimage fim-layer overlay save --from=./root --to=./hello.layer
```

This is the path for layers built outside the live overlay (custom scripts, configuration bundles, etc.).

---

### `fim-layer stack add`

Append an existing layer file to the binary's stack.

```bash
# Add a layer file to the FlatImage
./app.flatimage fim-layer stack add ./hello.layer

# Run the script from the new layer
./app.flatimage fim-exec hello-world.sh
hello world
```

---

### `fim-layer stack list`

Print all active layers in the FlatImage, including both embedded layers (stored in the binary) and external layers (loaded from files).

```bash
./app.flatimage fim-layer stack list
```

**Output format:** default `plain` — dotted `KEY=VALUE` under the `layer.stack` namespace, one record per layer with fields `index`, `offset`, `size`, `path`:

- **index** — Sequential layer number (0-based), indicating stacking order
- **offset** — Byte offset within the file (0 for standalone files; non-zero for embedded layers)
- **size** — Size of the layer in bytes
- **path** — Filesystem path to the layer file

**Example output:**

```txt
layer.stack.0.index=0
layer.stack.0.offset=4194304
layer.stack.0.size=62914560
layer.stack.0.path=/path/to/app.flatimage
layer.stack.1.index=1
layer.stack.1.offset=67108864
layer.stack.1.size=31457280
layer.stack.1.path=/path/to/app.flatimage
layer.stack.2.index=2
layer.stack.2.offset=0
layer.stack.2.size=10485760
layer.stack.2.path=/home/user/.app.flatimage.data/layers/layer-000.layer
layer.stack.3.index=3
layer.stack.3.offset=0
layer.stack.3.size=5242880
layer.stack.3.path=/custom/layers/dev-tools.layer
```

Pass `--format=json` for the namespaced JSON form (`{"layer":{"stack":[…]}}`).

In this example:

- Layers 0 and 1 are embedded in the binary at different offsets
- Layer 2 is a managed external layer
- Layer 3 is an external layer loaded via `FIM_LAYERS`

**Use cases:**

- Inspecting which layers are currently active
- Verifying layer loading order
- Debugging layer-related issues
- Understanding the composition of a FlatImage

## How it Works

FlatImage uses a layered filesystem architecture where each layer is a compressed filesystem that overlays the previous ones.

```mermaid
flowchart TD
    subgraph T1["Clean Image"]
        direction LR
        subgraph Binary1["app.flatimage"]
            L0_1["layer-0: base system"]
        end
        subgraph Config1[".app.flatimage.data"]
            Empty1["(empty)"]
        end
    end

    subgraph T2["After Installing Firefox"]
        direction LR
        subgraph Binary2["app.flatimage"]
            L0_2["layer-0: base system"]
        end
        subgraph Config2[".app.flatimage.data"]
            Firefox2["firefox (overlay)"]
        end
    end

    subgraph T3["overlay save - Stage 1: compress overlay"]
        direction LR
        subgraph Binary3["app.flatimage"]
            L0_3["layer-0: base system"]
        end
        subgraph Config3[".app.flatimage.data"]
            direction TB
            Layer3["layer-1: firefox (tmp)"]
            Firefox3["firefox (overlay)"]
        end
    end

    subgraph T4["overlay save - Stage 2: append + prune overlay"]
        direction LR
        subgraph Binary4["app.flatimage"]
            Layers4["layer-1: firefox<br/>────────────────<br/>layer-0: base system"]
        end
        subgraph Config4[".app.flatimage.data"]
            Empty4["(empty)"]
        end
    end

    T1 --> T2
    T2 --> T3
    T3 --> T4

    style L0_1 fill:#e1f5ff
    style L0_2 fill:#e1f5ff
    style L0_3 fill:#e1f5ff
    style Layers4 fill:#e8f7ff
    style Firefox2 fill:#ffe6e6
    style Firefox3 fill:#ffe6e6
    style Layer3 fill:#fff9e6
    style Empty1 fill:#f0f0f0,stroke-dasharray: 5 5
    style Empty4 fill:#f0f0f0,stroke-dasharray: 5 5
```

**Layer stacking:**

- Layers are stacked from bottom to top (oldest to newest)
- Files in newer layers override files in older layers
- The `.app.flatimage.data` directory holds uncommitted changes (the live overlay)
- `fim-layer overlay save` (default destination) compresses the overlay into a new layer, appends it to the binary, and prunes the overlay's source files

**Key concepts:**

1. **Initial state** — Only the base system layer exists
2. **During use** — Changes accumulate in the overlay (the live runtime state)
3. **After save** — Overlay state is compressed into a layer; appended to the binary (or written elsewhere via `--to`)
4. **Stack management** — `stack add` appends a pre-built layer file; `stack list` enumerates all active layers
