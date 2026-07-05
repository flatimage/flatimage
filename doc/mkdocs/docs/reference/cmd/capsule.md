---
tags:
  - reference
  - capsule
  - gpu
  - audio
---

# Configure Host Driver Capsules

A capsule links the host's userspace driver libraries for the rootfs (the GPU stack and/or the audio stack) into the container at launch. The capture is done by [FlatCapsule](https://github.com/flatcapsule/flatcapsule), embedded in the runtime, and it runs on every launch, against the host as it is at that moment, so upgrading a host driver takes effect the next time the application starts.

## Capsules

| Capsule | What it brings into the container |
|---|---|
| `gpu` | The host's GPU userspace: `libGL`, `libvulkan`, the vendor's driver libraries, and the Vulkan ICDs |
| `audio` | The host's audio client stack: `libpulse`, `libasound`, `libpipewire`, the SPA plugins, and the ALSA bridge plugins |
| `all` | Every capsule above. It stands alone in a command, and cannot be combined with the others |

A capsule and its matching [permission](./perms.md) are two halves of one subsystem: the permission opens the kernel-side door — `/dev/dri` and the GPU device nodes for `gpu`, the PipeWire/PulseAudio sockets and `/dev/snd` for `audio`, and the capsule brings the libraries that drive it.

```bash
./app.flatimage fim-perms add gpu audio
./app.flatimage fim-capsule add gpu audio
```

## Commands

The commands govern which capsules the container is launched with.

```txt
fim-capsule
├── add <capsules...>             Enable capsules, keeping the enabled ones
├── del <capsules...>             Disable capsules
├── set <capsules...>             Enable exactly these capsules
├── list [--format=<plain|json>]  Print the enabled capsules
└── clear                         Disable every capsule
```

**Adding Capsules**

Enables the named capsules, and leaves the ones already enabled as they are.

```bash
./app.flatimage fim-capsule add gpu
./app.flatimage fim-capsule add gpu audio
```

**Deleting Capsules**

Disables the named capsules.

```bash
./app.flatimage fim-capsule del audio
```

**Setting the Capsules**

Enables exactly the named capsules, so a capsule left out of the command ends up disabled.

```bash
./app.flatimage fim-capsule set audio gpu
```

**Listing the Capsules**

Prints the enabled capsules in [Shout](../../architecture/cli.md) form by default, and as JSON under `--format=json`. An image with no capsule enabled prints zero bytes.

```bash
$ ./app.flatimage fim-capsule list
capsule.list.0=audio
capsule.list.1=gpu
```

```bash
$ ./app.flatimage fim-capsule list --format=json
[
  "audio",
  "gpu"
]
```

**Clearing the Capsules**

Disables every capsule, so the container launches on the libraries its own root filesystem carries.

```bash
./app.flatimage fim-capsule clear
```

## Booting Process

Launching an image with at least one capsule enabled runs the embedded [FlatCapsule](https://github.com/flatcapsule/flatcapsule) against the host and the active root, works out which libraries to borrow, and links them into the container before the application starts.

## Examples

**Hardware-Accelerated Graphics**

The permission opens the device nodes, and the capsule brings the userspace that matches the driver the host is running:

```bash
./app.flatimage fim-perms add gpu
./app.flatimage fim-capsule add gpu
./app.flatimage fim-exec glxinfo -B
```

**Sound Through the Host's Server**

```bash
./app.flatimage fim-perms add audio
./app.flatimage fim-capsule add audio
./app.flatimage fim-exec speaker-test -c2 -t wav
```

**Both, in One Go**

```bash
./app.flatimage fim-perms add gpu audio
./app.flatimage fim-capsule set all
```

For a hands-on walkthrough, see [Using the Host A/V Stacks](../../tutorials/using-the-host-av-stacks.md).
