---
tags:
  - reference
  - layers
---

# Manage FlatImage Layers

A FlatImage's filesystem is a stack of read-only layers with one writable overlay on top. Everything the application writes at runtime lands in the overlay; saving the overlay compresses it into a layer and stacks it, which is how software installed once becomes part of the image. Layers stack newest-over-oldest, so a later layer's version of a file is the one the application sees.

## Layer Kinds

Every layer the image carries is one of two kinds, and the kind decides where its files land.

**`committed`** — what `overlay save` produces. It carries the root filesystem's own tree, joins the writable overlay at `/`, and shows up as a root system in [`fim-root system list`](./root.md).

**`included`** — what `stack add` brings in from a `.layer` file. It joins the overlay at `/` like a committed layer, unless it carries a **mountpoint**, in which case the layer is grafted under the active root at that absolute path. A layer with a mountpoint distribution-agnostic.

## Commands

The commands govern the image's filesystem: what the overlay becomes, which layers the image carries, and where each one lands in the container.

### Overlay Management

```txt
fim-layer overlay
└── save [--from=<dir>] [--to=<dst>]   Compress a directory into a layer
```

**Saving the Overlay**

Compresses a source directory into a DwarFS layer and puts it where `--to` says.

| Flag | Without it | With it |
|---|---|---|
| `--from` | The live overlay — everything written since the last save | The directory you name, left on disk untouched |
| `--to` | The FlatImage itself: the layer is appended to the image and recorded `committed` | A directory, which takes an auto-numbered `layer-NNN.layer` inside it; or a file path, which is written as that file |

A save of the live overlay removes the files it compressed from the overlay afterwards, since the layer now carries them. A save from an explicit `--from` directory is a read of that directory, and leaves it as it is.

A `--to` file path that already exists is refused, rather than overwritten. A `--to` directory numbers its layers from `layer-000.layer` upward, to a limit of 999.

A `--to` value beginning with `@` names a runtime location instead of a path. The one location is `@layers`, the managed layers directory (`{FIM_DIR_DATA}/layers/`), created if it does not exist. Only a leading `@` is a directive, so a real path may carry `@` elsewhere (`./a@b.layer`).

```bash
./app.flatimage fim-layer overlay save
./app.flatimage fim-layer overlay save --to=@layers
./app.flatimage fim-layer overlay save --from=./assets --to=./game.layer
```

### Stack Management

```txt
fim-layer stack
├── add [--mount=<path>] <file.layer>   Append a layer file to the image
└── list [--format=<plain|json>]        Print the layers the image mounts
```

**Adding a Layer**

Appends a `.layer` file's bytes to the image and records it `included`. With `--mount=<path>` the layer is grafted at that path inside the container on every launch, and the path must be absolute.

```bash
./app.flatimage fim-layer stack add ./hello.layer
./app.flatimage fim-layer stack add --mount=/opt/game ./game.layer
```

**Listing the Stack**

Prints every layer the image mounts, in [Shout](../../architecture/cli.md) form by default and as JSON under `--format=json`. The order is the stacking order:

1. The layers inside the image first
2. The ones in the data directory's `layers/`
3. The ones named by `FIM_LAYERS`, which override the rest for that launch.

Each record carries:

- The layer's `index` in the stack
- The layer's content `hash`
- The `offset` and `size` of its bytes
- The `path` of the file that holds them
- Its `kind`, and its `dst` — the mountpoint, empty for a layer that joins the overlay at `/`.

```bash
$ ./app.flatimage fim-layer stack list
layer.stack.list.0.dst=
layer.stack.list.0.hash=9f2b…
layer.stack.list.0.index=0
layer.stack.list.0.kind=committed
layer.stack.list.0.offset=4194304
layer.stack.list.0.path=/path/to/app.flatimage
layer.stack.list.0.size=62914560
layer.stack.list.1.dst=/opt/game
layer.stack.list.1.hash=1c07…
layer.stack.list.1.index=1
layer.stack.list.1.kind=included
layer.stack.list.1.offset=67108864
layer.stack.list.1.path=/path/to/app.flatimage
layer.stack.list.1.size=5242880
```

```bash
$ ./app.flatimage fim-layer stack list --format=json
[
  {
    "dst": "",
    "hash": "9f2b…",
    "index": 0,
    "kind": "committed",
    "offset": 4194304,
    "path": "/path/to/app.flatimage",
    "size": 62914560
  },
  {
    "dst": "/opt/game",
    "hash": "1c07…",
    "index": 1,
    "kind": "included",
    "offset": 67108864,
    "path": "/path/to/app.flatimage",
    "size": 5242880
  }
]
```

### Mount Management

```txt
fim-layer mount
├── set <hash> <path>             Graft a layer at an absolute container path
├── del <hash>                    Remove a layer's mountpoint
├── list [--format=<plain|json>]  Print the layers that carry a mountpoint
└── clear                         Remove every mountpoint
```

**Setting a Mountpoint**

Takes a layer's content hash, as printed by `stack list`, and an absolute container path, and grafts the layer there on every launch. A hash the image already carries is re-pointed. A hash it does not carry is registered as a mountpoint for a layer supplied at launch through `FIM_LAYERS`, which the launch matches by content hash — so the same layer file grafts at the same path without being baked into the image.

A committed layer is refused, as only externally-included layers can be mounted in custom mount points.

```bash
./app.flatimage fim-layer mount set 9f2b…c41d /opt/game
```

**Deleting a Mountpoint**

Takes a hash and removes its mountpoint, so an included layer inside the image joins the overlay at `/` again. A registration for an external layer is dropped altogether, since its mountpoint was all the image held of it. A hash no layer carries is an error: `No layer entry with hash '<hash>'`.

```bash
./app.flatimage fim-layer mount del 9f2b…c41d
```

**Listing the Mountpoints**

Prints the layers that carry a mountpoint, with the hash and the path. An image with no mountpoints prints zero bytes.

```bash
$ ./app.flatimage fim-layer mount list
layer.mount.list.0.dst=/opt/game
layer.mount.list.0.hash=9f2b…c41d
```

```bash
$ ./app.flatimage fim-layer mount list --format=json
[
  {
    "dst": "/opt/game",
    "hash": "9f2b…c41d"
  }
]
```

**Clearing the Mountpoints**

Removes every mountpoint, so every layer joins the overlay at `/`.

```bash
./app.flatimage fim-layer mount clear
```

## Examples

**Committing an Installation Into the Image**

The installation lands in the overlay; the save turns it into a layer inside the FlatImage, and the file carries Firefox from then on:

```bash
./app.flatimage fim-perms add network wayland xorg audio
./app.flatimage fim-root builder --from arch:rolling install firefox
./app.flatimage fim-layer overlay save
```

**Keeping the Layer Beside the Image**

The managed layers directory takes an auto-numbered file, and the launch mounts what it finds there:

```bash
./app.flatimage fim-root builder --from arch:rolling install vim git gcc
./app.flatimage fim-layer overlay save --to=@layers
```

**Building a Layer From a Directory**

The directory mirrors the container's filesystem, so the script lands on `PATH`:

```bash
mkdir -p ./root/usr/bin
cat > ./root/usr/bin/hello-world.sh << 'EOF'
#!/bin/bash
echo "hello world"
EOF
chmod +x ./root/usr/bin/hello-world.sh

./app.flatimage fim-layer overlay save --from=./root --to=./hello.layer
./app.flatimage fim-layer stack add ./hello.layer
./app.flatimage fim-exec hello-world.sh
```

**Grafting Content at a Path**

The layer's top level is the content itself, so the graft decides where it appears — and the same layer file grafts onto whatever distribution the image runs:

```bash
./app.flatimage fim-layer overlay save --from=./game-assets --to=./game.layer
./app.flatimage fim-layer stack add --mount=/opt/game ./game.layer

./app.flatimage fim-exec ls /opt/game
./app.flatimage fim-exec touch /opt/game/save.dat
```

**Keeping a Big Layer Out of the Image**

The layer file stays on disk and travels beside the image; the image holds its mountpoint alone, and matches the file by content hash at launch:

```bash
$ ./app.flatimage fim-layer mount set 9f2b…c41d /opt/game
$ FIM_LAYERS=./game.layer ./app.flatimage fim-exec ls /opt/game
```
