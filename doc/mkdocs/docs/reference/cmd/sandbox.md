---
tags:
  - reference
  - sandbox
---

# Sandbox Execution Mode

The execution runs the program either inside bubblewrap or directly on the host. `fim-sandbox` chooses which, and the choice applies to the bare invocation and to [`fim-exec`](./exec.md) alike.

A tool that has to start instances itself, or read host paths, needs the host. That mode binds nothing, so permissions play no part: the program sees the host filesystem exactly as the invoking user does.

## Commands

```txt
fim-sandbox
├── set <none|bwrap>              Store the execution mode
├── show [--format=<plain|json>]  Print the stored execution mode
└── clear                         Return to bwrap
```

**Setting the Mode**

Takes one mode name and stores it, so every later execution uses it.

```bash
./app.flatimage fim-sandbox set none
./app.flatimage fim-sandbox set bwrap
```

**Dumping the Stored Mode**

Prints the value the image stores, in [Shout](../../architecture/cli.md) form by default and as JSON under `--format=json`. An image that stores nothing prints zero lines, and the JSON form answers `null`.

```bash
$ ./app.flatimage fim-sandbox show
sandbox.show=none
```

```bash
$ ./app.flatimage fim-sandbox show --format=json
"none"
```

**Clearing the Mode**

Writes the fallback, `bwrap`, so every later execution runs in the sandbox again.

```bash
./app.flatimage fim-sandbox clear
```

## Modes

**`bwrap`** runs the program in the sandbox. An execution uses it when the image stores nothing, and the boot program then runs against the container's root filesystem, with the permission and capsule binds applied.

**`none`** runs the program on the host, where it sees the host's `/` and the invoking user's own permissions. This mode applies no binds and creates no namespaces.

## Overlay Backend

The layers arrive as read-only DwarFS images, merged at run time with the image's writable upper directory to form the root. Which process performs that merge depends on the backend.

`builtin` hands the merge to bubblewrap, which assembles the overlay inside its own mount namespace.

`overlayfs` and `unionfs` run as FUSE processes on the host, and mount the merged tree for the active root at `mount/<root>` inside the instance directory.

`none` makes the execution run on the host, so `builtin` has no namespace to assemble the overlay in, and the host-run program has no merged tree to open. An execution that finds `builtin` stored switches to `unionfs` and reports it:

```txt
sandbox 'none' cannot merge inside the sandbox, falling back to unionfs
```

An image with no layers needs no merge, and the root stays the writable upper directory.

## Environment Override

`FIM_SANDBOX` overrides the stored mode for one invocation, the way `FIM_OVERLAY` overrides the overlay backend. It must name a mode, so a typo gets reported rather than ignored:

```bash
FIM_SANDBOX=none ./app.flatimage
FIM_SANDBOX=bwrap ./app.flatimage fim-exec id -u
```

## Examples

**Reading a Host File**

Under `none` the program's `/` refers to the host, so the boot command reads the host's own file:

```bash
./app.flatimage fim-boot set cat /etc/os-release
./app.flatimage fim-sandbox set none
./app.flatimage
```

**Back Inside the Sandbox**

`clear` restores `bwrap`, so the same boot command now reads the image's file at that path:

```bash
./app.flatimage fim-sandbox clear
./app.flatimage
```
