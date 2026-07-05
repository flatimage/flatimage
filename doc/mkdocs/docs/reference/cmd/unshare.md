---
tags:
  - reference
  - unshare
  - namespaces
---

# Configure Namespace Unsharing

Unsharing a namespace cuts the container off from one of the host's kernel resources: its network stack, its process table, its hostname. The container shares all of them with the host by default, and each namespace is unshared on its own.

For what a namespace is, see [namespaces(7)](https://man7.org/linux/man-pages/man7/namespaces.7.html).

## Namespaces

| Namespace | What the container gets when it is unshared |
|---|---|
| `net` | A network stack of its own, carrying nothing but loopback |
| `pid` | A process table of its own, so the application sees its own processes alone |
| `ipc` | Its own System V IPC and POSIX message queues |
| `uts` | Its own hostname and domain name |
| `user` | Its own user namespace, so a uid inside it maps to no host uid |
| `cgroup` | Its own cgroup root, so the host's hierarchy stays out of view |
| `all` | Every namespace above. |

## Commands

The commands govern which namespaces the container unshares at launch.

```txt
fim-unshare
├── add <namespaces...>           Unshare namespaces, keeping the unshared ones
├── del <namespaces...>           Share namespaces with the host again
├── set <namespaces...>           Unshare exactly these namespaces
├── list [--format=<plain|json>]  Print the unshared namespaces
└── clear                         Share every namespace with the host
```

**Adding Namespaces**

Unshares the named namespaces, and leaves the ones already unshared as they are.

```bash
./app.flatimage fim-unshare add net
./app.flatimage fim-unshare add pid ipc
```

**Deleting Namespaces**

Shares the named namespaces with the host again.

```bash
./app.flatimage fim-unshare del net
```

**Setting the Namespaces**

Unshares exactly the named namespaces, so a namespace left out of the command is shared with the host.

```bash
./app.flatimage fim-unshare set user ipc net
```

**Listing the Namespaces**

Prints the unshared namespaces in [Shout](../../architecture/cli.md) form by default, and as JSON under `--format=json`. An image that unshares nothing prints zero bytes.

```bash
$ ./app.flatimage fim-unshare list
unshare.list.0=ipc
unshare.list.1=pid
```

```bash
$ ./app.flatimage fim-unshare list --format=json
[
  "ipc",
  "pid"
]
```

**Clearing the Namespaces**

Shares every namespace with the host again.

```bash
./app.flatimage fim-unshare clear
```