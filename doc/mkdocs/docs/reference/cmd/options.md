---
tags:
  - reference
  - options
---

# Configure Runtime Options

## What is it?

The `fim-options` command toggles boolean runtime behaviors stored as a single bitfield in the binary's reserved space. The active set is read at boot to decide whether to mount CIOPFS (case-insensitive paths) and whether to fire `notify-send` on container start.

## Available Options

### casefold

Enable case-insensitive path lookup (CIOPFS) inside the container. Critical for Wine / Proton compatibility.

**Effects:**

- A CIOPFS layer is stacked on top of the container filesystem at boot.
- Cannot be combined with the `builtin` overlay backend. There is no automatic fallback: enabling `casefold` while the overlay is `builtin` makes boot fail with `E::casefold is incompatible with builtin overlay`. Set a FUSE backend first with `fim-overlay set unionfs` (or `overlayfs`).

**Example:**

```bash
./app.flatimage fim-options add casefold
```

---

### notify

Fire a `notify-send` desktop notification when the container starts.

**Effects:**

- A `notify-send` invocation is run with the application's icon and name on container boot.
- Requires `notify-send` to be available on the host.

**Example:**

```bash
./app.flatimage fim-options add notify
```

---

### all

Special value that enables every option. Cannot be combined with others.

**Example:**

```bash
./app.flatimage fim-options add all
```

## How to Use

Use `./app.flatimage fim-help options` to print the usage:

```txt
fim-options : Toggle runtime options (casefold filesystem, startup notification)
Note: Options: casefold, notify, all
Usage: fim-options <add|del|set> <options...>
  <add> : Enable one or more options
  <del> : Disable one or more options
  <set> : Replace all enabled options with the specified set
  <options...> : One or more options
Example: fim-options add casefold notify
Example: fim-options set casefold
Note: The 'all' option enables every option and cannot be combined with others
Usage: fim-options <list|clear>
  <list> : Lists the currently enabled options
  <clear> : Disable all options
```

### Add

```bash
./app.flatimage fim-options add casefold
./app.flatimage fim-options add casefold notify
```

Existing options are preserved.

### Set (replace)

```bash
./app.flatimage fim-options set casefold
```

All previous options are removed; only the specified ones remain.

### Delete

```bash
./app.flatimage fim-options del notify
```

### List

```bash
./app.flatimage fim-options list
```

### Clear

```bash
./app.flatimage fim-options clear
```

## Per-invocation Override

The `FIM_OPTIONS` environment variable overrides the persistent slot for one invocation:

```bash
# Force casefold on for this run only
FIM_OPTIONS=casefold ./app.flatimage

# Both options
FIM_OPTIONS=casefold:notify ./app.flatimage

# Explicit empty set (disable both)
FIM_OPTIONS= ./app.flatimage
```

When `FIM_OPTIONS` is set, the persistent slot is ignored. Tokens are case-insensitive; unknown tokens are silently ignored. The persistent slot is unchanged by env-var overrides.

## How it Works

The active set is stored as a `uint64_t` bitfield in reserved space (`casefold` = bit 0, `notify` = bit 1). At boot, `Flags::create()` calls `Options::contains(Option::CASEFOLD)` and `Options::contains(Option::NOTIFY)` to populate the runtime flags; `contains` is env-aware and consults `FIM_OPTIONS` before falling back to the bitfield.
