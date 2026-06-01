---
tags:
  - howto
  - getting-started
  - multi-root
---

# Install Applications

Install software inside your FlatImage with flatroot.

## Prerequisites

Initialize a root system and grant network permission:

```bash
# Initialize a Debian root
./app.flatimage fim-root builder --from debian:bookworm install bash

# Grant permissions
./app.flatimage fim-perms add wayland xorg network audio
```

## Installing Packages

Install packages directly via `fim-root builder`. Dependencies are resolved
automatically.

```bash
# Add more packages to an existing Debian root
./app.flatimage fim-root builder --from debian:bookworm install firefox-esr fonts-noto
```

## Verify Installation

Run the installed application:

```bash
# As regular user
./app.flatimage fim-exec firefox-esr

# Check if binary exists
./app.flatimage fim-exec which firefox-esr
```

## Learn More

- [fim-root](../../reference/cmd/root.md) for managing root systems.
- [fim-exec](../../reference/cmd/exec.md) to execute commands as a regular user.
- [fim-perms](../../reference/cmd/perms.md) to configure permissions.
