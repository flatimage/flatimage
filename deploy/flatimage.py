#!/usr/bin/env python3
"""
flatimage.py — Build core-<arch>.flatimage

Fetches tool binaries from flatimage/tools GitHub releases,
compiles the boot binary via Docker, and assembles the final ELF.

Usage:
    python3 flatimage.py [--arch x86_64] [--tag v3-20260401]
"""

import argparse
import json
import os
import shutil
import struct
import subprocess
import sys
from pathlib import Path

# ── Configuration ───────────────────────────────────────────────────

REMOTE_TOOLS = os.environ.get("REMOTE_TOOLS")
if not REMOTE_TOOLS:
    print("ERROR: REMOTE_TOOLS is required (full release URL including tag)", file=sys.stderr)
    print("  e.g.: REMOTE_TOOLS=https://github.com/flatimage/tools/releases/download/v3-202604011430", file=sys.stderr)
    sys.exit(1)

REMOTE_RECIPES = os.environ.get("REMOTE_RECIPES")
if not REMOTE_RECIPES:
    print("ERROR: REMOTE_RECIPES is required (archive tarball URL)", file=sys.stderr)
    print("  e.g.: REMOTE_RECIPES=https://github.com/flatimage/recipes/archive/refs/heads/v3.tar.gz", file=sys.stderr)
    sys.exit(1)

# Reserved space: 4 MiB
RESERVED_SIZE = 4 * 1024 * 1024

# Tools to embed in the ELF binary.
# Key: name in bin/ directory (what flatimage expects)
# Value: name in tools release (what the release artifact is called)
TOOLS = {
    "fim_portal":        None,  # Built locally
    "fim_portal_daemon": None,  # Built locally
    "fim_bwrap_apparmor": None, # Built locally
    "fim_janitor":       None,  # Built locally
    "flatroot":          "flatroot",
    "bash":              "bash",
    "busybox":           "busybox",
    "bwrap":             "bwrap",
    "ciopfs":            "ciopfs",
    "dwarfs_aio":        "dwarfs",
    "overlayfs":         "overlayfs",
    "unionfs":           "unionfs",
    "magick":            "imagemagick",
}

# Symlinks to create from dwarfs_aio
DWARFS_SYMLINKS = ["mkdwarfs", "dwarfs", "dwarfsck", "dwarfsextract"]

# Binaries excluded from UPX compression
# boot: needs ELF sections intact for objcopy patching
# dwarfs_aio: incompatible with UPX
# fim_*: already compressed in their dockerfiles
UPX_EXCLUDE = {"boot", "dwarfs_aio", "fim_portal", "fim_portal_daemon", "fim_bwrap_apparmor", "fim_janitor"}


def run(cmd, **kwargs):
    """Run a command, abort on failure."""
    print(f"  $ {cmd if isinstance(cmd, str) else ' '.join(cmd)}")
    result = subprocess.run(cmd, shell=isinstance(cmd, str), **kwargs)
    if result.returncode != 0:
        print(f"ERROR: command failed with exit code {result.returncode}", file=sys.stderr)
        sys.exit(result.returncode)
    return result


def fetch_tools(build_dir: Path, arch: str):
    """Download tool binaries and metadata from the tools release."""
    bin_dir = build_dir / "bin"
    meta_dir = build_dir / "meta"
    bin_dir.mkdir(parents=True, exist_ok=True)
    meta_dir.mkdir(parents=True, exist_ok=True)

    for local_name, release_name in TOOLS.items():
        if release_name is None:
            continue  # Built locally, not fetched

        bin_path = bin_dir / local_name
        meta_path = meta_dir / f"{release_name}-metadata.json"

        if not bin_path.exists():
            print(f"  Fetching {release_name}-{arch} → {local_name}")
            run(f"wget -q -O {bin_path} {REMOTE_TOOLS}/{release_name}-linux-{arch}")
            bin_path.chmod(0o755)

        if not meta_path.exists():
            print(f"  Fetching {release_name}-metadata.json")
            run(f"wget -q -O {meta_path} {REMOTE_TOOLS}/{release_name}-metadata.json")

    # Create dwarfs symlinks
    for name in DWARFS_SYMLINKS:
        link = bin_dir / name
        if link.exists() or link.is_symlink():
            link.unlink()
        link.symlink_to("dwarfs_aio")

    # Build combined metadata JSON
    meta_combined = {}
    for local_name, release_name in TOOLS.items():
        if release_name is None:
            continue
        meta_file = meta_dir / f"{release_name}-metadata.json"
        if meta_file.exists():
            meta_combined[local_name] = json.loads(meta_file.read_text())

    (build_dir / "meta.json").write_text(json.dumps(meta_combined))

    # Tools list for #embed
    tools_list = list(TOOLS.keys())
    (build_dir / "tools.json").write_text(json.dumps(tools_list))


def compress_binaries(build_dir: Path):
    """Compress binaries with UPX (skip incompatible ones)."""
    bin_dir = build_dir / "bin"
    for path in sorted(bin_dir.iterdir()):
        if path.is_symlink():
            continue
        if path.name in UPX_EXCLUDE:
            continue
        if not path.is_file():
            continue
        print(f"  Compressing {path.name}")
        run(f"upx -6 --no-lzma {path}")


def docker_build(fim_dir: Path, build_dir: Path):
    """Compile boot, magic, janitor, portal, and bwrap-apparmor via Docker."""
    bin_dir = build_dir / "bin"

    reserved_size = str(RESERVED_SIZE)
    file_tools = "/flatimage/build/tools.json"
    file_meta = "/flatimage/build/meta.json"

    # Boot + magic + janitor
    print("  Building boot binary")
    run(f"docker build {fim_dir} "
        f"--build-arg FIM_RESERVED_SIZE={reserved_size} "
        f"--build-arg FIM_FILE_TOOLS={file_tools} "
        f"--build-arg FIM_FILE_META={file_meta} "
        f"-t flatimage-boot -f {fim_dir}/docker/Dockerfile.boot")

    for src, dst in [
        ("/flatimage/build/src/boot", bin_dir / "boot"),
        ("/flatimage/build/src/magic", build_dir / "magic"),
        ("/flatimage/src/janitor/fim_janitor", bin_dir / "fim_janitor"),
    ]:
        cid = subprocess.check_output(
            ["docker", "create", "flatimage-boot"], text=True
        ).strip()
        run(f"docker cp {cid}:{src} {dst}")
        run(f"docker rm {cid}", capture_output=True)

    # Portal
    print("  Building portal")
    run(f"docker build {fim_dir} -t flatimage-portal -f {fim_dir}/docker/Dockerfile.portal")
    for src, dst in [
        ("/fim/dist/fim_portal", bin_dir / "fim_portal"),
        ("/fim/dist/fim_portal_daemon", bin_dir / "fim_portal_daemon"),
    ]:
        cid = subprocess.check_output(
            ["docker", "create", "flatimage-portal"], text=True
        ).strip()
        run(f"docker cp {cid}:{src} {dst}")
        run(f"docker rm {cid}", capture_output=True)

    # Bwrap apparmor
    print("  Building bwrap-apparmor")
    run(f"docker build {fim_dir} -t flatimage-bwrap-apparmor -f {fim_dir}/docker/Dockerfile.bwrap_apparmor")
    cid = subprocess.check_output(
        ["docker", "create", "flatimage-bwrap-apparmor"], text=True
    ).strip()
    run(f"docker cp {cid}:/fim/dist/fim_bwrap_apparmor {bin_dir / 'fim_bwrap_apparmor'}")
    run(f"docker rm {cid}", capture_output=True)

    # Set permissions
    (build_dir / "magic").chmod(0o755)
    for path in bin_dir.iterdir():
        if path.is_file():
            path.chmod(0o755)


def create_elf(build_dir: Path, output: Path, layer: Path = None):
    """Assemble the final ELF binary from boot + tools + reserved space + optional layer."""
    bin_dir = build_dir / "bin"
    tools_list = list(TOOLS.keys())

    # Start with boot binary
    boot = bin_dir / "boot"
    shutil.copy2(boot, output)

    # Calculate reserved offset
    reserved_offset = output.stat().st_size
    for name in tools_list:
        binary = bin_dir / name
        reserved_offset += 8 + binary.stat().st_size  # 8 bytes size prefix + binary

    print(f"  FIM_RESERVED_OFFSET: {reserved_offset}")

    # Patch .fim_reserved_offset section
    import tempfile
    with tempfile.NamedTemporaryFile(delete=False) as f:
        f.write(struct.pack("<I", reserved_offset))
        offset_file = f.name
    run(f"objcopy --update-section .fim_reserved_offset={offset_file} {output}")
    os.unlink(offset_file)

    # Patch magic bytes
    run(f"{build_dir / 'magic'} {output}")

    # Append binaries with size prefix
    with open(output, "ab") as f:
        for name in tools_list:
            binary = bin_dir / name
            data = binary.read_bytes()
            f.write(struct.pack("<Q", len(data)))
            f.write(data)

        # Append reserved space (zeroed)
        f.write(b"\x00" * RESERVED_SIZE)

        # Append filesystem layer if provided
        if layer and layer.exists():
            layer_data = layer.read_bytes()
            f.write(struct.pack("<Q", len(layer_data)))
            f.write(layer_data)

    output.chmod(0o755)


def main():
    parser = argparse.ArgumentParser(description="Build core-<arch>.flatimage")
    parser.add_argument("--arch", default="x86_64", help="Target architecture (default: x86_64)")
    args = parser.parse_args()

    # Resolve paths
    script_dir = Path(__file__).resolve().parent
    fim_dir = script_dir.parent
    build_dir = fim_dir / "build"
    dist_dir = build_dir / "dist"

    # Clean and create build directory
    if build_dir.exists():
        shutil.rmtree(build_dir)
    build_dir.mkdir()
    dist_dir.mkdir()

    os.chdir(build_dir)

    print(f"==> Building core-{args.arch}.flatimage (tools: {REMOTE_TOOLS})")

    # Fetch tool binaries
    print("==> Fetching tools")
    fetch_tools(build_dir, args.arch)

    # Compile boot + portal + janitor + apparmor
    print("==> Compiling flatimage components")
    docker_build(fim_dir, build_dir)

    # Compress binaries
    print("==> Compressing binaries")
    compress_binaries(build_dir)

    # Create ELF (no filesystem layer — core image)
    print("==> Assembling ELF")
    output = dist_dir / f"core-{args.arch}.flatimage"
    create_elf(build_dir, output)

    # Set default recipe remote
    print("==> Setting recipe remote")
    run(f"{output} fim-remote set {REMOTE_RECIPES}")

    # Checksum
    result = subprocess.check_output(["sha256sum", str(output)], text=True)
    sha = result.split()[0]
    (dist_dir / f"core-{args.arch}.flatimage.sha256sum").write_text(result)

    print(f"==> Done: {output} ({output.stat().st_size / 1024 / 1024:.1f} MiB)")
    print(f"    SHA256: {sha}")


if __name__ == "__main__":
    main()
