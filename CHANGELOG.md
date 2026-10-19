# Changelog

## Unreleased

### Added

**Commands**

- **fim-capsule** - Bring slices of the host's userspace into the sandbox at launch via [flatcapsule](https://github.com/flatcapsule/flatcapsule)
    - **gpu** - Inject the host's GPU userspace stack (libGL/libvulkan and the driver/ld-linux closure).
    - **audio** - Inject the host's audio userspace stack (libpulse/libasound/libpipewire clients and the ALSA bridge plugins).
    - Capsules layer on top of the matching permission (`gpu`/`audio`): the permission opens the device nodes and sockets, the capsule brings the userspace libraries.
- **fim-options** - Toggle runtime options (`casefold`, `notify`, `all`), consolidating the former `fim-casefold` and `fim-notify` commands.
- **fim-sandbox** - Select how an execution runs the boot program, with `set`, `show` and `clear`:
    - **bwrap** - Run the program inside the sandbox
    - **none** - Run the program on the host
    - `FIM_SANDBOX` overrides the stored mode for a single invocation.
- **fim-layer mount** - Manage per-layer mountpoints, addressed by the layer's content hash:
    - **set** - `fim-layer mount set <sha256> /opt/game` points an included layer at an absolute container path.
    - **del** - Remove a layer's mountpoint.
    - **list** - Print the layers that carry a mountpoint.
    - **clear** - Remove every layer mountpoint.

**Layers**

- **Mounted layers** - `fim-layer stack add --mount=/opt/game ./game.layer` appends a layer and grafts its content into the active root at `/opt/game`.
- **Layer identity** - Every layer appended into the binary is recorded with its SHA-256 content hash and a kind.

**Multi-Root System**

- Hold several distribution roots side by side with a default root selected by name.
- **Root override** - `FIM_ROOT` selects an existing filesystem root, leaving the stored active root unchanged. It resolves from the process environment, then from the `fim-env` store, then from the active root, and an empty value is refused.

**Boot**

- **dwarfsck / dwarfsextract** - Enabled the DwarFS check and extract tools in the boot binary.

**Environment**

- **Data directory** - `FIM_DIR_DATA` can now be set in `fim-env` to relocate the persistent host data directory: `fim-env add 'FIM_DIR_DATA="$FIM_DIR_SELF"/.app.data.alt'`. The stored value is expanded like every other `fim-env` entry, the process environment takes precedence over it, an empty stored value is rejected with an error, and an unreadable `fim-env` store falls back to the default `.{BINARY_NAME}.data`.

### Fixed

- **FUSE**:
    - `wait_fuse` exits immediately with an error when the FUSE process dies instead of hanging until the timeout
    - Fixed dwarfs hanging after failure properly propaging the error with a factory method
- **Sandbox** - Resolve the root from the upper directory in builtin mode when the root is not yet committed; diagnose the user-namespace / AppArmor cause before prompting for elevation; detect concurrent builtin-overlay instances and fail with guidance to use `FIM_OVERLAY=unionfs`.
- **Bindings** - Fixed the unreachable `dev` bind type.
- **Portal** - Fixed partial and leftover read data when reassembling lines split across reads.
- **Environment** - `search_path` now returns an existing absolute path instead of rejecting it.
- **Build** - Fixed the `Error` macro for Clang compatibility.
- **Instances**
    - Bind one instance per data directory, `fim-instance` requires no index. Multiple instances should different data directories, to avoid ovelayfs issues.
    - Concurrent-launch race: an instance registers itself in the per-data-dir registry *before* checking for other instances.
    - Stale `work/<pid>` entries left behind by crashed or killed instances are swept at the next launch.


### Changed

- **Runtime** - Rewritten in Rust; the CLI grammar, the image format, and the reserved-space layout are unchanged.
- **CLI**
    - Complete rework to the new specification (four grammars: collection, item, sub-command, ad-hoc).
    - Multi-value arguments are now **space-separated**.
    - Outputs follow a GNU friendly grammar.
- **fim-version** - Replaced the positional `short`/`full`/`deps` verbs with `fim-version [--format=plain|json|short]`.
- **fim-root**
    - `builder` — a thin delegation exposing the full [flatcapsule](https://github.com/flatroot/flatroot) surface.
    - `system` — Manage active rootfs.
- **fim-layer** - Reworked into:
    - **overlay** item (`save` with optional `--from`/`--to`)
    - **stack** collection of stacking layers.
    - **mount** collection of mountpoints.
- **fim-desktop**
    - Redesigned around target sub-nouns.
    - Auto-resize icons greater than 1MB limit; icon scaling and SVG rasterization run in-process.
    - A manifest whose icon is an `http(s)://` URL downloads through a built-in HTTPS client instead of spawning the bundled `wget`.
- **fim-bind** - Adopted `src:dst:mode` token syntax (a literal `:` in paths is unsupported) and added `set`/`clear`
- **fim-exec** - UID/GID are now set via `--uid`/`--gid` flags (Replacing the `FIM_ROOT` toggle).
- **Overlay backend** - The bubblewrap-native overlay was renamed to **builtin** (`FIM_OVERLAY=builtin`).
- **Sandbox**
    - Introduced a backend-agnostic Sandbox abstraction with a Bwrap backend.
    - Per-instance log directory renamed `bwrap/` → `sandbox/`.
    - Default interactive prompt simplified to `[<root>]` (`FIM_ROOT_ACTIVE`, default `flatimage`), dropping the `flatimage-` prefix.
- **Portal** - Replaced PID-based daemon and command liveness with heartbeat FIFOs and a host-side sentinel process that works across PID namespaces, this allows the portal to work when `fim-unshare pid` is in effect.
- **Filesystems** - Mounts are constructed via factory methods; a failed layer mount now hard-fails the launch instead of being silently skipped.
- **Configuration** - Replaced the build-time `Distribution` enum with runtime root identification..
- **Logger**
    - All log levels write to stderr: errors are always shown for every command; warn, info, and debug messages require `FIM_DEBUG=1`.
    - Fatal errors print a cause chain, are mirrored into the instance's `boot.log`, and exit with code 125. `FIM_DEBUG=1` additionally appends stack backtraces to error reports.
- **Strict configuration values** - Invalid input is an error instead of a silent fallback:
    - `FIM_COMPRESSION_LEVEL` - A non-integer or out-of-range value aborts (no clamping into 0-9 or silent default).
    - `FIM_DIR_DATA` - Set but empty aborts (not treated as unset).
    - `FIM_LAYERS` - A path that does not exist aborts the launch (not skipped with a warning).

**Build & Integration**

- **Build pipeline** - Rewritten in Python (`deploy/flatimage.py`).
- **CI**
    - Produces a single distro-agnostic **`core-<arch>.flatimage`** (replacing the per-distro images)
    - Replaced Docker Buildx with plain `docker build`; the unittest container gained `sudo` + host Docker access; the continuous workflows no longer run tests (release depends only on `build`).

**Testing**

- Aligned the C++ doctest and Python CLI suites with the new CLI specification.
- Added coverage for multi-root workflows.
- Host/guest portal stdio/exit/signal/PID-unshare behaviour, and FUSE mount failure.

### Removed

- **Builtin NVIDIA symlinking in favor of [flatcapsule](https://github.com/flatcapsule/flatcapsule)**a.
- **Embedded ImageMagick** - The `magick` tool is no longer embedded, shrinking the image and the extracted tool set.
- **fim-recipe** and **fim-remote** - The recipe system was removed in favor of [flatcompose](https://github.com/flatcompose/flatcompose).
- **fim-casefold** and **fim-notify** - Folded into `fim-options`.
- **`fim-version short|full|deps`** - Positional verbs replaced by `--format`.
- **Environment variables**:
    - `FIM_ROOT` (as the `fim-exec` uid/gid toggle) - Use `fim-exec --uid/--gid`.
    - `FIM_CASEFOLD` - Use `FIM_OPTIONS`.
    - `FIM_DIST` - Replaced by `FIM_ROOT_ACTIVE` to work with the multi-root system.
- **Per-distro release artifacts** - Replaced by `core-<arch>.flatimage`.

## v2.0.1

### Changed

- **Documentation** - Updated logo URL in README.md.

### Fixed

- **Boot Startup** - Check for fusermount3 on startup to ensure FUSE compatibility.
- **Default Recipe URL** - Fixed default recipe URL configuration.
- **Layer Commit Cleanup** - Made commit cleanup more permissive to handle file erasure failures gracefully.

## v2.0.0

### Added

**Commands**

- **fim-recipe** - Fetch and install package recipes with recursive dependency resolution.
    - Support for embedding desktop integration in recipes.
- **fim-remote** - Configure remote URL for recipe management.
- **fim-desktop**
    - **dump** - Export desktop entry, MIME types, and icon data from image.
    - **clean** - Option to clean desktop integration files from the system.
    - Support for URLs in desktop setup JSON files.
- **fim-boot**
    - **set**, **show**, and **clear** sub-commands for boot configuration.
- **fim-layer** - Layer management with multiple sub-commands:
    - **commit** - Commit changes with three modes:
        - **binary** - Commit changes directly to the FlatImage binary.
        - **layer** - Save changes as a numbered layer file in the layers directory.
        - **file** - Export changes to a specific file path.
    - **list** - List all embedded and external layers in format `index:offset:size:path`.
- **fim-overlay** - Select and manage filesystem overlay type (BWRAP, OverlayFS, UnionFS) for performance tuning.
- **fim-version**
    - **short** - Dumps a short version string.
    - **full** - Dumps a json with version and build data.
    - **deps** - Dumps a json with dependency information.
- **fim-instance** - Manage multiple instances with instance listing and targeted command execution.
- **fim-perms**
    - **add** - Add all permission types at once with the `all` argument.
    - **clear** - Option to clear all permission entries.
    - **Permissions**
        - **Optical** - Include optical drive access (`/dev/sr*` and `/dev/sg*`).
        - **Dev** - Add 'dev' permission to grant access to all devices in `/dev`.
        - **Shm** - Include `/dev/shm` permission for shared memory access.
- **fim-unshare** - Configure Linux namespace isolation with bubblewrap's unshare options.
    - Supports 6 namespace types: **user**, **ipc**, **pid**, **net**, **uts**, **cgroup**.
- **fim-env**
    - **clear** - Option to clear all environment variables.

**Build & Integration**

- **MkDocs CMake Integration** - Seamlessly integrate MkDocs documentation generation with CMake build system.
- **Doxygen Developer Documentation** - Create comprehensive Doxygen-based developer documentation for codebase architecture and API.
- **GitHub Actions Integration** - Reusable composite actions for building, testing (DocTest & UnitTest), and platform CLI setup.
- **Gitea CI Support** - Full CI/CD support for self-hosted Gitea instances with act_runner compatibility.

**Testing**
- [Doctest](https://github.com/doctest/doctest) - Integration with C++ testing suite.
- [Unittest](https://docs.python.org/3/library/unittest.html) - CLI tests with python's unittest.

**Misc**

- **Portal Host-to-Container CLI** - FIFO-based inter-process communication mechanism enabling commands to execute on host from within container.
- **Multi-Instance Management** - Multiple FlatImage instances with independent filesystem state.
- **Multiple Data Directories** - Run the same application binary with distinct data directories via `FIM_DIR_DATA`.
- **Custom FlatImage Binary Path Query** - `FIM_DIR_SELF` environment variable to query the absolute FlatImage binary path.
- **BLUEPRINT Distribution** - Added BLUEPRINT to the distribution enumeration for empty container templates.
- **Thread-Safe Timeout Implementations** - Linux blocking calls with configurable timeouts for improved reliability.
- **Fork-Safe Logger** - Thread-local storage logger with comprehensive documentation and PID tracking.
- **Daemon Mode for Subprocesses** - Optional subprocess daemon mode with grandchild PID return via shared memory.
- **Signal Detection in Subprocess** - Detect and report WIFSIGNALED and WIFSTOPPED conditions after waitpid.

### Changed

- **Configuration** - Made `config.hpp` as a single source of truth for FlatImage.
    - All configuration centralized in `config.hpp` for predictability and maintainability.
    - Moved redundant runtime configurations to compile-time.
    - Moved initialization of paths to `config.hpp`.
    - Filesystem configuration defined in `config.hpp`.
    - Work directory moved to host data directory and instance directory.
- **Environment Variable Storage** - Saved environment variable configurations persistently in the image.
- **Bindings Configuration Storage** - Saved mount binding configurations persistently in the image.
- **Boot Command Configuration Storage** - Saved boot command in the FlatImage binary.
- **Case Folding Configuration Storage** - Saved case folding configuration in the FlatImage binary.
- **Binary Dependencies** - Updated and optimized all embedded tool dependencies.
- **System Device Access** - Improved system device access.
- **Desktop Entry** - Improved desktop integration code.
    - Automatic desktop integration performed when bwrap is invoked.
- **XDG Data Home** - Use XDG_DATA_HOME in desktop integration when defined for better standard compliance.
- **Parser System** - Complete rework of parser with `std::expected` for better error handling.
    - Split parser into executor and parser components.
    - Enhanced parsing interface for better modularity.
- **Reserved Space System** - Reworked reserved binary data library for improved reliability.
    - Compile-time reserved space validation.
    - Log file path in case of read/write failures.
- **Subprocess Library** - Complete rework with streams and threads for improved I/O handling.
    - Default subprocess redirection to `/dev/null`.
    - Stream logic moved to linux library.
    - Make `Stream::Pipe` and daemon mode mutually exclusive.
- **Logger System** - Centralized logging configuration with fork-safe design.
    - Option to change log format based on PID.
    - Avoid resetting log level in `log.hpp`.
    - Configure output streams in `log.hpp`.
    - Compile-time fmt for logging.
    - Use `std::println` for native C++ output.
- **Error Handling** - Compile-time fmt for expected values and improved error propagation.
    - Propagate errors on Pop macro.
    - Log location for exceptions.
    - Configurable return type for `get_expected`.
- **Portal System** - Refactored portal architecture with improved daemon management.
    - Portal daemon started right before bwrap.
    - Detached portal daemon from shell.
    - Use (de-)serialization of portal objects.
- **Filesystem Controller** - Reworked filesystems controller for better layer management.
    - Moved utility functions to `utils.hpp`.
    - Replaced `FIM_[DIRS,FILES]_LAYER` with unified `FIM_LAYERS`.
    - Auto-switch to unionfs when bwrap overlays are used with casefold.
    - Cleanup work directory in filesystem controller.
- **Bwrap Integration** - Improved bubblewrap configuration and overlay handling.
    - Use regular constructor to reduce complexity on bwrap 'work' removal.
    - Removed 'work' bwrap overlay directory.
    - Make bwrap's return code transparent, or exit 125 on error.
- **User Identification** - Reworked user identify resolution for better containerized environment support.
    - Move bashrc to config and make UID and GID configurable.
    - Auto creation of passwd file.
- **Build System** - Enhanced cmake definitions setup and improved deployment scripts.

### Fixed

- **User Identification Setup** - Fixed user identification mechanism in containerized environment.
- **Duplicated Clamp Logic** - Removed duplicate clamp implementations in config.hpp and layers.hpp.
- **Desktop Entry Setup Warning** - Changed desktop entry setup errors to non-blocking warnings.
- **Help Message Formatting** - Standardized help messages to use 2 spaces instead of 3.
- **Desktop Clean JSON Zeroing** - Ensured JSON data is properly zeroed during desktop integration cleanup.
- **Subprocess Variable Error** - Fixed undefined variable error in subprocess.hpp.
- **Desktop Entry Name Sanitization** - Sanitized application names in desktop entry to prevent invalid characters.
- **CIOPFS Examples** - Fixed and included comprehensive example of CIOPFS usage in documentation.
- **Unused Read-Only Flag** - Removed unused is_readonly flag from configuration.
- **Missing Icon Path Handling** - Handled missing icon paths gracefully in desktop entry.
- **DwarFS File Inclusion** - Only include regular files that are readable in DwarFS layers.
- **PulseAudio-Bluetooth Root Ownership** - Handled PulseAudio-Bluetooth files that are only removable by root.
- **Reversed Filesystem Layers** - Fixed double-reversed filesystem layers redundancy.
- **Process Termination in Forks** - Replaced std::abort() with _exit() in child processes for proper cleanup.