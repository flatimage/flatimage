<p align="center">
  <img src="doc/image/icon.png" width="150" height="150" alt="FlatImage logo">
</p>

<h1 align="center">FlatImage</h1>

<p align="center">
  Package an application — code, dependencies, and configuration — into a single sandboxed executable that runs on any Linux distribution.
</p>

---

[Abstract](#abstract) · [Quickstart](#quickstart) · [Introduction](#introduction) · [Related work](#related-work) · [Usage](#usage) · [How it works](#how-it-works) · [License](#license)

## Abstract

Shipping a Linux application means confronting a different library matrix on every distribution, and the existing escape hatches each give up something: single-file formats resolve against whatever libraries the host happens to carry and run unsandboxed, while sandboxing frameworks isolate well but require their own infrastructure installed on every host. FlatImage packs the application, a complete root filesystem, and the container runtime into one static ELF that runs sandboxed by default, where every host resource — network, GPU, home directory, audio — is an explicit, named permission. Configuration lives in a writable region of the binary itself, so permissions, environment variables, bind mounts, and the boot command remain editable after the image is built, without rebuilding. The root filesystem is constructed at runtime from a distribution's official packages by an embedded builder, several roots can coexist in one image, and the host's GPU and audio driver userspace can be injected at launch instead of being bundled. FlatImage is aimed at developers distributing desktop applications, games, and reproducible tool environments to arbitrary Linux hosts without asking users to install anything first.

## Quickstart

Download the core image — a single executable containing the runtime and no root filesystem yet:

```bash
wget -O app.flatimage https://github.com/flatimage/flatimage/releases/latest/download/core-x86_64.flatimage
chmod +x app.flatimage
```

Build a Debian root system inside it, then enter the container:

```bash
./app.flatimage fim-root builder --from debian:bookworm install bash
```

Expected result — an interactive shell inside the sandboxed Debian root:

```
./app.flatimage
[debian-bookworm] / > echo hello
hello
```

Press `CTRL+D` to leave the container. See the [Your First Application](https://flatimage.github.io/docs/tutorials/your-first-application/) tutorial for more details.

## Introduction

A Linux application is only as portable as the environment it was built against, and on Linux that environment — the shared-library stack, down to the C library — belongs to the host and differs on every distribution. The usual answers leave part of it outside the artifact: some borrow libraries from the host and break when they don't match, others supply them through a runtime the host must install first. FlatImage puts the whole environment in the file — a complete root filesystem and the sandbox that runs it — so a single ELF runs on any host with a Linux kernel, FUSE, and user namespaces.

This project provides:

1. **A sandboxed environment.** The application runs against its own libraries rather than the host's to maximize portability, and selective host permissions open only the resources it needs.
2. **Portable persistent configuration** A reserved region in the ELF holds the permission and option bitfields, environment variables, bind mounts, the boot command, the active root name, and the desktop entry with its icon; configuration commands rewrite that region in place, so the file is its own config and travels with it.
3. **Multiple interchangeable rootfs.** Root filesystems are assembled at runtime from a distribution's official packages by the embedded [FlatRoot](https://github.com/flatroot/flatroot), without root privileges; several coexist in one image and any of them can be made the active one.
4. **A layered filesystem stack with a writeable overlay.** Changes accumulate in a writable overlay on top of read-only compressed [DwarFS](https://github.com/mhx/dwarfs) layers and are saved as new layers — into the image itself or into standalone layer files shared across images.
5. **Host resource binding.** The embedded [FlatCapsule](https://github.com/flatcapsule/flatcapsule) captures the host's GPU and audio driver userspace on every launch and binds it into the sandbox, so driver libraries always match the running host without being bundled.
6. **A host <-> guest portal.** The portal allows commands invoked inside the container to run transparently in the host.
7. **Desktop integration that travels with the file.** Menu entries, MIME types, and icons are generated from the image's own configuration, so the integration follows the file when it moves.

## Related work

What sets FlatImage apart is the combination it carries in a single file: the application, a complete root filesystem of a distribution the user chooses, a deny-by-default permission system, and the configuration itself — all reconfigurable after the file is built, on a host that needs nothing pre-installed. Each family below covers part of that ground, and within its own niche several remain the better choice for their use cases.

**Single-file container executables.** These are the closest relatives. [Conty](https://github.com/Kron4ek/Conty) is "an easy to use compressed unprivileged Linux container packed into a single executable" carrying an Arch Linux userland with SquashFS or DwarFS compression and a rich preinstalled gaming stack (Wine-Proton-GE, Steam, Lutris); its default is a seamless experience where applications read and write the real `$HOME`, with sandboxing opt-in through the `SANDBOX` environment variable. [RunImage](https://github.com/VHSgunzo/runimage) is likewise a "portable single-file Linux container in unprivileged user namespaces", Arch-based, not sandboxed by default, configured per run through `RIM_*` environment variables. [binctr](https://github.com/genuinetools/binctr) demonstrated fully static binaries with an embedded rootfs over upstream libcontainer, runnable by an unprivileged user, it was one of the pioneers on its concept. In FlatImage, the rootfs is built at runtime from a distribution the user names, isolation is the starting point, and the granted permissions persist inside the binary rather than living in per-invocation variables.

**Single-file application formats.** [AppImage](https://appimage.org/) established "one app = one file" — download from the original author and run, no installation, no root. By design an AppImage has "no dependencies other than what is included in the targeted base operating system(s)", so it resolves against the host's base libraries, and it does not sandbox by default. [AppBundle](https://github.com/xplshn/pelf) (PELF) is a newer alternative in the same spirit, packing applications into a single file over SquashFS or DwarFS for Linux and the BSDs, with bundling rather than containment as its focus. FlatImage differs on both axes: it carries a the rootfs to support the application and the sandbox with its permission systems.

**Sandboxed application frameworks.** [Flatpak](https://flatpak.org/) lets developers "create one app and distribute it to the entire Linux desktop market", with shared runtimes providing "platforms of common libraries that you can depend on", a mature portal system, and centralized distribution and updates through Flathub. Its unit of deployment is not a file, though: applications install through a host-side Flatpak installation into a local repository, and the runtime infrastructure must exist on every target machine. FlatImage ships the sandbox with the application, so the artifact stays a single file and the host needs nothing pre-installed.

**Nix-based bundlers.** [nix-bundle](https://github.com/matthewbauer/nix-bundle) packages "Nix attributes into single-file executables" via nix-user-chroot — distro-agnostic, no root, no runtime; [nix-appimage](https://github.com/pkgforge/nix-appimage) converts Nix flake outputs into AppImages, using bubblewrap for isolation. Both inherit Nix's reproducibility, and if your application already lives in a Nix closure they fit that world directly, but they require the software to exist in the Nix package universe; FlatImage consumes packages from popular distributions.

**Binary relocation without containers.** [exodus](https://github.com/Intoli/exodus) handles "relocation of Linux binaries — and all of their dependencies — without containers" by bundling the dependency closure with a statically linked launcher that invokes the relocated linker directly, and [statifier](https://sourceforge.net/projects/statifier/) folds a dynamically linked executable and its libraries into one self-contained file. Both move a single program between machines with far less machinery than a rootfs; neither provides an application environment beyond the binary itself, and neither isolates it from the host.

## Usage

### Working with permissions

A fresh image is fully isolated. Each permission is granted by name and stored in the binary:

```bash
./app.flatimage fim-perms add xorg wayland network
```

`xorg` and `wayland` let applications open windows on the host display; `network` enables network access. See the [fim-perms reference](https://flatimage.github.io/docs/reference/cmd/perms/) for every permission.

### Install applications

`fim-root builder` exposes the full FlatRoot surface against the image's root systems:

```bash
./app.flatimage fim-root builder --from debian:bookworm install firefox-esr fonts-noto
```

See [Install Applications](https://flatimage.github.io/docs/howto/getting-started/install-applications/).

### Running Commands

```bash
# Run a command as a regular user inside the sandbox
./app.flatimage fim-exec firefox

# Make it the default: `./app.flatimage` now launches firefox
./app.flatimage fim-boot set firefox
```

### Running commands in a live instance

`fim-exec` starts a fresh sandbox each time. `fim-instance exec` instead runs a command inside the container that is *already running* on this data directory, reaching it across the PID-namespace boundary through the host<->guest portal.

```bash
./app.flatimage fim-root builder --from alpine:edge install bash
# Run as a background process
./app.flatimage fim-exec sleep 1000 &
# Wait for it to fully initialise
sleep 1
# Get the output, the portal forwards stdout, stderr, and the exit code
./app.flatimage fim-instance exec echo hello
# Output: hello
./app.flatimage fim-instance exec sh -c 'exit 111'
echo $?
# Output: 111
```

Expected result — the command runs in the live container and prints there; with no instance running it fails with `No instance is running`. See [Multiple Instances](https://flatimage.github.io/docs/howto/instances/multiple-instances).

### Compressing layers

Changes accumulate in a writable overlay until `fim-layer overlay save` compresses them into a DwarFS layer. The `--to` destination picks where the layer lands:

```bash
# Into the binary itself (default) — the image stays one self-contained file
./app.flatimage fim-layer overlay save

# (Alternative) Into the managed layer directory, auto-named layer-000.layer, layer-001.layer, …
./app.flatimage fim-layer overlay save --to=@layers

# (Alternative) Into a named file, shareable across images via FIM_LAYERS
./app.flatimage fim-layer overlay save --to=./firefox.layer
FIM_LAYERS=./firefox.layer ./app.flatimage
```

See [Commit Changes](https://flatimage.github.io/docs/howto/getting-started/commit-changes/) and the layer how-tos for [files](https://flatimage.github.io/docs/howto/layers/layer-files/) and [directories](https://flatimage.github.io/docs/howto/layers/layer-directories/).

### Custom mountpoints

A saved layer normally joins the container root at `/`. A **mountpoint** grafts it at an absolute path instead, so one distribution-agnostic layer file drops onto whatever root the image runs.

```bash
# Create a layer
mkdir -p ./game-assets && echo 'level 1 data' > ./game-assets/world.dat
./app.flatimage fim-layer overlay save --from=./game-assets --to=./game.layer
# Install the base system
./app.flatimage fim-root builder --from debian:bookworm install bash
# Include the layer with a custom mountpoint
./app.flatimage fim-layer stack add --mount=/opt/game ./game.layer
./app.flatimage fim-exec ls /opt/game
./app.flatimage fim-exec cat /opt/game/world.dat
```

To keep a large layer *out* of the image, register only its mountpoint and hand the file over at launch through `FIM_LAYERS`; the launch matches it by content hash, which is the plain sha256 of the `.layer` file:

```bash
SHA="$(sha256sum ./game.layer | cut -d' ' -f1)"
# XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX

./app.flatimage fim-layer mount set "$SHA" /opt/game
./app.flatimage fim-layer mount list
# layer.mount.list.0.dst=/opt/game
# layer.mount.list.0.hash=XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX

FIM_LAYERS=./game.layer ./app.flatimage fim-exec ls /opt/game
# world.dat
```

See the the [fim-layer](https://flatimage.github.io/docs/reference/cmd/layer/) command reference page.

### Linking the GPU and audio stacks

Instead of bundling driver userspace that must match the host kernel, capsules capture it from the host at every launch via the embedded FlatCapsule. A capsule layers on top of the matching permission: the permission opens the device nodes and sockets, the capsule brings the userspace libraries.

```bash
./app.flatimage fim-perms add gpu audio
./app.flatimage fim-capsule add gpu audio
```

See [Using the Host A/V Stacks](https://flatimage.github.io/docs/tutorials/using-the-host-av-stacks/).

### Path binding

```bash
./app.flatimage fim-bind add '$HOME/Documents:/Documents:rw'
```

Bindings use `src:dst:mode` tokens (`ro`, `rw`, or `dev`) and are stored in the binary like every other setting. See [Bindings](https://flatimage.github.io/docs/howto/configuration/bindings/) and the [fim-bind](https://flatimage.github.io/docs/reference/cmd/bind) command reference page.

### Environment variables

Custom environment variables can be stored in the binary, they are exported inside the sandbox on every launch:

```bash
./app.flatimage fim-env add 'APP_NAME=hello-world' 'HOME=/home/my-app'
./app.flatimage fim-env list
```

Expected output — `list` prints one dotted record per variable, sorted by name:

```
env.list.0.name=APP_NAME
env.list.0.value=hello-world
env.list.1.name=HOME
env.list.1.value=/home/my-app
```

See the [fim-env reference](https://flatimage.github.io/docs/reference/cmd/env/).

### Multiple root filesystems

Each `fim-root builder --from` source creates its own named root; the active one is a persistent setting:

```bash
./app.flatimage fim-root builder --from arch:rolling install bash
./app.flatimage fim-root builder --from alpine:edge install bash
./app.flatimage fim-root system list
./app.flatimage fim-root system use arch-rolling
./app.flatimage fim-exec /lib64/ld-linux-x86-64.so.2 --version
./app.flatimage fim-root system use alpine-edge
./app.flatimage fim-exec /lib/ld-musl-x86_64.so.1
```

For more in-depth usage details, check the [fim-root](https://flatimage.github.io/docs/reference/cmd/root/) reference and the [Multiple Instances](https://flatimage.github.io/docs/howto/instances/multiple-instances) howto page.

### Case-insensitive filesystem

The `casefold` option mounts a case-folding layer on top of the container root, giving Windows-style case-insensitive path lookup:

```bash
./app.flatimage fim-options add casefold
./app.flatimage fim-exec touch /READme.md
./app.flatimage fim-exec stat /readME.md   # resolves to the same file
```

The implementation is not case-preserving: names are created lower-case, so after `fim-options del casefold` the file above is reachable only as `readme.md`. For more information, see the [fim-options](https://flatimage.github.io/docs/reference/cmd/options/) reference.

## How it works

A FlatImage is a single ELF file with everything appended behind it: the boot binary, the tools it drives, a reserved region holding the image's configuration, and the saved filesystem layers. The reserved region is the only part of the file that is ever rewritten — every `fim-*` configuration command edits it in place, which is how a finished image stays reconfigurable without being rebuilt.

A launch proceeds in stages:

1. **Relocate** — the image extracts its embedded tools to a per-run directory under `/tmp` and re-executes the extracted boot binary.
2. **Configure** — the reserved region is read into a single runtime configuration: permissions, options, overlay backend, active root, environment, bindings, and the boot command.
3. **Dispatch** — configuration commands rewrite the reserved region and exit; execution commands continue to the sandbox.
4. **Mount** — the compressed layers are mounted and merged with the writable upper directory through the selected overlay backend, with the optional case-folding layer on top; a janitor watchdog tears the mounts down even if the runtime crashes.
5. **Launch** — permissions, capsules, bindings, and namespace settings become bubblewrap arguments, the portal daemon starts for host↔guest command execution, and bwrap runs the configured command inside the merged root.

FlatRoot and FlatCapsule are sibling projects embedded as tools. [FlatRoot](https://github.com/flatroot/flatroot) is the builder behind `fim-root builder`: it constructs root filesystems from a distribution's official packages, without root privileges. [FlatCapsule](https://github.com/flatcapsule/flatcapsule) is the capture tool behind `fim-capsule`: it reads the host's GPU and audio driver userspace and emits the manifest of binds the sandbox applies. [FlatCompose](https://github.com/flatcompose/flatcompose) is the sibling that is not embedded — it sits in front of the runtime, driving the `fim-*` commands from a declarative `flatcompose.yml` so a whole application image is built from one reviewable file.

The Docker-driven pipeline in `deploy/flatimage.py` compiles the workspace, fetches the remaining embedded tools from the [flatimage/tools](https://github.com/flatimage/tools) releases, and assembles the final ELF. The [architecture documentation](https://flatimage.github.io/docs/architecture/overview/) covers each module in depth.

## License

Apache License 2.0 — see [LICENSE](LICENSE).
