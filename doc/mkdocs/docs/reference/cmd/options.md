---
tags:
  - reference
  - options
---

# Configure Options

Options are additional FlatImage features to enable.

## Options

**`casefold`** — the container's paths are matched case-insensitively, through CIOPFS.

**`notify`** — each launch sends a desktop notification announcing the application, carrying the icon that [`fim-desktop`](./desktop.md) installed.

**`all`** — every option above. It stands alone in a command, and cannot be combined with the others.

## Commands

The commands govern which options the image launches with.

```txt
fim-options
├── add <options...>              Enable options, keeping the enabled ones
├── del <options...>              Disable options
├── set <options...>              Enable exactly these options
├── list [--format=<plain|json>]  Print the enabled options
└── clear                         Disable every option
```

**Adding Options**

Enables the named options, and leaves the ones already enabled as they are.

```bash
./app.flatimage fim-options add casefold
./app.flatimage fim-options add casefold notify
```

**Deleting Options**

Disables the named options.

```bash
./app.flatimage fim-options del notify
```

**Setting the Options**

Enables exactly the named options, so an option left out of the command ends up disabled.

```bash
./app.flatimage fim-options set casefold
```

**Listing the Options**

Prints the enabled options in [Shout](../../architecture/cli.md) form by default, and as JSON under `--format=json`. An image with no option enabled prints zero bytes.

```bash
$ ./app.flatimage fim-options list
options.list.0=casefold
options.list.1=notify
```

```bash
$ ./app.flatimage fim-options list --format=json
[
  "casefold",
  "notify"
]
```

**Clearing the Options**

Disables every option.

```bash
./app.flatimage fim-options clear
```

## Ephemeral options

`FIM_OPTIONS` overrides the stored set, it is a colon-separated list.

```bash
FIM_OPTIONS=casefold:notify ./app.flatimage
FIM_OPTIONS= ./app.flatimage                  # this launch enables no option at all
```

## Examples

**Announcing the Application on Launch**

```bash
./app.flatimage fim-desktop manifest set ./desktop.json
# Temporary
FIM_OPTIONS=casefold ./app.flatimage
# Permanent (option is baked into the FlatImage)
./app.flatimage fim-options add notify
```
