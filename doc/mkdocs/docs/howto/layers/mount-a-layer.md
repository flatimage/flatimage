---
tags:
  - howto
  - layers
---

# Mount a Layer at a Path

Graft a bundle of content — game assets, a data pack, a plugin tree — at a fixed path inside the container, on top of whatever distribution is active. This is a **mount layer**: a prefix-less layer grafted under the active root at a path you choose. Its files appear at that path, the path is writable through the normal root upper, and `fim-layer overlay save` commits changes there like any other.

Use this for content that belongs under one directory (say `/opt/game`) and should apply to any distribution without being rebuilt per distro.

## When to use this vs. a committed layer

| You want… | Use |
|---|---|
| Installed packages and system changes to become part of `/` | `fim-layer overlay save` — a **committed** layer (see [Commit Changes](../getting-started/commit-changes.md)) |
| A distribution-agnostic bundle grafted under one directory | `fim-layer stack add --mount` — a **mount** layer (this page) |

A committed layer carries a distribution prefix and is discoverable as a root system; a mount layer is prefix-less, grafts under the active root at its path, and is invisible to `fim-root system list`.

## Step 1: Build a prefix-less content layer

A mount layer's **top-level entries are the content itself** — no distribution prefix. Point `overlay save --from` at the directory that holds the content:

```bash
# The content you want to appear under the mountpoint
mkdir -p ./game-assets/data ./game-assets/bin
echo "level-1" > ./game-assets/data/level.txt

# Compress it into a prefix-less layer file
./app.flatimage fim-layer overlay save --from=./game-assets --to=./game.layer
```

`game.layer`'s top level is now `data/` and `bin/` — exactly what should appear under the mountpoint.

!!! note
    The default `fim-layer overlay save` (no `--from`) snapshots `roots/`, so its files sit under a `<root>/…` prefix and join the overlay at `/`. A mount layer is the prefix-less form built with `--from=<content-dir>`; the target path is supplied at launch, which is what lets one layer graft onto any distribution.

## Step 2: Add it with a mountpoint

Append the layer and graft it at an **absolute** container path:

```bash
./app.flatimage fim-layer stack add --mount=/opt/game ./game.layer
```

The layer is recorded `included` with a mountpoint. On every launch it is grafted under the active root at `/opt/game`, joining the root overlay there.

## Step 3: Verify — read and write

```bash
# The layer's files are at the mountpoint
./app.flatimage fim-exec ls /opt/game
# bin  data
./app.flatimage fim-exec cat /opt/game/data/level.txt
# level-1

# The path is writable; the write lands in the active root's upper
./app.flatimage fim-exec sh -c 'echo saved > /opt/game/save.dat'
cat .app.flatimage.data/roots/debian-bookworm/opt/game/save.dat
# saved

# Commit it like any other change
./app.flatimage fim-layer overlay save

# The stack shows the layer's kind and mountpoint
./app.flatimage fim-layer stack list
# … layer.stack.list.1.kind=included
# … layer.stack.list.1.dst=/opt/game

# It is NOT a root system
./app.flatimage fim-root system list   # game.layer's top-level dirs never appear here
```

## Step 4: View and manage mountpoints

Edit mountpoints by content **hash** (from `stack list`) without re-adding the layer:

```bash
# List the layers that carry a mountpoint
./app.flatimage fim-layer mount list
# layer.mount.list.0.dst=/opt/game
# layer.mount.list.0.hash=9f2c…

# Retarget the mountpoint
./app.flatimage fim-layer mount set 9f2c… /opt/assets

# Drop this layer's mountpoint (it joins the overlay at / again)
./app.flatimage fim-layer mount del 9f2c…

# Drop every layer mountpoint at once
./app.flatimage fim-layer mount clear
```

`fim-layer mount set` is refused on a `committed` layer — a mountpoint is only valid on an `included` layer. For an appended layer, `del` clears the mountpoint but leaves the layer in the stack, since a layer's bytes can never be removed from the append-only binary; an external `FIM_LAYERS` registration, which has no bytes in the binary, is removed outright.

## How writes and precedence behave

Because a mount layer joins the same overlay as `/`, writes to its path copy up into `roots/<active-root>/<mountpoint>/` — the same upper the rest of the system uses. A commit folds those writes into the active distribution's layer, while the mount layer file itself stays distribution-agnostic and still grafts onto other roots. If two mount layers target the same path, the later one in the stack wins.

## Learn More

- [fim-layer](../../reference/cmd/layer.md) — full command reference, including `stack add --mount` and `fim-layer mount`
- [Architecture: Layer Kinds and Mountpoints](../../architecture/layers.md#layer-kinds-and-mountpoints) — how a mount layer is grafted into the root overlay at launch
- [External Layer Files](layer-files.md) — combining layers at run time via `FIM_LAYERS`
- [Architecture: Reserved Space](../../architecture/reserved-space.md#filesystem-configuration) — where a layer's kind and mountpoint are stored
