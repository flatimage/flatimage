<p align="center">
  <img src="image/icon.png" width="150" height="150" alt="FlatImage logo">
</p>

<h1 align="center">FlatImage</h1>

<p align="center">
  Package an application — code, dependencies, and configuration — into a single sandboxed executable that runs on any Linux distribution.
</p>

---

FlatImage packages your entire application into one portable ELF binary that runs sandboxed on any Linux distribution — no installation, no external files, no compatibility issues. It bundles a writable root filesystem, a stack of compressed DwarFS layers, and a granular permission system into a self-contained file that stays reconfigurable after build.

The documentation is organised into four sections following the [Diátaxis framework](https://diataxis.fr/). Each section has a different purpose — pick the one that matches what you need right now.

## Tutorials

Hands-on lessons for newcomers.

- [Your First Application](tutorials/your-first-application.md) — download the core image, build a root system, set permissions, and run a real application end to end.
- [Packaging a Root System](tutorials/packaging-a-root-system.md) — assemble, sandbox, and ship a self-contained application bundle from scratch.
- [Using the Host A/V Stacks](tutorials/using-the-host-av-stacks.md) — borrow the host's GPU and audio userspace drivers at launch with capsules instead of bundling them.

## How To

Task-oriented recipes for practitioners.

- Getting Started
    - [Download and Run](howto/getting-started/download-and-run.md) — fetch the core binary and enter your first container.
    - [Install Applications](howto/getting-started/install-applications.md) — install packages into a root system from its native package manager.
    - [Commit Changes](howto/getting-started/commit-changes.md) — save installed software into the image as a compressed layer.
    - [Run Applications](howto/getting-started/run-application.md) — execute commands as a regular user and set the default boot command.
    - [Desktop Integration](howto/getting-started/desktop-integration.md) — give the packaged application a start-menu entry, an icon, and file-type associations.
- Configuration
    - [Environment](howto/configuration/environment.md) — set, list, and clear environment variables baked into the image.
    - [Bindings](howto/configuration/bindings.md) — map host paths into the sandbox at runtime without rebuilding.
- Instances
    - [Multiple Instances](howto/instances/multiple-instances.md) — run isolated instances with separate data directories side by side.
- Layers
    - [External Layer Files](howto/layers/layer-files.md) — share reusable layer files across images without embedding them in the binary.
    - [External Layer Directories](howto/layers/layer-directories.md) — load whole directories of layer files automatically at launch.
    - [Mount a Layer at a Path](howto/layers/mount-a-layer.md) — graft a distribution-agnostic content bundle at a fixed path inside the container.
- Portal
    - [Commands](howto/portal/commands.md) — execute host commands transparently from inside the container.

## Reference

Tables, flags, and other reference material.

- [Environment](reference/environment.md) — every `FIM_*` variable that influences boot, layers, overlays, and data paths.
- Commands
    - [fim-bind](reference/cmd/bind.md) — make host paths visible inside the container.
    - [fim-boot](reference/cmd/boot.md) — the command the image runs when executed directly.
    - [fim-capsule](reference/cmd/capsule.md) — link the host's GPU and audio drivers into the container at launch.
    - [fim-desktop](reference/cmd/desktop.md) — the start-menu entry, icon, and MIME types of the packaged application.
    - [fim-env](reference/cmd/env.md) — variables set inside the container on every launch.
    - [fim-exec](reference/cmd/exec.md) — run a program inside the container.
    - [fim-instance](reference/cmd/instance.md) — run a command inside an already-running container.
    - [fim-layer](reference/cmd/layer.md) — the read-only layer stack and the writable overlay on top of it.
    - [fim-options](reference/cmd/options.md) — switch optional runtime features on and off.
    - [fim-overlay](reference/cmd/overlay.md) — choose the backend that merges the layers into a writable view.
    - [fim-perms](reference/cmd/perms.md) — grant the application access to host resources, one permission at a time.
    - [fim-root](reference/cmd/root.md) — install, list, and switch the distributions the container runs on.
    - [fim-unshare](reference/cmd/unshare.md) — cut the container off from the host's kernel namespaces.
    - [fim-version](reference/cmd/version.md) — the runtime's version and the versions of its embedded tools.
- Configuration
    - [User Identity](reference/configuration/user-identity.md) — the UID/GID, username, home directory, and shell inside the container.
    - [Prompt](reference/configuration/prompt.md) — customize the shell prompt inside the container.
    - [Compression](reference/configuration/compression.md) — the compression level used when saving layers.

## Architecture

Explanations of how and why FlatImage works the way it does.

- [Overview](architecture/overview.md) — the single-file container system: what the executable carries and how the pieces fit together.
- [CLI](architecture/cli.md) — the operation vocabulary and design principles behind the `fim-*` commands.
- [Directories](architecture/directories.md) — the directory hierarchy FlatImage keeps on the host at runtime.
