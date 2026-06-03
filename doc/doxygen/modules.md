@page modules Modules

This section provides an organized overview of all headers grouped by functionality.
Click on the header links to view detailed API documentation.

---

[TOC]

# Core System {#mod_core}

## Configuration & Boot

- `src/config.hpp` - Global configuration structures.
  Defines the `FlatImage` struct with all runtime paths, metadata, and build
  information, plus the `config()` factory that populates it.
- `src/common.hpp` - Common includes, type aliases, and shared utilities used
  across the codebase. Single point of inclusion for standard library headers.
- `src/macro.hpp` - Preprocessor macros for compile-time configuration and
  code generation. Includes helper macros for error handling and debugging.
- `src/boot/relocate.hpp` - Executable relocation and tool extraction. When the
  binary still carries its appended tool/layer data (detected by comparing the
  file size against the ELF size), it extracts the embedded `fim_boot` plus the
  ~14 bundled tools into the runtime `bin/` directory and `execve`s `fim_boot`.

---

# Reserved Space System {#mod_reserved}

The reserved space is a **block within the ELF binary** that stores persistent configuration. This allows FlatImage to be self-contained with all settings embedded in the executable itself, surviving file moves and copies. The file `reserved/reserved.hpp` provides low-level read/write functions for reserved space access. Provides `read()` and `write()` primitives that all other reserved handlers use.

---

# Filesystem Implementations {#mod_filesystems}

FlatImage stacks up to **4 filesystem types**: zero or more compressed read-only
DwarFS base layers, plus a writable overlay whose backend (BUILTIN / OverlayFS /
UnionFS) is selected via the `fim-overlay` command or the `FIM_OVERLAY`
environment variable, and an optional CIOPFS case-folding layer enabled via
`fim-options add casefold`. The overlay is only mounted when DwarFS layers are
present; a core image ships with none.

## Core Filesystem Infrastructure

- `filesystems/filesystem.hpp` - Abstract base class defining the filesystem interface.
  All filesystem implementations inherit from this and implement `mount()` and destructor
  for automatic unmounting. Provides RAII semantics for mount lifecycle.

- `filesystems/controller.hpp` - **Orchestrates the complete filesystem stack**.
  - Handles mounting sequence: DwarFS layers → Overlay (BUILTIN/OverlayFS/UnionFS) -> Case folding.
  - Spawns the janitor process for cleanup. Holds a defensive `Ensure` guard against casefold over a BUILTIN overlay, but in practice the sandbox resolves that incompatibility first by switching to unionfs (see the Filesystem Selection Logic below), so this guard is not the user-facing path.
  - This is the main entry point for filesystem operations.

## Overlay Implementations

- `filesystems/overlayfs.hpp` - **OverlayFS (fuse-overlayfs)**: Kernel-like overlay via FUSE.
  - Good performance, copy-on-write semantics.
  - Compatible with case folding (CIOPFS).
  - Supports UID/GID squashing and work directory for state tracking.
  - [Buggy](https://github.com/containers/fuse-overlayfs/issues/432) on multiple layers due to [this commit](https://github.com/containers/fuse-overlayfs/commit/6a0de4a5b0f7845ab2ec3e242c1a8e6d68168dd6).

- `filesystems/unionfs.hpp` - **UnionFS (unionfs-fuse)**: Pure FUSE union filesystem.
  - Medium performance (higher CPU usage than overlayfs), but more compatible.
  - Compatible with case folding (CIOPFS).
  - Use case: Priority compatibility fallback of FlatImage.

- `BUILTIN` (implemented in controller): Sandbox's native overlay capability.
  - No external tools required, but cannot be combined with CIOPFS. Fast and simple.
  - Use case: Default mode when no case folding needed.

## Specialized Filesystems

- `filesystems/dwarfs.hpp` - **DwarFS**: Compressed read-only filesystem for base layers.
  - Excellent compression.
  - Supports offset/size specification for embedded layers. Magic header: "DWARFS" (6 bytes).
  - Use case: Embedding OS layers within the FlatImage binary.

- `filesystems/ciopfs.hpp` - **CIOPFS**: Case-insensitive overlay filesystem.
  - Provides Windows-style case folding for Wine/Proton compatibility.
  - Transparent case conversion layer that stacks over other FUSE filesystems.
  - Limitation: Cannot be combined with BUILTIN overlays.
  - Use case: Wine applications, Windows compatibility.

- `filesystems/utils.hpp` - **Filesystem utilities**. Provides utility functions for managing instances and layers.
  - Includes path monitoring and instance state tracking.
  - Use case: Filesystem state queries and utility operations.

## Filesystem Selection Logic

```
User selects overlay type (BUILTIN/OVERLAYFS/UNIONFS)
  ↓
If case folding enabled AND overlay is BUILTIN:
  ↓
  automatic fallback to UNIONFS (warning logged: "casefold cannot be
  used with builtin overlay, falling back to unionfs")
  ↓
Mount DwarFS layers (base OS)
  ↓
Mount selected overlay (copy-on-write)
  ↓
If case folding: mount CIOPFS over overlay
  ↓
Final mount point ready for application
```

---

# Sandboxing & Isolation {#mod_sandbox}

## Sandbox Abstraction

- `sandbox/sandbox.hpp` - **Abstract sandbox base class**. Defines virtual primitives for bind mounts, environment, UID/GID, and permissions. Implements the shared lifecycle in `start()`, in this order: filesystem mount + root resolution, user configuration, backend-specific `setup()` (system bindings, portal config, overlay), permissions, capsules, host portal daemon + heartbeats, then `run()`.

- `sandbox/bwrap.hpp` - **Bubblewrap sandbox backend**. Implements the sandbox interface using bubblewrap for unprivileged containerization via Linux namespaces. Builds bwrap CLI arguments for bind mounts, UID/GID mapping, AppArmor profiles, and overlay configuration.

- `sandbox/types.hpp` - **Shared sandbox types**. User identity (`Id`, `User`), overlay configuration, log paths, and bwrap work directory cleanup. Minimal dependencies to avoid circular includes.

---

# Command Parser & Execution {#mod_parser}

## Parser Infrastructure

- `parser/parser.hpp` - **Command-line argument parser**. Tokenizes arguments and routes to command handlers. Supports container execution (`fim-exec`, default boot), configuration commands (`fim-boot`, `fim-env`, ...), and root-system management (`fim-root builder`/`system`).

- `parser/interface.hpp` - Abstract command interface that all command implementations must follow. Defines the contract for command execution and help text generation.

- `parser/executor.hpp` - **Command executor**. Manages command lifecycle and filesystem setup before execution. Handles the transition from parsing to actual command execution, including environment preparation and cleanup.

## Command Implementations

All commands are implemented in `parser/cmd/` and follow a consistent pattern:

- `parser/cmd/help.hpp` - **Help system**. Generates usage documentation for all commands. Includes examples, arguments, and notes. Uses HelpEntry builder pattern for formatting.

- `parser/cmd/bind.hpp` - **Bind mount management** (`fim-bind`). Add/delete/list host path bindings (ro, rw, dev types). Stores configuration in reserved space (1 MiB JSON).

- `parser/cmd/desktop.hpp` - **Desktop integration** (`fim-desktop`). Setup menu entries, MIME types, and icons. Generates XDG-compliant `.desktop` files and icon sets. Supports entry, mimetype, and icon integrations. Paths auto-update on binary relocation.

- `parser/cmd/icon.hpp` - Embedded default application icon (SVG asset) used when
  desktop integration is requested without a caller-supplied icon. The actual
  PNG/JPG scaling for hicolor installation is driven from `parser/cmd/desktop.hpp`
  (the `arr_sizes` set `{16,22,24,32,48,64,96,128,256}`) via `lib/image.hpp::resize`.

- `parser/cmd/layers.hpp` - **Filesystem layer management** (`fim-layer`). Subcommands are `overlay save` (compress the live overlay into a DwarFS layer) and `stack <add|list>` (append an existing layer file to the binary's stack, or list embedded + external layers). Uses `mkdwarfs` with configurable compression levels (0-9). Layers are stacked with newest taking precedence.

## Available Commands

```
Configuration:
  fim-boot      - Set default startup command
  fim-env       - Manage environment variables
  fim-bind      - Configure bind mounts
  fim-overlay   - Select overlay filesystem backend
  fim-layer     - Manage filesystem layers
  fim-options   - Toggle runtime options (casefold, notify)
  fim-perms     - Configure sandboxing permissions
  fim-unshare   - Configure namespace unsharing
  fim-capsule   - Borrow host GPU/audio driver stacks
  fim-desktop   - Desktop integration setup

Execution:
  fim-exec      - Execute command in the container
  fim-instance  - Running instance commands

Root management:
  fim-root      - Manage root systems (builder passthrough + system list/use/show)

Information:
  fim-version   - Display version information
  fim-help      - Display command help
```

---

# Portal IPC System {#mod_portal}

The portal provides **FIFO-based inter-process communication** between FlatImage instances and between containers and the host system. Designed to work across PID namespaces using heartbeat FIFOs for liveness detection and signal FIFOs for cross-namespace signal forwarding.

## Portal Components

- `portal/portal.hpp` - **Portal daemon spawning and heartbeat management**. Spawns portal daemons via `ns_portal::spawn()` with double-fork daemonization. Provides `Heartbeat` RAII struct and `heartbeat_start()` for daemon liveness monitoring (1 byte / 100ms write, 500ms poll timeout).

- `portal/portal_daemon.cpp` - **Portal daemon process**. Listens on a FIFO for JSON messages, forks a child for each request. Monitors parent liveness via heartbeat FIFO with `poll()`. Runs in HOST or GUEST mode.

- `portal/portal_dispatcher.cpp` - **Portal dispatcher process** (`fim_portal`). Client interface for sending process requests. Creates 7 per-command FIFOs (stdin, stdout, stderr, exit, pid, heartbeat, signal). Forks a sentinel process for liveness detection across PID namespaces. Forwards signals via a signal FIFO (async-signal-safe).

- `portal/child.hpp` - **Portal child process handler**. Spawns grandchild (the actual command) with redirected stdio via FIFOs. Writes heartbeat bytes while grandchild is alive. Monitors signal FIFO and forwards signals to grandchild via `kill()`.

- `portal/config.hpp` - Portal constants (`SECONDS_TIMEOUT`, `SIZE_BUFFER_READ`).

## Portal Database Components

- `db/portal/daemon.hpp` - **Daemon configuration**. Mode (HOST/GUEST), listen FIFO path, heartbeat FIFO path, binary path. Serialization/deserialization for environment variable transport.

- `db/portal/dispatcher.hpp` - **Dispatcher configuration**. FIFO directory path, target daemon FIFO path, log path. Per-instance isolation via PID-based paths.

- `db/portal/message.hpp` - **Message format and serialization**. Defines the JSON message protocol with 7 FIFO paths (stdin, stdout, stderr, exit, pid, heartbeat, signal), command vector, and environment array.

---

# Runtime Database {#mod_database}

The runtime database stores FlatImage component configurations. These configuration are stored in the binary and immutable unless explicitly changed through FlatImage's configuration commands.

## Database Handlers

- `db/db.hpp` - **Main database interface**. Provides database CRUD operations.
- `db/env.hpp` - Runtime environment variable storage.
- `db/bind.hpp` - Runtime bind mount tracking.
- `db/boot.hpp` - Stores the current default boot command.
- `db/desktop.hpp` - Runtime desktop integration state.
- `db/capsule.hpp` - Parses the `flatcapsule` manifest consumed when capsules are enabled.

## Database vs Reserved Space

| Feature | Reserved Space | Runtime Database |
|---------|---------------|------------------|
| Persistence | Permanent (in ELF) | Session only |
| Location | FlatImage binary | Runtime directories |
| Size | 4 MB total | No fixed limit |
| Purpose | Configuration | Transient state |
| Survives moves | ✅ Yes | ❌ No |

---

# Library Utilities {#mod_library}

Reusable utility modules used throughout the codebase.

## System Integration

- `lib/log.hpp` - **Thread-safe logging with fork safety**. Uses `thread_local` storage and `pthread_atfork()` to handle multi-threading and process forking correctly.  Supports 5 log levels (DEBUG, INFO, WARN, ERROR, CRITICAL) with compile-time dispatch.  Automatic file/line capture, sink file support, and format string utilities.

- `lib/subprocess.hpp` - **Process execution utilities**. Spawns child processes with proper error handling, output capture, and timeout support. Provides both synchronous and asynchronous execution modes. Includes pipe management for stdin/stdout/stderr redirection.

- `lib/subprocess/pipe.hpp` - Pipe creation and management for subprocess communication. Handles data forwarding between the parent and the child.

- `lib/linux.hpp` - **Linux syscall wrappers** and OS-specific utilities. Includes mount/umount wrappers, namespace operations, and low-level system calls not exposed by C++ standard library.

- `lib/env.hpp` - **Environment variable manipulation**. Utilities for getting, setting, and unsetting environment variables with proper error handling. Supports variable expansion and substitution.

## Binary & Filesystem

- `lib/elf.hpp` - **ELF binary parsing and manipulation**. Reads ELF headers, sections, and symbols. Used for locating the reserved space offset and patching binaries. Implements ELF64 format support for reading FlatImage metadata.

- `lib/fuse.hpp` - **FUSE filesystem utilities**. Detection of FUSE filesystems, mounting, unmounting, and status checking. Includes fusermount wrapper for proper FUSE cleanup.

- `lib/image.hpp` - **Image processing** (PNG/JPG). Resizes icons to multiple standard sizes for desktop integration. Shells out to **ImageMagick** (the bundled `magick` tool) for reading dimensions, resizing, and format conversion.

---

# Standard Library Extensions {#mod_std}

C++ standard library supplements and utilities.

## Type System Extensions

- `std/expected.hpp` - **`Value<T>` framework** (a `std::expected<T, std::string>` wrapper, a Rust-like Result type). The project-wide return type for every fallible function; errors propagate via the `Pop`/`Try`/`Ensure` control-flow macros (see `src/macro.hpp`). Provides explicit error handling without exceptions and monadic operations (`and_then`, `or_else`, `transform`).
- `std/concept.hpp` - **Concept definitions** for template constraints. Includes concepts for string representability, iterability, and other type requirements.
- `std/enum.hpp` - Enum class wrapper including string conversion, iteration, and reflection.

## String & Container Utilities

- `std/string.hpp` - **String manipulation utilities**. Includes `static_string` for compile-time strings and additional string utility functions.

- `std/vector.hpp` - Vector utilities including range operations, transformations, and vector-specific algorithms. Supplements std::vector with convenience methods.

- `std/filesystem.hpp` - Filesystem path utilities and extensions. Wraps std::filesystem with additional helpers for common path operations.