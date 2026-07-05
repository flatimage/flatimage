---
tags:
  - howto
  - getting-started
  - boot
  - exec
---

# Run Applications

Execute applications inside your FlatImage container.

## One-Time Execution

Use `fim-exec` to run commands without entering the container:

```bash
# Run Firefox once
./app.flatimage fim-exec firefox

# Run with arguments
./app.flatimage fim-exec firefox https://example.com

# Run shell commands
./app.flatimage fim-exec sh -c 'ls -la /usr/bin | grep python'
```

## Set Default Boot Command

Configure what runs when you execute the FlatImage without arguments.

### Set the Boot Command

```bash
# Set Firefox as default
./app.flatimage fim-boot set firefox

# Now this launches Firefox directly
./app.flatimage
```

### With Pre-configured Arguments

```bash
# Always start Firefox in private mode
./app.flatimage fim-boot set firefox --private-window

# Launch with the pre-configured argument
./app.flatimage https://example.com
# Equivalent to: firefox --private-window https://example.com
```

### View Current Boot Command

```bash
./app.flatimage fim-boot show
```

Output (default `plain` format — dotted `KEY=VALUE` under the `boot.show` command path):
```
boot.show.args.0=--private-window
boot.show.program=firefox
```

### Clear Boot Command

Revert to default bash shell:

```bash
./app.flatimage fim-boot clear
```

## Complete Example

Create a portable application launcher:

```bash
# Download the core image
wget -O firefox.flatimage {{ FLATIMAGE_RELEASE_URL }}/core-x86_64.flatimage
chmod +x firefox.flatimage

# Initialize a Debian root with Firefox (Debian ships firefox-esr, not firefox)
./firefox.flatimage fim-root builder --from debian:bookworm install bash firefox-esr fonts-noto

# Configure permissions
./firefox.flatimage fim-perms add network xorg wayland audio gpu

# Set as boot command
./firefox.flatimage fim-boot set firefox

# Commit everything
./firefox.flatimage fim-layer overlay save

# Now it works like a native executable
./firefox.flatimage
./firefox.flatimage https://example.com
```

## Learn More

- [fim-perms](../../reference/cmd/perms.md) for all available permissions.
- [fim-exec](../../reference/cmd/exec.md) - Execute commands in the container (use `--uid 0 --gid 0` for root)
- [fim-root](../../reference/cmd/root.md) - Manage root systems
- [fim-boot](../../reference/cmd/boot.md) - Configure default boot command
