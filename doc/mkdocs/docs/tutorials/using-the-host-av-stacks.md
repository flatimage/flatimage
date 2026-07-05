---
tags:
  - tutorial
  - capsules
  - gpu
  - audio
---

# Using the Host A/V Stacks

A FlatImage is sandboxed off from the host by default, and the root you bootstrap into it ships its own userspace libraries. For graphics and sound that leaves a choice: bake a driver stack into the root, or borrow the host's at launch. This tutorial takes the second path. You'll build a small `av.flatimage`, bring your machine's own GPU and audio userspace stacks into the sandbox with nothing hardware-specific installed in the image, and watch a bare container go from seeing no GPU at all to reporting your real graphics card and your real sound server.

"A/V" here is the two userspace stacks a desktop app reaches for: the **video** stack (OpenGL/Vulkan — FlatImage's `gpu` capsule) and the **audio** stack (PulseAudio/PipeWire/ALSA clients — the `audio` capsule).

??? note "Before you start"
    You need a working `wget`, a desktop session with a GPU and a running sound server (PipeWire or PulseAudio), and a few hundred megabytes of free disk. If you've worked through [Your First Application](your-first-application.md) the first two steps will feel familiar; this tutorial is otherwise self-contained.

## Step 1 — Get the FlatImage core binary

The "core" binary is FlatImage with no root system yet. Download it, name it for what we're building, and make it executable:

```bash
wget -O av.flatimage {{ FLATIMAGE_RELEASE_URL }}/core-x86_64.flatimage
chmod +x ./av.flatimage
```

Confirm it runs:

```bash
./av.flatimage fim-version
```

You should see a single line like `version.tag=v2.0.1`.

## Step 2 — Bootstrap a minimal root with two diagnostic tools

We need just enough of a root to run two reporting commands. `vulkaninfo` (from `vulkan-tools`) tells us what the Vulkan stack can see; `pactl` (from `libpulse`) tells us what the audio stack is talking to.

```bash
./av.flatimage fim-root builder --from arch:multilib install bash vulkan-tools libpulse
```

FlatRoot resolves the dependencies, fetches the packages, and lays the root out under `.av.flatimage.data/roots/arch-multilib/` next to your binary. Confirm the tool is reachable inside the container:

```bash
./av.flatimage fim-exec which vulkaninfo
```

You should see `/usr/bin/vulkaninfo`.

??? info "Why these packages — and what's deliberately missing"
    `vulkan-tools` pulls in the vendor-neutral Vulkan *loader* (`libvulkan`), and `libpulse` provides the PulseAudio client library and `pactl`. What's *absent* matters just as much: no `vulkan-radeon`, `vulkan-intel`, `nvidia-utils`, no `pipewire` or `pulseaudio` server. Those are the host-specific drivers and the sound server — exactly the pieces a capsule supplies from your machine at launch, so there's no reason to install them here.

## Step 3 — Confirm the sandbox can't see your hardware yet

Run the Vulkan report inside the fresh container:

```bash
./av.flatimage fim-exec vulkaninfo --summary
```

You should see that no usable GPU is reported — with no driver installed, there's nothing to enumerate. (Depending on the loader build you'll get either an empty device list or a short "failed to find a Vulkan driver" message; either way the conclusion is the same.) This is the gap the GPU capsule fills, and you'll run this exact command again at the end to watch it change.

## Step 4 — Open the host A/V stacks

Each stack takes two switches that work as a pair: a **permission** opens the kernel-side door (the device nodes and sockets), and a **capsule** brings the host's userspace libraries in behind it. Grant both permissions, then enable both capsules:

```bash
./av.flatimage fim-perms add gpu audio
./av.flatimage fim-capsule add gpu audio
```

Confirm the capsules are stored:

```bash
./av.flatimage fim-capsule list
```

You should see your two capsules listed back as `capsule.N=<name>`.

??? info "Why a permission *and* a capsule"
    They cover two halves of the same stack. `fim-perms add gpu` binds `/dev/dri` (and symlinks the host's NVIDIA device nodes); `fim-capsule add gpu` brings the host's `libGL`/`libvulkan`/driver closure. `fim-perms add audio` binds the PipeWire/PulseAudio sockets and `/dev/snd`; `fim-capsule add audio` brings the host's `libpulse`/`libasound`/`libpipewire` clients and the ALSA bridge plugins. A permission without its capsule gives you the device but no driver to drive it; a capsule without its permission gives you the libraries but no device or socket to reach. You want both. Run `./av.flatimage fim-help capsule` for the full list of capsule names.

## Step 5 — See your real GPU

Run the same report as Step 3 — nothing about the root changed, only the two switches you just flipped:

```bash
./av.flatimage fim-exec vulkaninfo --summary
```

This time you should see your actual graphics card: a `deviceName` line naming your GPU (for example `AMD Radeon Graphics` or `NVIDIA GeForce RTX 4070`). The driver came from your host at launch — nothing was installed into the image.

??? info "What happened at launch"
    The first thing a capsule-enabled FlatImage does on boot is run its embedded `flatcapsule` tool against your host and the root, work out which GPU and audio libraries to borrow, and bind them into the sandbox before your program starts. It does this on *every* launch rather than caching a copy, so the moment you upgrade a host driver the sandbox follows — there's no stale stack to clear.

## Step 6 — Reach your real sound server

Now ask the audio stack who it's talking to:

```bash
./av.flatimage fim-exec pactl info
```

You should see a block of server information; the `Server Name:` line names your host's sound server — for example `PulseAudio (on PipeWire 1.2.7)` on a PipeWire desktop, or `pulseaudio` on a PulseAudio one. The container is now speaking to the same audio daemon as the rest of your desktop.

---

## What you learned

You took a fresh FlatImage core, bootstrapped a root with nothing but two diagnostic tools — no drivers, no sound server — and brought your host's GPU and audio userspace stacks into the sandbox with two pairs of switches. A container that couldn't enumerate a single GPU ended up naming your real card and your real sound server, with nothing hardware-specific baked into the image. The shape is the same for any app that needs graphics or sound from the host:

```
install the app + its vendor-neutral client libraries
  → fim-perms add gpu audio      # open the devices and sockets
  → fim-capsule add gpu audio     # borrow the host's driver + audio stacks
  → run it
```

Bundling drivers into the root (installing Mesa, the Vulkan drivers, and their `lib32-*` counterparts from the distro's repositories instead of excluding them) still works and keeps an image fully self-contained. Capsules are the alternative when you'd rather track the host — most importantly for NVIDIA, whose userspace must match the running kernel module exactly. [Your First Application](your-first-application.md) applies the same capsule pattern to a full Steam image.
