---
tags:
  - reference
  - overlay
  - filesystem
---

# Overlay Filesystem

The application's filesystem is a stack of compressed read-only layers, and the overlay is what makes it writable: it merges the layers into one view, and catches everything the application writes in a scratch layer of its own, leaving the layers underneath untouched.

The merging can be done by one of three backends, and `fim-overlay` chooses which.

## Backends

**`builtin`** — the sandbox merges the layers itself, inside the container's mount namespace.

**`overlayfs`** — the merge is done by `fuse-overlayfs`, a FUSE process on the host.

**`unionfs`** — the merge is done by `unionfs-fuse`, a FUSE process on the host.

## Commands

The commands govern which backend merges the layers at launch.

```txt
fim-overlay
├── set <builtin|overlayfs|unionfs>   Store the backend to merge the layers with
├── show [--format=<plain|json>]      Print the backend this launch uses
└── clear                             Return to the builtin backend
```

**Setting the Backend**

Takes one backend name and stores it, so every launch merges the layers with it.

```bash
./app.flatimage fim-overlay set unionfs
```

**Dumping the Backend**

Prints the backend this invocation resolved, in [Shout](../../architecture/cli.md) form by default and as JSON under `--format=json` — the value of `FIM_OVERLAY` when it is set, and otherwise what the image stores.

```bash
$ ./app.flatimage fim-overlay show
overlay.show=builtin
```

```bash
$ ./app.flatimage fim-overlay show --format=json
"builtin"
```

**Clearing the Backend**

Returns the image to `builtin`.

```bash
./app.flatimage fim-overlay clear
```

## Environment Override

`FIM_OVERLAY` overrides the builtin option. It names a backend or the launch fails, so a typo is reported rather than ignored:

```bash
FIM_OVERLAY=overlayfs ./app.flatimage fim-exec ls /
```