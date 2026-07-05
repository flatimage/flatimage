---
tags:
  - reference
  - permissions
---

# Configure Permissions

A permission opens one of the host's resources to the application: the display server, the sound card, the home directory, the GPU. A FlatImage grants none of them, so an application starts unable to reach anything of the host's, and each permission is granted on its own.

## Permissions

| Permission | What the application reaches |
|---|---|
| `home` | The host's `$HOME`, read-write, at the same path. |
| `media` | The removable-media directories, read-write: `/media`, `/run/media`, `/mnt` |
| `audio` | The PulseAudio and PipeWire sockets, plus `/dev/snd`, `/dev/dsp` and `/proc/asound` |
| `wayland` | The Wayland compositor's socket, named by `WAYLAND_DISPLAY` |
| `xorg` | The X11 display, through the authority file `XAUTHORITY` names |
| `dbus_user` | The session bus, named by `DBUS_SESSION_BUS_ADDRESS` |
| `dbus_system` | The system bus, at `/run/dbus/system_bus_socket` |
| `udev` | The udev runtime directory, `/run/udev` |
| `input` | The input devices, `/dev/input` and `/dev/uinput` |
| `usb` | The USB devices, `/dev/bus/usb` and `/dev/usb` |
| `gpu` | The GPU device nodes: `/dev/dri`, and the host's NVIDIA nodes |
| `network` | The host's name resolution, read-only: `/etc/host.conf`, `/etc/hosts`, `/etc/nsswitch.conf`, `/etc/resolv.conf` |
| `dev` | The whole of the host's `/dev` |
| `shm` | POSIX shared memory, `/dev/shm` |
| `optical` | The CD and DVD drives, `/dev/sr*` with their `/dev/sg*` pairs |
| `all` | Every permission above. It stands alone in a command, and cannot be combined with the others |

## Commands

The commands govern which of the host's resources the container may reach.

```txt
fim-perms
├── add <perms...>                Grant permissions, keeping the granted ones
├── del <perms...>                Revoke permissions
├── set <perms...>                Grant exactly these permissions
├── list [--format=<plain|json>]  Print the granted permissions
└── clear                         Revoke every permission
```

**Adding Permissions**

Grants the named permissions, and leaves the ones already granted as they are.

```bash
./app.flatimage fim-perms add wayland
./app.flatimage fim-perms add wayland audio gpu
```

**Deleting Permissions**

Revokes the named permissions.

```bash
./app.flatimage fim-perms del network
```

The `all` token stands for every permission at once, in the verb's direction: `add all` and `set all` grant them all, and `del all` revokes them all — the same as `clear`.

**Setting the Permissions**

Grants exactly the named permissions, so a permission left out of the command ends up revoked.

```bash
./app.flatimage fim-perms set home media network wayland xorg audio gpu
```

**Listing the Permissions**

Prints the granted permissions in [Shout](../../architecture/cli.md) form by default, and as JSON under `--format=json`. An image that grants nothing prints zero bytes.

```bash
$ ./app.flatimage fim-perms list
perms.list.0=audio
perms.list.1=gpu
perms.list.2=wayland
```

```bash
$ ./app.flatimage fim-perms list --format=json
[
  "audio",
  "gpu",
  "wayland"
]
```

**Clearing the Permissions**

Revokes every permission.

```bash
./app.flatimage fim-perms clear
```

## Examples

**A Desktop Application**

The display server, sound, and the GPU nodes with the host's driver libraries behind them:

```bash
./app.flatimage fim-perms add wayland xorg audio gpu network
./app.flatimage fim-capsule add gpu audio
```