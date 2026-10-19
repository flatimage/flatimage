---
tags:
  - reference
  - boot
---

# Configure Default Command

The boot command is what a FlatImage runs when it is executed with no `fim-*` command of its own — the program that makes the file behave like the application it carries, rather than like a container. An image with no boot command configured opens an interactive `bash` shell inside the container. It runs in the [execution mode](./sandbox.md) the image stores, so under `none` it starts on the host instead.

## Commands

The commands govern the boot command: the program the image runs, and the arguments it always runs with.

```txt
fim-boot
├── set <program> [args...]        Store the program and its arguments
├── show [--format=<plain|json>]   Print the stored boot command
└── clear                          Wipe the stored boot command
```

**Setting the Boot Command**

Takes a program and any number of arguments, and stores them. The program is shell-expanded at launch, so a `$VAR` in it resolves against the environment the application starts with. The arguments are stored verbatim.

The program is resolved against `PATH` inside the container, so it names something the root filesystem carries.

```bash
./app.flatimage fim-boot set firefox
./app.flatimage fim-boot set firefox --no-remote --private-window
```

**Dumping the Boot Command**

Prints the stored program and arguments, in [Shout](../../architecture/cli.md) form by default and as JSON under `--format=json`. An image with no boot command stored prints `boot.show.program=bash`, which is what it runs.

```bash
$ ./app.flatimage fim-boot show
boot.show.args.0=--no-remote
boot.show.args.1=--private-window
boot.show.program=firefox
```

```bash
$ ./app.flatimage fim-boot show --format=json
{
  "program": "firefox",
  "args": [
    "--no-remote",
    "--private-window"
  ]
}
```

A boot command stored with no arguments carries no `args` at all, in either form.

**Clearing the Boot Command**

Wipes the stored program and arguments, so the image opens a `bash` shell again.

```bash
$ ./app.flatimage fim-boot clear
$ ./app.flatimage
[debian-bookworm] / >
```

## Arguments at Launch

The arguments stored with the boot command come first, and the arguments passed on the command line follow them. With `firefox --no-remote` stored:

```bash
$ ./app.flatimage https://example.com
```

runs `firefox --no-remote https://example.com` inside the container.

## Examples

**A Portable Editor**

The image runs `vim` on the file it is handed, like a native executable:

```bash
./app.flatimage fim-root builder --from alpine:v3.21 install busybox vim
./app.flatimage fim-perms add home media network
./app.flatimage fim-boot set vim
./app.flatimage fim-layer overlay save
mv ./app.flatimage ./vim.flatimage

./vim.flatimage myfile.txt
```

**Arguments the Application Always Carries**

Every launch runs `python3` with the interpreter flags, and the script comes from the command line:

```bash
$ ./app.flatimage fim-boot set python3 -i -u
$ ./app.flatimage myscript.py     # python3 -i -u myscript.py
```

**A Shell Command as the Boot Command**

The quotes keep the configuring shell from expanding the command, so the container's shell runs it:

```bash
./app.flatimage fim-boot set bash -c 'cd /workspace && source venv/bin/activate && python main.py'
```
