---
tags:
  - tutorial
  - multi-root
  - layers
---

# Packaging a Custom Root System

This tutorial packages [Batocera Linux](https://batocera.org/), a retro‑gaming distribution, into a single‑file `batocera.flatimage`. Batocera is distributed as a prebuilt squashfs image — the kind you'd flash to a USB stick — rather than as a package set you bootstrap with a package manager. So unlike [Your First Application](your-first-application.md), which used `fim-root builder` to install packages from a distro repo, here you'll take an already‑built root filesystem and stack it as a layer.

---

## Step 1 — Build a portable toolbox

To unpack Batocera's squashfs you need `squashfs-tools-ng`, plus a few network and archive utilities. Rather than install those on your host, you'll bake them into a one‑off Alpine FlatImage and use it as a build environment — the same pattern as using a Docker container to compile something without polluting your laptop.

Download a fresh core image and rename it for its purpose:

```bash
wget -O toolbox.flatimage {{ FLATIMAGE_RELEASE_URL }}/core-x86_64.flatimage
chmod +x ./toolbox.flatimage
```

Initialize an Alpine root inside it with the tools you'll need:

```bash
./toolbox.flatimage fim-root builder --from alpine:v3.21 install \
  busybox wget curl xz squashfs-tools-ng util-linux coreutils findutils
```

??? info "What just happened"
    `fim-root builder` hands its arguments straight to [flatroot](https://github.com/flatimage/flatroot), a Rust tool that fetches packages from upstream Linux distributions without root privileges. The first installed root becomes the active one automatically.

    For the bigger picture, see [Multi‑Root Architecture](../architecture/multiroot.md).

The toolbox will need to read your working directory and reach the network. Wire those up:

```bash
./toolbox.flatimage fim-bind add "$PWD:$PWD:rw"
./toolbox.flatimage fim-perms set network
```

Finally, configure its boot command so you can call it like a regular CLI — `./toolbox.flatimage <cmd>` will run `<cmd>` inside it with your working directory mounted:

```bash
./toolbox.flatimage fim-boot set bash -c '"$@"' --
```

??? note "More on these commands"
    - Bind mounts: [`fim-bind`](../reference/cmd/bind.md)
    - Permissions: [`fim-perms`](../reference/cmd/perms.md)
    - Boot command shape: [`fim-boot`](../reference/cmd/boot.md)

---

## Step 2 — Prepare a fresh core for Batocera

The toolbox is for *building*. The image you ship at the end is a different file. Download a second copy of the core and earmark it for Batocera:

```bash
wget -O batocera.flatimage {{ FLATIMAGE_RELEASE_URL }}/core-x86_64.flatimage
chmod +x ./batocera.flatimage
```

EmulationStation needs access to the display, audio, GPU, controllers, and so on. A FlatImage exposes nothing from the host until you grant it explicitly, so set the permissions Batocera will need at runtime now, while you have the binary in front of you:

```bash
./batocera.flatimage fim-perms set media audio wayland xorg dev udev dbus_user usb input gpu network
```

??? info "Default-deny sandbox"
    Each value above maps to one or more [bubblewrap](https://github.com/containers/bubblewrap) bind flags applied at boot. The full list, with what each one exposes, is documented under [`fim-perms`](../reference/cmd/perms.md).

---

## Step 3 — Download the upstream Batocera image

The Batocera project distributes its system as a tarball whose payload is a single squashfs file — the same image their installer would write to a USB stick. You need that squashfs as your starting material.

Pull the tarball using the toolbox (so `wget` doesn't have to exist on your host):

```bash
./toolbox.flatimage wget -O boot.tar.xz https://mirrors.o2switch.fr/batocera/x86_64/stable/last/boot.tar.xz
```

---

## Step 4 — Extract the root filesystem

A FlatImage layer is built from a directory tree, not from a squashfs. So you'll convert formats: pull the squashfs out of the tarball, then expand it into a plain directory.

Extract just the squashfs from the tarball — the rest of the archive is bootloader bits you don't need:

```bash
tar xf boot.tar.xz boot/batocera.update
```

Expand the squashfs into a directory called `root/` using the toolbox's `rdsquashfs`:

```bash
./toolbox.flatimage rdsquashfs -C -u / -p ./root ./boot/batocera.update
```

Squashfs extraction strips the executable bit on binaries; restore it before continuing:

```bash
chmod -R 755 root/bin root/usr/bin
```

---

## Step 5 — Strip what you don't need

Batocera bundles NVIDIA proprietary drivers, kernel modules, and firmware so that a USB‑boot can run on bare metal. A FlatImage doesn't need any of that — kernel modules belong to the running host kernel (you can't load yours over theirs), and GPU drivers come from the host through the `gpu` permission. The in‑image copies are dead weight that would only conflict with the host's versions.

Delete them:

```bash
./toolbox.flatimage find root -iname "*nvidia*" -exec rm -rf "{}" \; || true
rm -rf root/lib/modules
rm -rf root/lib/firmware
```

??? info "Why the host's drivers, not Batocera's"
    The `gpu` permission symlinks the host's NVIDIA / Mesa libraries into the container at boot, matching the kernel module that's actually loaded on the host. Shipping in‑image drivers would compete with that and break GPU acceleration on most machines. See the GPU section of [`fim-perms`](../reference/cmd/perms.md).

---

## Step 6 — Create directories Batocera expects at runtime

A traditional Batocera boot mounts a few writable tmpfs paths very early — before EmulationStation starts — so its services can drop logs and PID files. Your FlatImage doesn't run that init sequence, so the directories simply don't exist. Create them yourself, in the source tree, before you compress:

```bash
mkdir -p root/userdata/system/logs
mkdir -p root/var/run
```

---

## Step 7 — Pack the root into a layer and select it

You now have a full Batocera root sitting in `./root/`, but a FlatImage doesn't mount loose directories at boot — it mounts DwarFS‑compressed layers stacked on its own tail. And a layer doesn't carry a bare filesystem at its top level: FlatImage is multi‑root, so every root system lives as a **named subdirectory** inside the layer (`<root-name>/usr/...`), and the container's `/` is the active root's subdirectory of the merged view. Stage the tree under its root name first:

```bash
mkdir -p ./staging
mv ./root ./staging/batocera-x86_64
```

Compress the staging directory into a layer file (its top level is now `batocera-x86_64/`):

```bash
./batocera.flatimage fim-layer overlay save --from=./staging --to=./root.layer
```

Append the layer:

```bash
./batocera.flatimage fim-layer stack add ./root.layer
```

Finally, select the root you just committed as the active one — root discovery lists the top‑level directories of committed layers, so the name is already known to the image:

```bash
./batocera.flatimage fim-root system list
# root.system.list.0.active=false
# root.system.list.0.name=batocera-x86_64
./batocera.flatimage fim-root system use batocera-x86_64
```

Without this step a bare launch fails with "No root system configured" — unlike `fim-root builder install`, which auto‑selects the first root it creates, a layer appended with `stack add` declares nothing about which root is active.

??? info "How layers stack at boot"
    On every launch, the FlatImage scans its own tail for `[size][DwarFS layer]` chunks and mounts each one read‑only with DwarFS. A writable overlay sits on top so changes during a session don't touch the underlying layer, and the container roots into the active root's subdirectory of that merged view. See [Filesystem Layers](../architecture/layers.md), [Multi‑Root Architecture](../architecture/multiroot.md), and the [`fim-layer`](../reference/cmd/layer.md) reference.

---

## Step 8 — Wire up the environment

Batocera reads its configuration from `$HOME=/userdata` and a handful of XDG variables — its services hardcode those paths. Bake those into the FlatImage so every boot exports them automatically:

```bash
./batocera.flatimage fim-env add \
  'HOME=/userdata' \
  'USER=batocera' \
  'XDG_CONFIG_HOME=/userdata/system/configs' \
  'XDG_CACHE_HOME=/userdata/system/cache' \
  'XDG_DATA_HOME=/userdata/system/data'
```

Now point a bare `./batocera.flatimage` invocation at EmulationStation, so users don't need to remember a command:

```bash
./batocera.flatimage fim-boot set emulationstation
```

??? note "Going deeper later"
    - Persistent env vars: [`fim-env`](../reference/cmd/env.md)
    - User identity & shell overrides: [User Identity](../reference/configuration/user-identity.md)
    - How boot args compose with the user's argv: [`fim-boot`](../reference/cmd/boot.md)

---

## Step 9 — Add a desktop entry

For Batocera to appear in the host's application menu with a proper icon, you need to give the FlatImage a *manifest* — a small JSON document describing how the host desktop should integrate it. Write one:

```bash
tee batocera.json <<-'EOF'
{
  "name": "batocera",
  "icon": "https://upload.wikimedia.org/wikipedia/commons/e/ef/Batocera-logo-art.png",
  "categories": ["Game"]
}
EOF
```

Apply it, mark all three integrations as active, and turn on the launch notification so you can see the FlatImage starting:

```bash
./batocera.flatimage fim-desktop manifest set ./batocera.json
./batocera.flatimage fim-desktop integrations set icon entry mimetype
./batocera.flatimage fim-options add notify
```

??? info "What gets created on disk and when"
    The `.desktop` file, MIME XML, and icon files are *not* written yet. They're written into `$XDG_DATA_HOME` automatically the first time you launch the FlatImage, and reconciled on every boot afterwards — so renaming the binary later updates the entry's `Exec=` path on its own. See [Desktop Integration](../howto/getting-started/desktop-integration.md) and [`fim-desktop`](../reference/cmd/desktop.md).

---

## Step 10 — Launch it

Everything is in place. Run it:

```bash
./batocera.flatimage
```

That's it — `batocera.flatimage` is a single‑file portable retro console. Persistent data (saves, configs, screenshots) lives in `.batocera.flatimage.data/` next to the binary, so moving the FlatImage to another machine moves your state with it.

To exit EmulationStation, press `F4` or shut it down from its in‑app menu.

---

## What you learned

You took a third‑party squashfs image, expanded it into a directory, and turned it into a stacked layer on top of a fresh FlatImage core. The same shape works for any prebuilt Linux root:

```
get bytes (tarball / sqfs / dir)
  → unpack to a directory
  → stage it under <staging>/<root-name>/
  → fim-layer overlay save --from=<staging> --to=<file.layer>
  → fim-layer stack add <file.layer>
  → fim-root system use <root-name>
  → fim-env add … fim-boot set … fim-desktop manifest set …
```

The toolbox pattern — building inside one FlatImage so your host stays clean — works for any build that needs tools you don't already have.
