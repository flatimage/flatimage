---
tags:
  - reference
  - exec
---

# Execute Commands

`fim-exec` runs a program in the [execution mode](./sandbox.md) the image stores: inside the container under `bwrap`, directly on the host under `none`. The layers are mounted, the permissions and bindings are applied, the desktop integration is brought in line with the stored configuration, and the program runs in that sandbox. The program comes from the command line rather than from the [boot command](./boot.md).

Under `none` there is no sandbox to bind anything into: the program runs as the host user, with the host filesystem, and the permission set plays no part.

## Usage

```txt
fim-exec [--uid <N>] [--gid <N>] [--] <program> [args...]
```

**Running a Program**

The program is resolved inside the container, found in `PATH` or by the absolute path. Every argument after it goes to the program.

```bash
./app.flatimage fim-exec echo "Hello from FlatImage"
./app.flatimage fim-exec ls -la /usr/bin
```

The program's exit code is the exit code of the FlatImage, so a `fim-exec` fits into a script or a pipeline like any other command.

**Ending the Flags**

A `--` ends the FlatImage's own flags, and everything after it goes to the program. This is how a program is handed a flag that `fim-exec` would otherwise read as its own.

```bash
./app.flatimage fim-exec -- ls --uid
```

**Running as Another User**

`--uid` and `--gid` set the user the program runs as inside the container. Without them, the application runs as the host user who started it. The variables `UID` or `GID` stored with [`fim-env`](./env.md) are the primary fallback.

```bash
$ ./app.flatimage fim-exec --uid 0 --gid 0 id
uid=0(root) gid=0(root)
```

## Examples

**Running a Script From the Host**

The script lives on the host, so the container needs a path to reach it — the `home` permission, or a [binding](./bind.md) of the directory it sits in:

```bash
./app.flatimage fim-perms add home
./app.flatimage fim-exec bash ~/scripts/build.sh
```

**Checking What the Application Sees**

```bash
./app.flatimage fim-exec env
./app.flatimage fim-exec cat /etc/os-release
```
