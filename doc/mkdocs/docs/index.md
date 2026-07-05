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
- [Packaging a Custom Root System](tutorials/packaging-a-root-system.md) — assemble, sandbox, and ship a self-contained application bundle from scratch.
- [Using the Host A/V Stacks](tutorials/using-the-host-av-stacks.md) — borrow the host's GPU and audio userspace drivers at launch with capsules instead of bundling them.

## How-tos

Task-oriented recipes for practitioners.

- [Download and Run](howto/getting-started/download-and-run.md) — fetch the core binary and enter your first container.
- [Install Applications](howto/getting-started/install-applications.md) — install packages into a root system with `fim-root builder install`.
- [Run Applications](howto/getting-started/run-application.md) — execute commands as a regular user and set the default boot command.
- [Commit Changes](howto/getting-started/commit-changes.md) — save installed software with `fim-layer overlay save` in binary, layer, or file mode.
- [Desktop Integration](howto/getting-started/desktop-integration.md) — generate menu entries, MIME types, and icons that auto-update on file moves.
- [Environment Variables](howto/configuration/environment.md) — set, list, and clear environment variables baked into the image.
- [Bind Directories](howto/configuration/bindings.md) — map host paths into the sandbox at runtime without rebuilding.
- [Multiple Instances](howto/instances/multiple-instances.md) — run isolated instances with separate data directories side by side.
- [External Layer Files](howto/layers/layer-files.md) and [Directories](howto/layers/layer-directories.md) — share and stack compressed layers across images.
- [Portal Commands](howto/portal/commands.md) — execute host commands transparently from inside the container.

## Reference

Tables, flags, and other reference material.

- [CLI](reference/cli.md) — every `fim-*` command, verb, and flag, plus the per-command pages for [fim-perms](reference/cmd/perms.md), [fim-root](reference/cmd/root.md), [fim-layer](reference/cmd/layer.md), [fim-boot](reference/cmd/boot.md), and the rest.
- [Environment Variables](reference/environment.md) — every `FIM_*` variable that influences boot, layers, overlays, and data paths.
- [Configuration](reference/configuration/user-identity.md) — user identity, prompt, compression, and overlay-backend settings.

## Concepts

Explanations of how and why FlatImage works the way it does.

- [Architecture Overview](architecture/overview.md) — the single-ELF layout, embedded tools, and reserved-space store that make one file portable.
- [Boot Sequence](architecture/boot-sequence.md) — how the binary relocates its tools, mounts layers, and launches the sandbox.
- [Filesystem Layers](architecture/layers.md) and [Filesystem Lifecycle](architecture/filesystem.md) — how DwarFS layers stack into a copy-on-write root and where the writable upper lives.
- [Overlays](architecture/overlays.md) — the three overlay backends and how each maps the layer stack onto the container root.
- [Multi-Root Architecture](architecture/multiroot.md) — hosting several distributions in one binary and switching the active root.
- [Portal](architecture/portal.md) — the host↔guest IPC that survives PID-namespace boundaries.
- [Reserved Space](architecture/reserved-space.md) — the 4 MiB writable region that holds permissions, environment, bindings, and desktop metadata.
- [Process Management](architecture/process.md), [Directories](architecture/directories.md), and [CLI Design](architecture/cli.md) — the supporting design rationale.
