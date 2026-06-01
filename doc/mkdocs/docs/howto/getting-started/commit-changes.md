---
tags:
  - howto
  - getting-started
  - layers
---

# Commit Changes

Save your installed applications and configurations permanently.

## What is `fim-layer overlay save`?

The `fim-layer overlay save` command compresses your current filesystem changes (installed packages, modified files) into a permanent layer. Without saving, changes only persist in the live overlay (the temporary writable layer).

## Basic Usage

### Save to the Binary

Embed changes directly into the FlatImage executable (default destination):

```bash
# Set the compression level (0-9)
export FIM_COMPRESSION_LEVEL=0
# Save the overlay to the binary
./app.flatimage fim-layer overlay save
```

Now `app.flatimage` is a portable application in a single file!

## What Gets Committed?

The commit captures all changes in the writable layer:

- Installed packages
- Created files and directories

## After Committing

- Changes are permanent and compressed
- The temporary writable layer is cleared
- The FlatImage size increases by the compressed layer size

## Learn More

- [fim-layer](../../reference/cmd/layer.md) for advanced layer management.
