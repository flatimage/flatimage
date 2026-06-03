---
tags:
  - reference
  - environment
---

# Environment Variables

FlatImage uses environment variables as boot-time inputs that override settings
baked into the binary, as self-description outputs that publish runtime facts to
the launched program, and as conditional bridges that hand selected host sockets
and identifiers into the sandbox.

This page is the authoritative spec. For the *why* behind these choices, see
[Environment (Architecture)](../architecture/environment.md). For task-level
usage of `fim-env` to bake variables into the binary, see
[Environment Variables (How To)](../howto/configuration/environment.md).

| Variable | Category | Description |
|---|---|---|
| `FIM_BIN_SELF` | Boot input / Published | Path to the original FlatImage binary, set by the boot relocator before re-exec; every `Path` derives from this. Read on the host (required — failure is fatal) and also published into the sandbox as the absolute path to the executable file. |
| `FIM_DEBUG` | Boot input | When `1`, enables D/I/W/E logger output; without it only `C::` (critical) lines are printed. Read on host + sandbox. Default `0`. |
| `FIM_MAIN_OFFSET` | Boot input | Diagnostic flag: if set to any value, the boot relocator prints the binary's filesystem-start offset and exits 0 so the layer stack can be mounted manually. Read on host. Default unset. |
| `FIM_DIR_DATA` | Boot input / Published | Override location of the persistent host data directory (roots, layers, caches). Read on host as a boot input; also published into the sandbox. Default `<binary_dir>/.<binary_name>.data`. |
| `FIM_OVERLAY` | Boot input | Override the overlay backend for this invocation: `builtin`, `overlayfs`, `unionfs`. Beats the value stored in reserved space. Read on host. Default = reserved-space setting, else `builtin`. |
| `FIM_OPTIONS` | Boot input | Colon-separated active options; recognised tokens `casefold`, `notify`. Empty string is an explicit empty set; unknown tokens silently ignored. Beats the reserved-space setting. Read on host. Default = reserved-space setting. |
| `FIM_COMPRESSION_LEVEL` | Boot input | DwarFS compression level for `fim-layer overlay save`. Integer in `0..9`; out-of-range values are clamped. Read on host. Default `7`. |
| `FIM_LAYERS` | Boot input | Colon-separated list of extra layer files or directories, added on top of other layer sources (not a replacement). Directories are scanned non-recursively for all regular files, each validated by DwarFS magic (no extension filtering); files are mounted directly. Stacking order, lowest to highest: (1) layers embedded in the binary, (2) layers committed via `fim-layer overlay save`, (3) `FIM_LAYERS`, (4) managed layers under `FIM_DIR_LAYERS`. Read on host. Default unset. |
| `FIM_INSTANCE_TIMEOUT` | Boot input | Seconds the startup busy-check waits for another instance sharing the data directory to exit before refusing to launch. Only one instance per data dir may run at a time, regardless of overlay backend — use a separate `FIM_DIR_DATA` to run instances concurrently. Integer ≥ 0 (`0` = fail immediately if busy); non-numeric falls back to `60`. |
| `UID` | Identity | Numeric user ID for the synthetic `/etc/passwd` sandbox user. Read from the baked `fim-env` map only (live `UID=… ./app` is ignored); overridden by `fim-exec --uid`. Fallback: host UID via `getpwuid()`. When the resolved UID is `0`, `USER` is forced to `root` and `HOME` to `/root`. |
| `GID` | Identity | Numeric group ID for the sandbox user. Read from the baked `fim-env` map only (live env ignored); overridden by `fim-exec --gid`. Fallback: host GID via `getpwuid()`. |
| `USER` | Identity / Published | Username written into `/etc/passwd` and re-exported into the sandbox. Read from baked `fim-env` or live host env. Fallback: host username via `getpwuid()`. Forced to `root` when UID is `0`. |
| `HOME` | Identity / Published | Home directory written into `/etc/passwd` and exported into the sandbox; also read host-side to locate the user's home. Read from baked `fim-env` or live host env. Fallback: host `HOME`, else `pw_dir`. Forced to `/root` when UID is `0`. |
| `SHELL` | Identity / Published | Login shell written into `/etc/passwd` and exported into the sandbox. Read from baked `fim-env` only (live host env ignored). Fallback: the embedded bash path (`<bin>/bash`). |
| `PS1` | Identity | Bash prompt template written into the per-instance `bashrc`. Read from baked `fim-env` only (live host env ignored). Fallback: `[<active-root>] \W > `. |
| `FIM_VERSION` | Published (build metadata) | Semver version baked at build time (e.g. `1.6.2`). |
| `FIM_COMMIT` | Published (build metadata) | Short git commit hash baked at build time. |
| `FIM_TIMESTAMP` | Published (build metadata) | Build timestamp in `YYYYMMDDHHMMSS`. |
| `FIM_PID` | Published (instance identity) | PID of the launching FlatImage process (the host-side parent of the sandbox). |
| `FIM_ROOT_ACTIVE` | Published (instance identity) | Active root system name (e.g. `debian-bookworm`). Empty when no root is selected. |
| `FIM_OFFSET` | Published (instance identity) | Byte offset at which the appended layer stack begins inside the binary. |
| `FIM_DIR_SELF` | Published (directory layout) | Directory holding the binary (`dirname $FIM_BIN_SELF`). |
| `FIM_DIR_GLOBAL` | Published (directory layout) | Shared root for all FlatImage instances on the host: `/tmp/fim`. |
| `FIM_DIR_APP` | Published (directory layout) | Per-build application directory: `/tmp/fim/app/{COMMIT}_{TIMESTAMP}`. |
| `FIM_DIR_APP_BIN` | Published (directory layout) | Where the embedded tools are extracted: `$FIM_DIR_APP/bin`. |
| `FIM_DIR_APP_SBIN` | Published (directory layout) | Symlink directory for tools: `$FIM_DIR_APP/sbin`. |
| `FIM_DIR_INSTANCE` | Published (directory layout) | Per-instance directory (logs, FIFOs, passwd, bashrc): `$FIM_DIR_APP/instance/$FIM_PID`. |
| `FIM_DIR_RUNTIME` | Published (directory layout) | Runtime working directory: `/tmp/fim/run`. |
| `FIM_DIR_RUNTIME_HOST` | Published (directory layout) | Read-only mount of the host root inside the sandbox: `/tmp/fim/run/host`. |
| `FIM_DIR_LAYERS` | Published (directory layout) | Managed layers directory automatically mounted on top of the binary's layers: `$FIM_DIR_DATA/layers`. Referenced by `fim-layer overlay save --to=@fim_dir_layers`. |
| `PATH` | Published (shell) | Prepended with `$FIM_DIR_APP_BIN`, then the host's `PATH`, then standard system bin paths, then `$FIM_DIR_APP_SBIN`. |
| `LD_LIBRARY_PATH` | Published (shell) | Prepended with `/usr/lib/x86_64-linux-gnu:/usr/lib/i386-linux-gnu` so both 64-bit and 32-bit guest libraries resolve. |
| `TERM` | Published (shell) | Set to `xterm` for sandboxed programs that do not have a controlling terminal. |
| `BASHRC_FILE` | Published (shell) | Path to the per-instance `bashrc` the embedded bash sources at startup. |
| `XDG_RUNTIME_DIR` | Host bridge | Resolves Wayland, PipeWire, and Pulse socket paths. Always available; falls back to `/run/user/$uid`. |
| `WAYLAND_DISPLAY` | Host bridge | Wayland compositor socket identifier (e.g. `wayland-0`). Bridged into the sandbox only when the `wayland` permission is enabled. |
| `DISPLAY` | Host bridge | X11 display number (e.g. `:0`). Bridged only when the `xorg` permission is enabled. |
| `XAUTHORITY` | Host bridge | Path to the X11 authority cookie file. Bridged only when the `xorg` permission is enabled. |
| `DBUS_SESSION_BUS_ADDRESS` | Host bridge | D-Bus session bus address; the underlying socket path is extracted and bind-mounted. Bridged only when the `dbus_user` permission is enabled. |
| `PULSE_SERVER` | Host bridge | **Set** by FlatImage to `unix:$XDG_RUNTIME_DIR/pulse/native` after binding the PulseAudio socket, when the `audio` permission is enabled. (For PipeWire and ALSA, FlatImage binds `$XDG_RUNTIME_DIR/pipewire-0`, `/dev/snd`, `/dev/dsp`, and `/proc/asound` directly without an env var.) |
| `FIM_DAEMON_CFG` | Internal IPC | Serialized portal-daemon configuration (mode, FIFO paths, heartbeat path) consumed by `fim_portal_daemon`. Users should not set this. |
| `FIM_DAEMON_LOG` | Internal IPC | Serialized portal-daemon log configuration (parent, child, grandchild log paths) consumed by `fim_portal_daemon`. Users should not set this. |
| `FIM_DISPATCHER_CFG` | Internal IPC | Serialized portal-dispatcher configuration (FIFO directory, daemon FIFO, log path) consumed by `fim_portal` from inside the sandbox. Users should not set this. |
| `FLATROOT_ARG_FROM` | flatroot hand-off | Source spec for `fim-root builder --from`, read by the executor so the value can be sourced from the environment when the flag is absent. |
| `FLATROOT_CACHE_HOME` | flatroot hand-off | Cache directory handed to flatroot; set/pinned to `$FIM_DIR_DATA/flatroot/cache` so package downloads survive across invocations. |
| `FLATROOT_ARG_INSTALL_OUTPUT` | flatroot hand-off | Output directory for the rootfs build; set/pinned to the active root's path under `$FIM_DIR_DATA/roots/`. |
| `REMOTE_TOOLS` | Build-time | URL to the release archive containing the per-arch tool binaries (`bash`, `bwrap`, `dwarfs_aio`, `flatroot`, …), read by `deploy/flatimage.py` and `build.sh` during binary construction. Required; does not affect a finished binary. |

Detail pages: [User Identity](user-identity.md) · [Prompt](prompt.md) ·
[Portal Architecture](../architecture/portal.md).

---

## Quick reference

### Inspect from inside the sandbox

```bash
./app.flatimage fim-exec env | grep FIM_
./app.flatimage fim-exec sh -c 'echo $FIM_ROOT_ACTIVE'
./app.flatimage fim-exec sh -c 'echo "FlatImage $FIM_VERSION ($FIM_COMMIT)"'
```

### Override behaviour for one invocation

```bash
FIM_DEBUG=1 ./app.flatimage                              # verbose logging
FIM_OVERLAY=unionfs ./app.flatimage                      # force UnionFS overlay
FIM_OPTIONS=casefold:notify ./app.flatimage              # enable both options
FIM_COMPRESSION_LEVEL=9 ./app.flatimage fim-layer overlay save
FIM_LAYERS=/path/to/extra.layer ./app.flatimage          # mount an extra layer
FIM_DIR_DATA=/var/lib/fim ./app.flatimage                # relocate data dir
FIM_INSTANCE_TIMEOUT=5 ./app.flatimage                   # wait at most 5s if another instance holds the data dir
```

### Diagnostic offset dump

```bash
FIM_MAIN_OFFSET=1 ./app.flatimage
# Prints the byte offset of the appended filesystem and exits.
```
