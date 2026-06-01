---
tags:
  - howto
  - getting-started
  - multi-root
---

# Download and Run

Get started with FlatImage in under a minute.

## Quick Start

```bash
# Download the core FlatImage
wget -O app.flatimage {{ FLATIMAGE_RELEASE_URL }}/core-x86_64.flatimage

# Make it executable
chmod +x app.flatimage

# Initialize a root system (e.g., Debian)
./app.flatimage fim-root builder --from debian:bookworm install bash

# Run it
./app.flatimage
```

You're now inside an isolated Debian environment!

## Available Distributions

FlatImage ships as a single **core** binary. Root systems are initialized at runtime using `fim-root builder`:

**Debian:**
```bash
./app.flatimage fim-root builder --from debian:bookworm install bash
```

**Alpine Linux:**
```bash
./app.flatimage fim-root builder --from alpine:v3.21 install busybox
```

**Fedora:**
```bash
./app.flatimage fim-root builder --from fedora:42 install bash
```

To list all supported distributions, run:

```bash
./app.flatimage fim-root builder remote list
```


You can initialize multiple root systems in the same FlatImage and switch between them with `fim-root system use`.

See [fim-root](../../reference/cmd/root.md) for details.

## Exit the Container

Press `CTRL+D` or type `exit` to leave the container.
