#!/usr/bin/env python3
"""
flatimage.py — Build core-<arch>.flatimage

Fetches tool binaries from flatimage/tools GitHub releases, compiles the
Rust workspace via Docker, and assembles the final ELF.

Usage:
    REMOTE_TOOLS=<tools release URL> python3 flatimage.py --arch x86_64
"""

import argparse
import datetime
import hashlib
import json
import os
import shlex
import shutil
import struct
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

# Reserved space appended after the embedded tools: 4 MiB. build.rs receives
# this same value as a docker build arg, so the runtime's layout checks and
# the appended bytes have one source.
RESERVED_SIZE = 4 * 1024 * 1024


def announce(message: str):
    """Print a phase banner."""
    print(f"==> {message}")


def abort(message: str):
    """Print an error and exit; the pipeline never continues past a failure."""
    print(f"ERROR: {message}", file=sys.stderr)
    sys.exit(1)


def run(argv: list, **kwargs):
    """Run an argv list (never a shell string), abort on failure."""
    argv = [str(arg) for arg in argv]
    print(f"  $ {shlex.join(argv)}")
    result = subprocess.run(argv, **kwargs)
    if result.returncode != 0:
        print(f"ERROR: command failed with exit code {result.returncode}", file=sys.stderr)
        sys.exit(result.returncode)
    return result


class Git:
    """Reads the build stamps from the host checkout.
    """

    def __init__(self, path_dir_repo: Path):
        self.path_dir_repo = path_dir_repo

    def tag_latest(self) -> str:
        """The single `v*` tag at HEAD (the FIM_VERSION stamp)."""
        tags = self._output(["tag", "--points-at", "HEAD", "--list", "v*"]).splitlines()
        if len(tags) != 1:
            abort(f"expected exactly one v* tag at HEAD, found {len(tags)}: {tags}")
        return tags[0]

    def commit_short(self) -> str:
        """The abbreviated HEAD commit (the FIM_COMMIT stamp)."""
        return self._output(["rev-parse", "--short", "HEAD"])

    def _output(self, args: list) -> str:
        """Run git in the repo; abort on failure or empty output."""
        cmd = ["git", "-C", str(self.path_dir_repo)] + args
        result = subprocess.run(cmd, capture_output=True, text=True)
        out = result.stdout.strip()
        if result.returncode != 0 or not out:
            if result.stderr.strip():
                print(result.stderr.strip(), file=sys.stderr)
            abort(f"`{' '.join(cmd)}` failed — a git checkout with reachable "
                  f"tags is required to stamp the build")
        return out


class Tools:
    """The embedded-tool set: fetches release binaries and metadata into
    build/bin and build/meta, and owns the ordered name list every later
    stage consumes (Elf appends in this order; the runtime's relocation
    extracts in this order via the embedded tools.json).
    """

    # Key: name in bin/ (what flatimage expects); value: name in the tools
    # release, or None for binaries built locally from the Rust workspace.
    NAMES = {
        "fim_portal":         None,
        "fim_portal_daemon":  None,
        "fim_bwrap_apparmor": None,
        "fim_janitor":        None,
        "flatcapsule":        "flatcapsule",
        "flatroot":           "flatroot",
        "bash":               "bash",
        "busybox":            "busybox",
        "bwrap":              "bwrap",
        "ciopfs":             "ciopfs",
        "dwarfs_aio":         "dwarfs",
        "overlayfs":          "overlayfs",
        "unionfs":            "unionfs",
        # magick dropped: icon scaling is in-process via the `image` crate.
    }

    # Symlinks to create from dwarfs_aio
    DWARFS_SYMLINKS = ["mkdwarfs", "dwarfs", "dwarfsck", "dwarfsextract"]

    def __init__(self, remote: str, arch: str, path_dir_build: Path):
        if not remote:
            abort("REMOTE_TOOLS is required (full release URL including tag)\n"
                  "  e.g.: REMOTE_TOOLS=https://github.com/flatimage/tools/"
                  "releases/download/v3-202604011430")
        self.remote = remote
        self.arch = arch
        self.path_dir_bin = path_dir_build / "bin"
        self.path_dir_meta = path_dir_build / "meta"
        self.path_file_tools_json = path_dir_build / "tools.json"
        self.path_file_meta_json = path_dir_build / "meta.json"

    @property
    def names(self) -> list:
        """The ordered embed list."""
        return list(self.NAMES.keys())

    def path_bin(self, name: str) -> Path:
        """Location of a tool binary under build/bin."""
        return self.path_dir_bin / name

    def fetch(self):
        """Download every released tool + metadata, link the dwarfs applets,
        and write the two JSON files build.rs embeds into the fim library."""
        announce("Fetching tools")
        self.path_dir_bin.mkdir(parents=True, exist_ok=True)
        self.path_dir_meta.mkdir(parents=True, exist_ok=True)
        for name, release in self.NAMES.items():
            if release is None:
                continue  # Built locally, not fetched
            # build/ is wiped at the start of every run — fetch
            # unconditionally so no stale or partial artifact on disk can
            # ever be trusted.
            self._fetch_tool(name, release)
            self._fetch_metadata(release)
        self._link_dwarfs()
        self._write_meta()
        self._write_names()

    def _fetch_tool(self, name: str, release: str):
        print(f"  Fetching {release}-{self.arch} → {name}")
        path_file = self.path_bin(name)
        self._download(f"{self.remote}/{release}-linux-{self.arch}", path_file)
        path_file.chmod(0o755)

    def _fetch_metadata(self, release: str):
        print(f"  Fetching {release}-metadata.json")
        self._download(f"{self.remote}/{release}-metadata.json", self._path_meta(release))

    def _download(self, url: str, path_file: Path):
        """Stream a URL to a file; any network or HTTP failure aborts."""
        try:
            with urllib.request.urlopen(url) as response, open(path_file, "wb") as out:
                shutil.copyfileobj(response, out)
        except (urllib.error.HTTPError, urllib.error.URLError) as e:
            abort(f"failed to fetch {url}: {e}")

    def _path_meta(self, release: str) -> Path:
        return self.path_dir_meta / f"{release}-metadata.json"

    def _link_dwarfs(self):
        """The dwarfs multi-call applet names, all pointing at dwarfs_aio."""
        for name in self.DWARFS_SYMLINKS:
            link = self.path_dir_bin / name
            if link.exists() or link.is_symlink():
                link.unlink()
            link.symlink_to("dwarfs_aio")

    def _write_meta(self):
        """Merge the per-tool metadata into meta.json (feeds fim-version).

        Every fetched tool must have its metadata — a missing file is a hard
        error, never a silent omission.
        """
        combined = {}
        for name, release in self.NAMES.items():
            if release is None:
                continue
            path_file = self._path_meta(release)
            if not path_file.exists():
                abort(f"missing metadata for {release}: {path_file}")
            combined[name] = json.loads(path_file.read_text())
        self.path_file_meta_json.write_text(json.dumps(combined))

    def _write_names(self):
        """tools.json — the order contract with the runtime's relocation
        (embedded into the fim library via include_str!)."""
        self.path_file_tools_json.write_text(json.dumps(self.names))


class Upx:
    """Compresses the fetched tool binaries in place."""

    # boot: needs ELF sections intact for objcopy patching
    # dwarfs_aio: incompatible with UPX
    # fim_*: shipped exactly as built from the Rust workspace
    EXCLUDE = {"boot", "dwarfs_aio", "fim_portal", "fim_portal_daemon",
               "fim_bwrap_apparmor", "fim_janitor"}

    def compress(self, path_dir: Path):
        announce("Compressing binaries")
        for path in sorted(path_dir.iterdir()):
            if not self._eligible(path):
                continue
            print(f"  Compressing {path.name}")
            run(["upx", "-6", "--no-lzma", path])

    def _eligible(self, path: Path) -> bool:
        return (not path.is_symlink()
                and path.name not in self.EXCLUDE
                and path.is_file())


class Docker:
    """Builds the release image and extracts artifacts from it.

    Knows nothing about FIM_* names or which binaries exist — main composes
    the build args and the artifact map.
    """

    def __init__(self, path_dir_context: Path, path_file_dockerfile: Path, tag: str):
        self.path_dir_context = path_dir_context
        self.path_file_dockerfile = path_file_dockerfile
        self.tag = tag

    def build(self, build_args: dict):
        """docker build with one --build-arg per entry."""
        announce("Compiling flatimage components")
        print("  Building Rust workspace (musl static)")
        argv = ["docker", "build", self.path_dir_context]
        for key, value in build_args.items():
            argv += ["--build-arg", f"{key}={value}"]
        argv += ["-t", self.tag, "-f", self.path_file_dockerfile]
        run(argv)

    def copy_artifacts(self, artifacts: dict):
        """Copy container-path → host-path pairs out of a throwaway
        container; extracted files are made executable."""
        cid = self._container_create()
        try:
            for src, dst in artifacts.items():
                run(["docker", "cp", f"{cid}:{src}", dst])
                Path(dst).chmod(0o755)
        finally:
            self._container_remove(cid)

    def _container_create(self) -> str:
        return subprocess.check_output(["docker", "create", self.tag], text=True).strip()

    def _container_remove(self, cid: str):
        run(["docker", "rm", cid], capture_output=True)


class Elf:
    """Assembles the final self-executing binary: boot + size-prefixed tools
    + zeroed reserved region + optional DwarFS layer."""

    def __init__(self, tools: Tools, path_bin_magic: Path, size_reserved: int):
        self.tools = tools
        self.path_bin_magic = path_bin_magic
        self.size_reserved = size_reserved

    def assemble(self, path_file_output: Path, path_file_layer: Path = None):
        announce("Assembling ELF")
        shutil.copy2(self.tools.path_bin("boot"), path_file_output)
        offset = self._offset_reserved(path_file_output.stat().st_size)
        print(f"  FIM_RESERVED_OFFSET: {offset}")
        self._patch_offset(path_file_output, offset)
        self._stamp_magic(path_file_output)
        with open(path_file_output, "ab") as f:
            for name in self.tools.names:
                self._append_embedded(f, self.tools.path_bin(name).read_bytes())
            f.write(b"\x00" * self.size_reserved)
            if path_file_layer and path_file_layer.exists():
                self._append_embedded(f, path_file_layer.read_bytes())
        path_file_output.chmod(0o755)

    def _offset_reserved(self, size_boot: int) -> int:
        """Where the reserved region begins: boot + Σ(8-byte size prefix +
        tool), in embed order."""
        return size_boot + sum(8 + self.tools.path_bin(name).stat().st_size
                               for name in self.tools.names)

    def _patch_offset(self, path_file_output: Path, offset: int):
        """Write the offset into the boot ELF's .fim_reserved_offset section
        (objcopy reads the new section content from a file)."""
        with tempfile.NamedTemporaryFile(delete=False) as f:
            f.write(struct.pack("<I", offset))
            path_file_offset = f.name
        try:
            run(["objcopy",
                 "--update-section", f".fim_reserved_offset={path_file_offset}",
                 path_file_output])
        finally:
            os.unlink(path_file_offset)

    def _stamp_magic(self, path_file_output: Path):
        """Write the FlatImage magic bytes via the freshly built magic tool."""
        run([self.path_bin_magic, path_file_output])

    def _append_embedded(self, file, data: bytes):
        """The [u64 little-endian size][bytes] frame relocation reads back."""
        file.write(struct.pack("<Q", len(data)))
        file.write(data)


def write_checksum(path_file_output: Path) -> str:
    """Write <output>.sha256sum in the same line format sha256sum emits."""
    sha = hashlib.sha256()
    with open(path_file_output, "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            sha.update(chunk)
    digest = sha.hexdigest()
    Path(f"{path_file_output}.sha256sum").write_text(f"{digest}  {path_file_output}\n")
    return digest


def main():
    parser = argparse.ArgumentParser(description="Build core-<arch>.flatimage")
    parser.add_argument("--arch", required=True, help="Target architecture (e.g. x86_64)")
    parser.add_argument(
        "--version",
        help="FIM_VERSION stamp the build uses, e.g. continuous; defaults to the single v* tag at HEAD",
    )
    args = parser.parse_args()

    # Resolve paths
    path_dir_script = Path(__file__).resolve().parent
    path_dir_fim = path_dir_script.parent
    path_dir_build = path_dir_fim / "build"
    path_dir_dist = path_dir_build / "dist"

    # Clean and create build directory
    if path_dir_build.exists():
        shutil.rmtree(path_dir_build)
    path_dir_build.mkdir()
    path_dir_dist.mkdir()
    os.chdir(path_dir_build)

    git = Git(path_dir_fim)
    tools = Tools(os.environ.get("REMOTE_TOOLS", ""), args.arch, path_dir_build)
    docker = Docker(path_dir_fim,
                    path_dir_fim / "docker" / "Dockerfile.rust-build",
                    "flatimage-release")

    announce(f"Building core-{args.arch}.flatimage (tools: {tools.remote})")

    tools.fetch()

    # The stamps are resolved here on the host (.dockerignore excludes .git,
    # so git is unavailable inside the build context) and injected as build
    # args; build.rs hard-errors if any is missing.
    docker.build({
        "FIM_RESERVED_SIZE": RESERVED_SIZE,
        "FIM_FILE_TOOLS": "/work/build/tools.json",
        "FIM_FILE_META": "/work/build/meta.json",
        "FIM_VERSION": args.version or git.tag_latest(),
        "FIM_COMMIT": git.commit_short(),
        "FIM_TIMESTAMP": datetime.datetime.now().strftime("%Y%m%d%H%M%S"),
    })
    # The six [[bin]] names of the Rust workspace, spelled out here and
    # nowhere else. magic is a build tool (used by Elf), never embedded.
    path_release = "/work/target/x86_64-unknown-linux-musl/release"
    docker.copy_artifacts({
        f"{path_release}/boot":               tools.path_bin("boot"),
        f"{path_release}/magic":              path_dir_build / "magic",
        f"{path_release}/fim_janitor":        tools.path_bin("fim_janitor"),
        f"{path_release}/fim_portal":         tools.path_bin("fim_portal"),
        f"{path_release}/fim_portal_daemon":  tools.path_bin("fim_portal_daemon"),
        f"{path_release}/fim_bwrap_apparmor": tools.path_bin("fim_bwrap_apparmor"),
    })

    Upx().compress(tools.path_dir_bin)

    path_file_output = path_dir_dist / f"core-{args.arch}.flatimage"
    Elf(tools, path_dir_build / "magic", RESERVED_SIZE).assemble(path_file_output)

    digest = write_checksum(path_file_output)
    announce(f"Done: {path_file_output} "
             f"({path_file_output.stat().st_size / 1024 / 1024:.1f} MiB)")
    print(f"    SHA256: {digest}")


if __name__ == "__main__":
    main()
