---
tags:
  - reference
  - capsule
  - gpu
  - audio
---

# Configure Host Driver Capsules

## What is it?

The `fim-capsule` command toggles which **host userspace driver stacks** are
brought into the sandbox at launch. A capsule borrows the host's libraries for a
subsystem — instead of bundling a driver stack into the root, FlatImage captures
the matching libraries from the host at boot and binds them into the container.

This is the recommended path for **NVIDIA**, whose userspace must match the
running kernel module exactly, and a convenient one for any machine where you'd
rather track the host's GPU/audio stack than freeze a copy into the image.

The active set is stored as a bitfield in the binary's reserved space and read
at boot.

## Capsules and permissions are a pair

A capsule and its matching [permission](./perms.md) cover two halves of the same
stack:

- the **permission** opens the kernel-side door (device nodes and sockets);
- the **capsule** brings the host's userspace libraries in behind it.

A permission without its capsule gives you the device but no driver to drive it;
a capsule without its permission gives you the libraries but no device or socket
to reach. Enable both:

```bash
./app.flatimage fim-perms add gpu audio
./app.flatimage fim-capsule add gpu audio
```

## Available Capsules

### gpu

Brings the host's GPU userspace closure into the sandbox: `libGL`, `libvulkan`,
the vendor driver libraries (Mesa, NVIDIA), and the Vulkan ICDs. Pair with the
`gpu` permission (which binds `/dev/dri` and the host's NVIDIA device nodes).

```bash
./app.flatimage fim-capsule add gpu
```

### audio

Brings the host's audio client closure into the sandbox: `libpulse`,
`libasound`, `libpipewire`, the SPA support plugins, and the ALSA bridge
plugins. Pair with the `audio` permission (which binds the PipeWire/PulseAudio
sockets and `/dev/snd`).

```bash
./app.flatimage fim-capsule add audio
```

### all

Special value that enables every capsule. Cannot be combined with others.

```bash
./app.flatimage fim-capsule add all
```

## How to Use

Use `./app.flatimage fim-help capsule` to print the usage:

```txt
fim-capsule : Toggle host userspace capsules brought into the sandbox
Note: Capsules: audio, gpu, all
Note: Capsules layer on top of the matching permission
Usage: fim-capsule <add|del|set> <capsules...>
  <add> : Enable one or more capsules
  <del> : Disable one or more capsules
  <set> : Replace all enabled capsules with the specified set
  <capsules...> : One or more capsules
Example: fim-capsule add gpu
Example: fim-capsule add audio
Example: fim-capsule set audio gpu
Note: The 'all' capsule enables every capsule and cannot be combined with others
Usage: fim-capsule <list|clear>
  <list> : Lists the currently enabled capsules
  <clear> : Disable all capsules
```

### Add

```bash
./app.flatimage fim-capsule add gpu
./app.flatimage fim-capsule add gpu audio
```

Existing capsules are preserved.

### Set (replace)

```bash
./app.flatimage fim-capsule set audio gpu
```

All previous capsules are removed; only the specified ones remain.

### Delete

```bash
./app.flatimage fim-capsule del audio
```

### List

```bash
./app.flatimage fim-capsule list
```

Reading verbs emit dotted `KEY=VALUE` on stdout by default:

```
capsule.0=audio
capsule.1=gpu
```

Pass `--format=json` for the namespaced JSON form (`{"capsule":[…]}`). An empty
set prints zero bytes.

### Clear

```bash
./app.flatimage fim-capsule clear
```

## How it Works

The active set is stored as a `uint64_t` bitfield in reserved space (`gpu` =
bit 0, `audio` = bit 1). On every launch a capsule-enabled FlatImage runs its
embedded `flatcapsule` tool against the host and the active root, works out which
GPU and audio libraries to borrow, and binds them into the sandbox before your
program starts.

Capture happens on **every** launch rather than caching a copy, so the moment
you upgrade a host driver the sandbox follows — there is no stale stack to clear.
The captured tree is written under `{FIM_DIR_DATA}/flatcapsule/<active-root>/`.

For a hands-on walkthrough, see
[Using the Host A/V Stacks](../../tutorials/using-the-host-av-stacks.md).
