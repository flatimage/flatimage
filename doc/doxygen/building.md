@page building Building

FlatImage bundles several external tools to provide its core functionality. The tools are fetched at build time from a release URL (`REMOTE_TOOLS`), which acts as a curated proxy to prevent breaking changes and allow for behavioral patches when needed. Build-time metadata is embedded into the boot binary using C++23's `#embed` feature.

The build produces a single **core** binary — `core-<arch>.flatimage` — that ships with **no root system**. A root filesystem is bootstrapped at runtime with `fim-root builder` rather than baked in at build time.

[TOC]

## Building FlatImage {#build_build}

The build is fully Docker-based; no host toolchain or `chroot` is required. The entry point is the Python build pipeline, `deploy/flatimage.py`. Export `REMOTE_TOOLS` and invoke it directly:

```bash
export REMOTE_TOOLS=https://github.com/flatimage/tools/releases/download/v3-202606011239
./deploy/flatimage.py [--arch x86_64]
```

- `--arch` defaults to `x86_64`.
- `REMOTE_TOOLS` is required (the full release URL, including the tag) — the build aborts if it is unset.

## Environment Variables {#build_vars}

- `REMOTE_TOOLS` (required) - Release URL containing the per-arch tool binaries, e.g., ``
  
The boot binary's CMake build is driven with these build-args (set by the pipeline, not by the user):

- `FIM_RESERVED_SIZE` - Reserved configuration space (4 MiB / 4,194,304 bytes).
- `FIM_FILE_TOOLS` - Path to the generated `tools.json` (the embedded list of
  tool names, `#embed`-ed into the boot binary).
- `FIM_FILE_META` - Path to the generated `meta.json` (build metadata embedded
  via `#embed`).

## Build Process Steps {#build_steps}

`deploy/flatimage.py` performs the following stages:

1. **Fetch tool binaries**: Wipes `build/`, then downloads each tool in the
   `TOOLS` map from `REMOTE_TOOLS` as `<release-name>-linux-<arch>` together with
   its `<release-name>-metadata.json`. Generates `tools.json` and `meta.json`.

2. **Docker compilation**: Compiles the in-tree binaries inside Docker images and
   extracts them via `docker create` / `docker cp` / `docker rm`:
   - `boot`, `magic`, `fim_janitor` via `docker/Dockerfile.boot` (boot embeds the tool metadata with `#embed`).
   - `fim_portal`, `fim_portal_daemon` via `docker/Dockerfile.portal`.
   - `fim_bwrap_apparmor` via `docker/Dockerfile.bwrap_apparmor`.

3. **UPX compression**: Compresses the fetched tools with UPX, **except** `boot`
(needs intact ELF sections for `objcopy` patching), `dwarfs_aio` , `fim_portal`,
`fim_portal_daemon`, `fim_bwrap_apparmor`, `fim_janitor` (already compressed in
their Dockerfiles).

4. **ELF assembly** (`create_elf`): Concatenates the components into the final
   binary:
   - Computes the reserved-space offset (boot size + every embedded tool, each
     prefixed by an 8-byte size) and patches the boot ELF's
     `.fim_reserved_offset` section with `objcopy --update-section`.
   - Writes the FlatImage magic bytes with the `magic` tool.
   - Appends each tool as `[u64 size][bytes]`, in `TOOLS` order.
   - Appends the 4 MiB reserved configuration region (zeroed).
   - Optionally appends a DwarFS layer.

5. **Distribution**: Writes the final artifact and its checksum to `build/dist/`.

## Post-Build Output {#post_build}

The `build/dist/` directory contains:

- `core-<arch>.flatimage` - The single-file core FlatImage binary (e.g.
  `core-x86_64.flatimage`).
- `core-<arch>.flatimage.sha256sum` - Checksum for integrity verification.

## Other CMake Targets {#build_targets}

The Python pipeline builds the full image. For partial builds, the CMake `FIM_TARGET` option selects a single target:

- `-DFIM_TARGET=boot` - Build only the boot binary.
- `-DFIM_TARGET=test` - Build the C++ doctest suite (`ctest`).
- `-DFIM_TARGET=mkdocs` - Build the user documentation site.
- `-DFIM_TARGET=doxygen` - Build the developer API documentation.
