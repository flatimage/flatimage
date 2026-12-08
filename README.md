<a id="top"></a>

<p align="center">
  <img src="doc/image/icon.png" width="150" height="150" alt="FlatImage logo">
</p>

<h1 align="center">FlatImage</h1>

<p align="center">
  Portable rootless containers and applications
</p>

---

[Quickstart](#quickstart) · [Introduction](#introduction) · [Usage](#usage) · [How it works](#how-it-works) · [Related work](#related-work) · [License](#license)

---

FlatImage is a rootless container and application packaging format that delivers the infrastructure for system integration, userspace driver handling, containerization, persistent configuration, compressed layered filesystems, live-instance access, and desktop integration. It packages an application and the environment it needs into a single executable that runs on any Linux host with a kernel, FUSE, and user namespaces. The application runs against the libraries in its own root filesystem. To provide that environment, the included sibling project [FlatRoot](https://github.com/flatroot/flatroot) initializes root filesystems at runtime from a distribution's official packages, without root privileges. A single image carries more than one root filesystem, and you switch the active one at any time. Inside the sandbox, host resources have explicit permissions, each granted individually and stored in the image, including the display server, the GPU, the audio server, or a chosen host directory. For the GPU and audio userspace behind those permissions, the included sibling project [FlatCapsule](https://github.com/flatcapsule/flatcapsule) captures the host's driver libraries at launch, so drivers always match the host without bundling. Configuration lives inside the image, so every setting stays editable. FlatImage commits changes as new layers on a stack of filesystems. Those layers can live as external files or inside the runtime itself. That lets one binary run different software stacks. To describe the whole image in one file, the sibling project [FlatCompose](https://github.com/flatcompose/flatcompose) sits in front of the runtime and builds it from a declarative flatcompose.yml. FlatImage targets developers distributing desktop applications, games, or reproducible tool environments to machines they do not control.

## Quickstart

[Back to top](#top)

Download the core image, a single executable containing the runtime and no root filesystem yet:

```bash
wget -O app.flatimage https://github.com/flatimage/flatimage/releases/latest/download/core-x86_64.flatimage
chmod +x app.flatimage
```

Build a Debian root system inside it, then enter the container:

```bash
./app.flatimage fim-root builder --from debian:bookworm install bash
```

Expected result (an interactive shell inside the sandboxed Debian root):

```
./app.flatimage
[debian-bookworm] / > echo hello
hello
```

Press `CTRL+D` to leave the container. See the [Your First Application](https://flatimage.github.io/docs/tutorials/your-first-application/) tutorial for more details.

## Introduction

[Back to top](#top)

A Linux application remains only as portable as the environment that produced it, and on Linux that environment (the shared-library stack, down to the C library) belongs to the host and differs on every distribution. The usual answers leave part of it outside the artifact. Some borrow libraries from the host and break when those libraries do not match. Others supply them through a runtime the host must install first. FlatImage puts the whole environment in the file (a complete root filesystem and the sandbox that runs it), so a single ELF runs on any host that has a Linux kernel, FUSE, and user namespaces.

This project provides:

1. **A sandboxed environment.** The application runs against the libraries in its own root filesystem, so it stays portable, and selective host permissions open only the resources it needs. Isolation remains configurable: the runtime unshares namespaces one at a time and chooses the overlay backend that merges layers. An execution can also run directly on the host.
2. **Portable persistent configuration.** Permissions, environment variables, bind mounts, the boot command, the active root name, the desktop entry and its icon, and the runtime options all stay inside the file, and the configuration commands edit them in place, so the file carries its own settings when it moves. Stored environment values expand on the host at launch, the container user (UID/GID, username, home, shell, prompt) remains configurable, and the `casefold` and `notify` options add case-insensitive paths and a launch notification.
3. **Interchangeable rootfs.** The embedded [FlatRoot](https://github.com/flatroot/flatroot) assembles root filesystems at runtime from a distribution's official packages, without root privileges, and any prebuilt root filesystem can join as a root of its own. More than one can coexist in one image, and any of them can become the active one.
4. **A layered filesystem stack with a writable overlay.** Changes accumulate in a writable overlay on top of read-only compressed [DwarFS](https://github.com/mhx/dwarfs) layers. A save writes them as new layers, into the image itself or into standalone layer files shared across images. You can also graft a layer at an absolute path inside the container. A launch can also compose layers from directories through `FIM_LAYERS`, so one image runs different software stacks without a rebuild.
5. **Host resource binding.** The embedded [FlatCapsule](https://github.com/flatcapsule/flatcapsule) captures the host's GPU and audio driver userspace on every launch and binds it into the sandbox, so driver libraries always match the running host and never need bundling.
6. **A two-way host <-> guest portal.** The portal runs commands invoked inside the container on the host, and `fim-instance exec` runs commands inside an already-running container from the host, with streams and exit codes preserved.
7. **Desktop integration that travels with the file.** The image generates menu entries, MIME types, and icons from its own configuration, so the integration follows the file when it moves.
8. **Profiles and instances.** A FlatImage runs one instance per data directory, so the same binary can run isolated profiles side by side, and the data directory can live next to the binary so state travels with it.


## Usage

[Back to top](#top)

A typical build starts with one application and grows from there.

**Installing an application.** To create a working container, start with the builder command, which installs the packages and dependencies of a selected distribution into the image. [Install Applications](https://flatimage.github.io/docs/howto/getting-started/install-applications/)

**Running it.** With the packages in place, run the application inside the container, or store it as the default program so the file behaves like the application itself. [Run Applications](https://flatimage.github.io/docs/howto/getting-started/run-application/)

**Granting host access.** The container starts with no access to the host, so grant the resources the application needs, one permission at a time. [Permissions](https://flatimage.github.io/docs/reference/cmd/perms/)

**Borrowing the host's drivers.** For graphics and sound, pair those permissions with capsules, which bring the host's driver libraries into the container at launch. [Using the Host A/V Stacks](https://flatimage.github.io/docs/tutorials/using-the-host-av-stacks/)

**Binding host paths.** When the application needs a directory or device from the host, bind it into the container with the access mode the application needs. [Bindings](https://flatimage.github.io/docs/howto/configuration/bindings/)

**Setting the environment.** Store the variables the application expects, and every launch exports them inside the sandbox. [Environment Variables](https://flatimage.github.io/docs/howto/configuration/environment/)

**Choosing the user identity.** Set the user the application runs as inside the container, with the home directory and shell it needs. [User Identity](https://flatimage.github.io/docs/reference/configuration/user-identity/)

**Adding a desktop entry.** Give the application a menu entry, MIME type, and icon that follow the file to another machine. [Desktop Integration](https://flatimage.github.io/docs/howto/getting-started/desktop-integration/)

**Saving the result.** Save the changes the application made into a compressed layer, so the image keeps them and stays one file. [Commit Changes](https://flatimage.github.io/docs/howto/getting-started/commit-changes/)

**Adding more software.** Load extra layers from files or directories at launch to extend the image without rebuilding it. [Layer Files](https://flatimage.github.io/docs/howto/layers/layer-files/) · [Layer Directories](https://flatimage.github.io/docs/howto/layers/layer-directories/)

**Grafting content at a path.** Graft a layer at a fixed path, so content such as game assets appears where the application expects it, on whatever distribution runs underneath. [Mount a Layer at a Path](https://flatimage.github.io/docs/howto/layers/mount-a-layer/)

**Holding more than one distribution.** Keep more than one distribution in one image, and choose which one the container runs on. [Root Systems](https://flatimage.github.io/docs/reference/cmd/root/)

**Running more than one copy.** Point launches at different data directories to run isolated profiles of the same binary. [Profiles](https://flatimage.github.io/docs/howto/instances/multiple-instances/)

**Running a command in a live instance.** Reach into a container that already runs to inspect or drive it from the host. [Instances](https://flatimage.github.io/docs/reference/cmd/instance/)

**Tuning isolation.** Cut the container off from host namespaces, change how the runtime merges the layers, or run an execution directly on the host. [Namespaces](https://flatimage.github.io/docs/reference/cmd/unshare/) · [Overlay backend](https://flatimage.github.io/docs/reference/cmd/overlay/) · [Host execution](https://flatimage.github.io/docs/reference/cmd/sandbox/)

**Toggling options.** Turn on case-insensitive paths or a launch notification. [Options](https://flatimage.github.io/docs/reference/cmd/options/)

**Reading machine output.** Read the same output as dotted records or JSON for scripts. [CLI Architecture](https://flatimage.github.io/docs/architecture/cli/)

**Checking the version.** Print the runtime version and the versions of the tools it embeds. [Version](https://flatimage.github.io/docs/reference/cmd/version/)

## How it works

[Back to top](#top)

A FlatImage consists of a single ELF file with everything appended behind it. The file holds the boot binary, the tools it drives, a reserved region holding the image's configuration, and the saved filesystem layers. Every rewrite touches only the reserved region. A `fim-*` configuration command edits it in place, which keeps a finished image reconfigurable without a rebuild.

A launch proceeds in stages:

1. **Unpack**: the image extracts its embedded tools to a per-run directory under `/tmp` and re-executes the extracted boot binary.
2. **Configure**: the runtime reads the reserved region into a single configuration covering permissions, options, overlay backend, active root, environment, bindings, and the boot command.
3. **Dispatch**: configuration commands rewrite the reserved region and exit. Execution commands continue to the sandbox.
4. **Mount**: the selected overlay backend mounts the compressed layers and merges them with the writable upper directory, with the optional case-folding layer on top. A janitor watchdog tears the mounts down even if the runtime crashes.
5. **Launch**: permissions, capsules, bindings, and namespace settings become bubblewrap arguments. The portal daemon starts for host-to-guest command execution, and bwrap runs the configured command inside the merged root.

The image embeds two sibling projects, FlatRoot and FlatCapsule. The [FlatRoot](https://github.com/flatroot/flatroot) builder drives `fim-root builder`. It constructs root filesystems from a distribution's official packages, without root privileges. The [FlatCapsule](https://github.com/flatcapsule/flatcapsule) capture tool drives `fim-capsule`. It reads the host's GPU and audio driver userspace and emits the manifest of binds the sandbox applies. [FlatCompose](https://github.com/flatcompose/flatcompose), the sibling outside the image, sits in front of the runtime, driving the `fim-*` commands from a declarative `flatcompose.yml`, so a whole application image builds from one reviewable file.

The Docker-driven pipeline in `deploy/flatimage.py` compiles the workspace and fetches the remaining embedded tools from the [flatimage/tools](https://github.com/flatimage/tools) releases. It then assembles the final ELF. The [architecture documentation](https://flatimage.github.io/docs/architecture/overview/) covers each module in depth.

## Related work

[Back to top](#top)

FlatImage stands apart through the combination it carries in a single file. The file holds the application, a complete root filesystem of a distribution the user chooses, a deny-by-default permission system, and the configuration itself, all reconfigurable after the build on a host that needs nothing pre-installed. Each family below covers part of that ground, and within its own niche some remain the better choice for their use cases.

**Single-file container executables.** These come closest. [Conty](https://github.com/Kron4ek/Conty) provides "an easy to use compressed unprivileged Linux container packed into a single executable", carrying an Arch Linux userland with SquashFS or DwarFS compression and a rich preinstalled gaming stack (Wine-Proton-GE, Steam, Lutris). Its default lets applications read and write the real `$HOME`, with sandboxing opt-in through the `SANDBOX` environment variable. [RunImage](https://github.com/VHSgunzo/runimage) provides a "portable single-file Linux container in unprivileged user namespaces", Arch-based, not sandboxed by default, configured per run through `RIM_*` environment variables. [binctr](https://github.com/genuinetools/binctr) demonstrated fully static binaries with an embedded rootfs over upstream libcontainer, runnable by an unprivileged user, and pioneered the concept. In FlatImage, the runtime builds the rootfs from a distribution the user names, isolation comes first, and the granted permissions persist inside the binary rather than living in per-invocation variables.

**Single-file application formats.** [AppImage](https://appimage.org/) established "one app = one file". Download from the original author and run it directly. By design an AppImage carries no dependencies beyond those of the targeted base operating system, so it resolves against the host's base libraries, and it does not sandbox by default. [AppBundle](https://github.com/xplshn/pelf) (PELF) offers a newer alternative in the same spirit, packing applications into a single file over SquashFS or DwarFS for Linux and the BSDs, and it focuses on bundling rather than containment. FlatImage differs on both axes: it carries the rootfs to support the application and the sandbox with its permission systems.

**Sandboxed application tools.** [Flatpak](https://flatpak.org/) lets developers "create one app and distribute it to the entire Linux desktop market", with shared runtimes providing common library platforms. It adds a mature portal system and centralized distribution and updates through Flathub. Its unit of deployment never becomes a file. Applications install through a host-side Flatpak installation into a local repository, so the runtime infrastructure must exist on every target machine. FlatImage bundles the sandbox with the application, so the artifact stays a single file and the host needs nothing pre-installed.

**Nix-based bundlers.** [nix-bundle](https://github.com/matthewbauer/nix-bundle) packages "Nix attributes into single-file executables" through nix-user-chroot, distro-agnostic and without root or a runtime. [nix-appimage](https://github.com/pkgforge/nix-appimage) converts Nix flake outputs into AppImages, using bubblewrap for isolation. Both inherit Nix's reproducibility, and they fit that world directly when your application already lives in a Nix closure, but they require the software to exist in the Nix package universe. FlatImage consumes packages from popular distributions.

**Binary relocation without containers.** [exodus](https://github.com/Intoli/exodus) relocates Linux binaries and all their dependencies without containers, bundling the dependency closure with a statically linked launcher that invokes the relocated linker directly, and [statifier](https://sourceforge.net/projects/statifier/) folds an executable together with its shared libraries into one self-contained file. Both move a single program between machines with far less machinery than a rootfs; neither provides an application environment beyond the binary itself, and neither isolates it from the host.

## License

[Back to top](#top)

Apache License 2.0. See [LICENSE](LICENSE).
