---
tags:
  - reference
  - instances
---

# Instances

`fim-instance` runs a command inside a container that is already running, rather than starting one of its own. The command lands in the live container's namespaces, filesystem state and user context, which is what makes it the way to look into a long-running application, or to drive one from the host.

A FlatImage runs one instance per data directory (`FIM_DIR_DATA`), so the command takes no identifier: it targets the instance bound to the data directory it is invoked with. Several instances at once means several data directories, one per instance — see [Multiple Instances](../../howto/instances/multiple-instances.md).

## Commands

```txt
fim-instance
└── exec <cmd> [args...]   Run a command inside the running instance
```

**Executing in the Instance**

Takes a command and its arguments, and runs them inside the live container. Standard input, standard output and standard error are forwarded between the host and the command, and the command's exit code becomes the exit code of the FlatImage.

The instance exists for as long as the process that started it — the boot command, or a [`fim-exec`](./exec.md) — is alive. A command issued while no instance is running for the data directory reports `No instance is running`.

```bash
$ ./app.flatimage fim-exec sleep 1000 &
$ ./app.flatimage fim-instance exec id -u
1000
```

## Examples

**Looking Into a Running Application**

```bash
./app.flatimage fim-instance exec ps aux
./app.flatimage fim-instance exec cat /proc/1/status
```

**Two Instances, Each on Its Own Data Directory**

The data directory is what names the instance, so the same image runs twice, and each command reaches the one it was pointed at:

```bash
$ FIM_DIR_DATA=./data-a ./app.flatimage fim-exec --uid 0 --gid 0 sleep 1000 &
$ FIM_DIR_DATA=./data-b ./app.flatimage fim-exec sleep 1000 &

$ FIM_DIR_DATA=./data-a ./app.flatimage fim-instance exec id -u
0
$ FIM_DIR_DATA=./data-b ./app.flatimage fim-instance exec id -u
1000
```

**The Instance's Lifetime**

The instance goes away with the process that started it:

```bash
$ ./app.flatimage fim-exec sleep 100 &
$ ./app.flatimage fim-instance exec echo "still running"
still running
$ kill %1
$ ./app.flatimage fim-instance exec echo hi
No instance is running
```

For how the host and the container reach each other, see [Portal Architecture](../../architecture/portal.md).
