---
tags:
  - reference
  - multi-root
---

# Manage Root Systems

The root system is the Linux distribution the container runs on — the filesystem behind `/`. A FlatImage starts with none, and one is installed into it from an upstream distribution: Debian, Alpine, Arch, Fedora, and the others FlatRoot supports. An image may carry several root systems side by side, and one of them is active at a time. Switching the active one swaps the distribution under the application, layers and configuration untouched.

## Commands

The commands govern the image's root systems: installing one from a distribution, and choosing the one the container runs on.

### Builder

```txt
fim-root builder <args...>   Run the package resolver against the image's roots
```

**Running the Builder**

Hands its arguments to the embedded [FlatRoot](https://github.com/flatimage/flatroot) resolver, verbatim, and points it at the image's own roots directory. This is what installs a distribution, searches its packages, and lists the remotes it can install from. `fim-root builder --help` prints the resolver's own grammar.

The `install` command names the distribution to install with the `--from` argument; the root's name is derived from it. The argument `--from debian:bookworm` installs the root `debian-bookworm`.

```bash
./app.flatimage fim-root builder --from debian:bookworm install bash firefox ca-certificates
./app.flatimage fim-root builder --from alpine:v3.21 search 'busybox*'
./app.flatimage fim-root builder remote list
```

An install into an image that already carries layers is incremental: the resolver is given a view of the roots the image already has, so it adds to a distribution rather than rebuilding it.

**The Resolver Cache**

FlatRoot keeps the package index and the downloaded packages in the image's data directory, under `flatroot/cache/`. A `FLATROOT_CACHE_HOME` the caller sets replaces that directory, which lets one cache serve several images:

```bash
FLATROOT_CACHE_HOME=/srv/app.cache ./app.flatimage fim-root builder --from debian:bookworm install bash
```

### System Management

```txt
fim-root system
├── list [--format=<plain|json>]   Print the installed root systems
├── use <name>                     Make a root system the active one
└── show [--format=<plain|json>]   Print the active root system
```

**Listing the Root Systems**

Prints every root the image carries — the ones in the layers and the ones in the overlay — in [Shout](../../architecture/cli.md) form by default and as JSON under `--format=json`. Each record carries the root's `name` and whether it is the `active` one.

```bash
$ ./app.flatimage fim-root system list
root.system.list.0.active=false
root.system.list.0.name=alpine-v3.21
root.system.list.1.active=true
root.system.list.1.name=debian-bookworm
```

```bash
$ ./app.flatimage fim-root system list --format=json
[
  {
    "active": false,
    "name": "alpine-v3.21"
  },
  {
    "active": true,
    "name": "debian-bookworm"
  }
]
```

**Using a Root System**

Takes the name of an installed root, as printed by `list`, and makes it the active one, so the next launch runs the container on it. Every later launch runs on it, unless overriden by `FIM_ROOT`. A name the image does not carry is refused: `Root '<name>' does not exist`.

```bash
./app.flatimage fim-root system use alpine-v3.21
```

**Dumping the Active Root System**

Prints the active root's name. An image with no root selected prints zero bytes.

```bash
$ ./app.flatimage fim-root system show
root.system.show=debian-bookworm
```

```bash
$ ./app.flatimage fim-root system show --format=json
"debian-bookworm"
```

**One-Shot Root Overriding**

Runs on another installed root, leaving the stored active root unchanged. `FIM_ROOT` names the root the way `list` prints it:

```bash
FIM_ROOT=alpine-v3.21 ./app.flatimage fim-exec cat /etc/os-release
```

An empty `FIM_ROOT` is refused.

## Examples

**Two Distributions in One File**

Each install produces a root of its own, and the active one is what the container runs on:

```bash
$ ./app.flatimage fim-root builder --from debian:bookworm install bash
$ ./app.flatimage fim-root builder --from alpine:v3.21 install busybox
$ ./app.flatimage fim-root system list
root.system.list.0.active=false
root.system.list.0.name=alpine-v3.21
root.system.list.1.active=true
root.system.list.1.name=debian-bookworm

$ ./app.flatimage fim-root system use alpine-v3.21
$ ./app.flatimage fim-exec cat /etc/os-release
```