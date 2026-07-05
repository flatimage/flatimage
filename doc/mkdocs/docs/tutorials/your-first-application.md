---
tags:
  - tutorial
  - getting-started
  - multi-root
  - desktop
---

# Your First Application

In this tutorial you'll turn a fresh FlatImage core binary into `steam.flatimage` — a single portable executable that launches Steam on any Linux distribution. By the end you'll have practiced several aspects of FlatImage: bootstrapping a root system, installing packages into it, pulling the host's GPU and audio drivers in through capsules, granting host-resource permissions, wiring up a writable user environment, setting a default boot command, registering Steam in your application menu, and committing your changes into the binary itself.

??? note "If you've never run a FlatImage before"
    The [Download and Run](../howto/getting-started/download-and-run.md) page covers the bare minimum in one screen. This tutorial assumes nothing more than a working `wget` and a desktop session.

## Step 1 — Get the FlatImage core binary

The "core" binary is FlatImage with no root system installed yet — an empty container that knows how to bootstrap one on demand. Download it and make it executable:

```bash
wget -O steam.flatimage {{ FLATIMAGE_RELEASE_URL }}/core-x86_64.flatimage
chmod +x ./steam.flatimage
```

Confirm it runs:

```bash
./steam.flatimage fim-version
```

You should see a single line like `version.tag=v2.0.1`.

??? info "What's in FlatImage?"
    The core binary is a normal ELF that embeds static tools and a writable configuration region — enough to bootstrap any Linux distro at runtime. The [Architecture Overview](../architecture/overview.md) explains how all of that fits in one file.

## Step 2 — Install Steam

The core binary has no root system yet. The first `install` does double duty: it bootstraps a fresh Arch root *and* installs the packages you name into it. Install Steam, plus `tar` — Steam's first-run bootstrap unpacks its own runtime with it:

```bash
./steam.flatimage fim-root builder --from arch:multilib install \
  --exclude=mesa,lib32-mesa,nvidia-utils,lib32-nvidia-utils,libglvnd,lib32-libglvnd,vulkan-icd-loader,lib32-vulkan-icd-loader,llvm-libs,lib32-llvm-libs,spirv-tools,lib32-spirv-tools,libdrm,lib32-libdrm,libva,lib32-libva,egl-gbm,egl-wayland,egl-wayland2,egl-x11,eglexternalplatform,pipewire,lib32-pipewire,libpipewire,lib32-libpipewire,alsa-lib,lib32-alsa-lib,alsa-plugins,lib32-alsa-plugins,alsa-topology-conf,alsa-ucm-conf,rtkit \
  steam tar
```

FlatRoot downloads the Arch package index, resolves Steam's dependency closure, fetches the packages from upstream mirrors, and lays them out under `.steam.flatimage.data/roots/arch-multilib/` next to your binary.

??? info "Why so few packages — and why the long `--exclude`"
    `steam` itself depends on a full desktop GPU and audio stack — Mesa, the Vulkan drivers, the NVIDIA userspace, their 32‑bit (`lib32-*`) counterparts, PipeWire/ALSA — and the resolver would normally pull all of it into the root. The `--exclude` list drops those driver packages from the dependency closure (each excluded package, and any dependency reached *only* through it, is silently skipped) because **Step 3 brings the equivalent libraries in from your host at launch** via capsules, so they never have to live inside the root. Steam's non-driver dependencies are still resolved automatically; `tar` is the one extra that Steam's bootstrap needs but doesn't declare as a dependency.

??? note "Native OpenGL on Intel/AMD hosts"
    The `gpu` capsule brings the host's Vulkan stack — what Proton and most modern games use — plus the full NVIDIA userspace, but it does **not yet** bring Mesa's hardware OpenGL driver (`/usr/lib/dri/*_dri.so`). On an NVIDIA host the exclude list above is complete. On an Intel/AMD host, native‑OpenGL titles and the Steam client's GL UI may need Mesa present: if you hit a black window or a `MESA-LOADER: failed to open` error, remove `mesa,lib32-mesa,llvm-libs,lib32-llvm-libs,spirv-tools,lib32-spirv-tools` from the `--exclude` list to keep the Mesa GL driver in the root.

??? info "Why arch-multilib"
    The `--from` value gets translated into a directory name (`arch:multilib` → `arch-multilib`) and stored as the active root in the binary's reserved space. `multilib` is the Arch repository that carries the 32‑bit `steam` package and its 32‑bit runtime, so many older games and Steam's own bootstrap can run. A single FlatImage can hold several roots side by side and switch between them at boot. [Multi-Root Architecture](../architecture/multiroot.md) explains the layered filesystem that makes this possible; [`fim-root`](../reference/cmd/root.md) lists the supported distributions and their release names.

??? tip "List the supported distributions and releases"
    To see every distro you can pass to `--from`:

    ```bash
    ./steam.flatimage fim-root builder remote list
    ```

    To see the available releases for one of those distros:

    ```bash
    ./steam.flatimage fim-root builder --from arch release list
    ```

Confirm Steam landed inside the container:

```bash
./steam.flatimage fim-exec which steam
```

You should see `/usr/bin/steam`. If you don't, the install probably hit a transient mirror error; re-run the install command and watch stderr for clues.

??? info "Execution Methods"
    `fim-exec <prog>` runs a one-off command inside the container as your current user, instead of launching the configured boot command (which is still bash at this point). The [Run Applications](../howto/getting-started/run-application.md) page covers when you'd reach for one or the other.

## Step 3 — Enable the host-driver capsules

Instead of baking a full GPU and audio userspace into the root, FlatImage can inject your *host's* driver libraries into the sandbox at launch. That mechanism is a **capsule**. Two are available:

- `gpu` — the host's OpenGL / Vulkan / VA-API userspace, including the NVIDIA stack, which *must* match the running kernel module and so can't be bundled ahead of time.
- `audio` — the host's PulseAudio / PipeWire / ALSA client libraries.

Enable both:

```bash
./steam.flatimage fim-capsule set gpu audio
```

`set` (rather than `add`) replaces the enabled set, so you end up with exactly `gpu` + `audio` regardless of what was there before. Confirm:

```bash
./steam.flatimage fim-capsule list
```

You should see `capsule.list.0=audio` and `capsule.list.1=gpu` back (alphabetical).

??? info "Capsules vs permissions"
    A capsule and its matching permission work as a pair. The `gpu`/`audio` **permissions** (Step 4) open the kernel-side resources — the `/dev/dri` device nodes, the PulseAudio/PipeWire sockets. The `gpu`/`audio` **capsules** supply the matching *userspace* libraries that talk to those resources, captured from the host at launch so they stay in lockstep with your host kernel and drivers. Enable a capsule without its permission and the libraries have nothing to talk to; grant the permission without the capsule and you're back to needing the full driver stack installed inside the root.

??? tip "List every available capsule"
    To print the full set of capsule names you can pass to `set` / `add` / `del`:

    ```bash
    ./steam.flatimage fim-help capsule
    ```

## Step 4 — Grant the permissions Steam needs

A FlatImage container is sandboxed by default — no display server, no audio, no GPU, no network. Steam needs all four. Replace any existing permissions with exactly the set Steam uses:

```bash
./steam.flatimage fim-perms set wayland xorg audio gpu network dbus_user
```

`set` (instead of `add`) wipes the previous list, so you don't have to reason about what was there before. Inspect the result:

```bash
./steam.flatimage fim-perms list
```

You should see those six names back as `perms.N=<name>` in alphabetical order.

??? tip "List every available permission"
    To print the full set of permission names you can pass to `set` / `add` / `del`:

    ```bash
    ./steam.flatimage fim-help perms
    ```

## Step 5 — Configure the user environment

Steam keeps its configuration, runtime, and game data under `$HOME` and the XDG base directories. Inside a fresh FlatImage those resolve to paths the active user can't write to, and Steam refuses to launch when its first-run setup fails. Create a writable home and point the relevant variables at it:

```bash
./steam.flatimage fim-exec mkdir -p /home/steam
./steam.flatimage fim-env add \
  USER=steam \
  HOME=/home/steam \
  XDG_CONFIG_HOME=/home/steam/.config \
  XDG_DATA_HOME=/home/steam/.local/share
```

Confirm the four values are stored:

```bash
./steam.flatimage fim-env list
```

You should see four `env.*` records back (a `name` and a `value` line each). These are read by the boot logic before launching the configured program, so the next time Steam runs it sees a clean, writable home.

??? info "Why these four"
    `USER` and `HOME` drive the Steam launcher's decision about where to write `Steam/`, `.steampath`, `.steampid`, and the runtime sandbox. `XDG_CONFIG_HOME` and `XDG_DATA_HOME` cover everything else — Vulkan ICDs, dbus session data, freedesktop caches. Inside the sandbox these variables are inherited from the host shell, so by default `HOME` points at a host path (e.g. `/home/<you>`) that the container doesn't expose unless you grant the `home` permission — Steam then tries to write to a directory that doesn't exist inside the FlatImage and bails out. Pinning everything under `/home/steam/` gives Steam a real, writable destination that lives inside the FlatImage's own data directory.

## Step 6 — Set the default boot command

When you run `./steam.flatimage` with no arguments it currently drops you into bash. You want it to launch Steam instead:

```bash
./steam.flatimage fim-boot set steam
```

Confirm:

```bash
./steam.flatimage fim-boot show
```

You should see `boot.show.program=steam`. Steam will now start the moment you double-click the binary or run it from a shell — no `fim-exec` needed.

??? tip "Baking arguments in the boot command"
    `fim-boot set` accepts trailing arguments that get baked in (`fim-boot set steam --silent` would run `steam --silent` on every launch); arguments you pass on the command line at runtime are appended after them. See [`fim-boot`](../reference/cmd/boot.md) for the full grammar.

## Step 7 — Add desktop integration

Right now the binary only launches when you double-click it from the file manager. Desktop integration registers a `.desktop` entry, a MIME association, and a high-resolution icon with the host so Steam shows up in your application menu like any other installed program.

Write a manifest describing the integration:

```bash
tee steam.json <<-'EOF'
{
  "name": "steam",
  "icon": "https://upload.wikimedia.org/wikipedia/commons/8/83/Steam_icon_logo.svg",
  "categories": ["Game"],
  "integrations": ["ENTRY", "MIMETYPE", "ICON"]
}
EOF
```

Apply the manifest, mark all three integration items active, and turn on the launch notification:

```bash
./steam.flatimage fim-desktop manifest set ./steam.json
./steam.flatimage fim-desktop integrations set entry mimetype icon
./steam.flatimage fim-options add notify
```

The first time you run the binary after this, FlatImage writes the `.desktop` file under `~/.local/share/applications/` and the icon under `~/.local/share/icons/hicolor/`. From then on Steam appears in the host menu, and clicking it pops a notification while the container boots.

??? tip "Inspect or clear the active integration set"
    To see which items are currently active:

    ```bash
    ./steam.flatimage fim-desktop integrations show
    ```

    To wipe them and stop integrating with the host menu:

    ```bash
    ./steam.flatimage fim-desktop integrations clear
    ```

??? info "Icon URL vs local path"
    The `icon` field accepts an HTTPS URL (downloaded once at manifest-set time) or a path (e.g. `./my-steam-icon.png`). PNG and SVG are both supported.

## Step 8 — Commit your work to a portable binary

Right now Steam and its libraries live in `.steam.flatimage.data/roots/arch-multilib/` — a directory next to your binary. If you copy `steam.flatimage` to another machine without that directory, the next boot will fail with "no root system configured". The fix is to fold the directory's contents into the binary itself:

```bash
./steam.flatimage fim-layer overlay save
```

`mkdwarfs` compresses the live overlay (everything you've installed) into a DwarFS layer and appends it to the binary. Watch for the compression progress on stderr — depending on disk speed this takes a minute or two on the first run.

??? tip "Control the compression level"
    `fim-layer overlay save` compresses at mkdwarfs level **7** by default. Override it for a single invocation with the `FIM_COMPRESSION_LEVEL` environment variable — an integer from `0` to `9` (anything outside that range is a hard error):

    ```bash
    FIM_COMPRESSION_LEVEL=9 ./steam.flatimage fim-layer overlay save
    ```

    Higher levels produce a smaller binary but take longer and use more memory to compress; lower levels trade size for speed (`0` is fastest and largest — handy while iterating). The variable only affects this save; it isn't persisted into the binary.

After it finishes, look at the file:

```bash
ls -lh steam.flatimage
```

It will have grown by several hundred megabytes — that's Steam plus the Arch userspace, compressed and embedded. The `roots/` subdirectory is now empty; the next launch reads everything straight out of the layer baked into the ELF.

Verify the result:

```bash
./steam.flatimage
```

Steam should open. Move the binary anywhere — a different directory, a USB stick, another machine — and it keeps working with no external dependencies. That's the FlatImage promise: one file, one application, anywhere Linux runs.

??? info "Saving Layers"
    The default `fim-layer overlay save` (no `--to`) appends the layer to the binary. You can also save layers to standalone files (good for sharing a "GPU support" layer across many FlatImages) or to a managed directory (good for incremental development where you commit small layers as you go). The [Layers](../architecture/layers.md) page explains the three modes and when each is appropriate; [`fim-layer`](../reference/cmd/layer.md) gives the syntax for each.

---

## What you learned

You took a fresh FlatImage core, bootstrapped an Arch root inside it, installed Steam, pulled the host's GPU and audio drivers in through capsules, granted the host resources it needed, wired up a writable user environment, set it as the default boot command, registered it in the host's application menu, and committed the whole stack into the binary. The same shape works for any application available in a distro's package repository:

```
get a fresh core
  → fim-root builder --from <distro:release> install <packages...>
  → fim-capsule set <capsules...>
  → fim-perms set <perms...>
  → fim-env add <USER/HOME/XDG_*=...>
  → fim-boot set <program>
  → fim-desktop manifest set <manifest.json>
  → fim-desktop integrations set <items...>
  → fim-layer overlay save
```

Until you ran the final commit, every change lived in `.steam.flatimage.data/` next to the binary — a scratch area you could wipe and start over from. That's the rhythm of building a FlatImage: experiment freely in the data directory, commit when satisfied.
