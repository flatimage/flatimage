---
tags:
  - architecture
---

# Architecture Overview

## What is FlatImage?

FlatImage is a **single-file container system** for Linux. Everything—code, dependencies, configuration, and filesystems—is packaged into one executable. No installation required, no external files needed.

**Key Features:**

- 📦 **Single file** - One executable contains everything
- 🔒 **Sandboxed** - Secure isolation with granular permissions
- ⚙️ **Reconfigurable** - Change settings after build without recompiling
- 🗜️ **Compressed** - DwarFS compression for efficient storage
- 🔌 **Integrated** - Desktop integration, portal IPC, Wine/Proton support

## Architecture Modules

FlatImage is organized into distinct modules, each handling a specific responsibility:

```mermaid
graph TB
    User[User] --> Boot[Boot Module]
    Boot --> Config[Config Module]
    Config --> FS[Filesystems Module]
    Config --> Portal[Portal Module]
    Config --> Reserved[Reserved-Space Module]

    FS --> Janitor[Janitor Module]
    Portal --> Process[Process Helpers]

    Config --> Sandbox[Sandbox Module]
    Sandbox --> Container[Sandboxed Container]

    Reserved -.reads/writes.-> Binary[FlatImage Binary]

    style Boot fill:#90EE90
    style Config fill:#87CEEB
    style Container fill:#FFB6C6
```

## 1. Boot Module

The boot module is the **entry point** for FlatImage execution. It handles initial setup and binary relocation.

```mermaid
flowchart LR
    A[User executes<br/>FlatImage] --> D[Set metadata<br/>env vars]
    D --> B{Appended<br/>data present?}
    B -->|Yes| C[Extract tools]
    C -. Relocate .-> A
    B -->|No| F[Initialize<br/>configuration]
    F --> G[Parse and run<br/>the command]

    style A fill:#90EE90
    style G fill:#87CEEB
```

**Responsibilities:**

- Initialize logging system
- Set version/commit metadata
- Extract the embedded tools
- Create symlinks
- Relocate the main binary
- Export `FIM_OFFSET`

## 2. Config Module

The config module is the **central configuration object** that contains all runtime settings. Every other module depends on it.

**Responsibilities:**

- Define all filesystem paths
- Configure logging for all subsystems
- Resolve the active root
- Read flags from reserved space
- Resolve the overlay backend
- Gather the layer stack
- Materialize the directory skeleton

## 3. Reserved Space Module

Reserved space is a **configuration storage area** embedded in the ELF binary. This enables post-build reconfiguration.

```
FlatImage Binary (one file)
┌──────────────────────────────┐
│ ELF Header + Code            │ ← the boot binary
├──────────────────────────────┤
│ Embedded Tools               │ ← size-prefixed static binaries
├──────────────────────────────┤
│ Reserved Space (4 MiB)       │ ← configuration storage, in field order:
│ ├─ Permissions               │
│ ├─ Options                   │
│ ├─ Overlay                   │
│ ├─ Boot Command              │
│ ├─ Environment               │
│ ├─ Bind Mounts               │
│ ├─ Unshare                   │
│ ├─ Root                      │
│ ├─ Desktop                   │
│ ├─ Capsules                  │
│ └─ Layer Kinds               │
├──────────────────────────────┤
│ DwarFS Layers                │ ← the appended layer chain
└──────────────────────────────┘
```

**Responsibilities:**

- Store configuration data in the binary
- Provide read/write functions for configuration
- Validate space constraints at compile-time

## 4. Filesystems Module

The filesystems module **mounts and manages** the layered filesystem stack that provides the container's root.

```mermaid
graph TB
    Controller[Filesystem Controller] --> Mount1[Mount DwarFS Layers]
    Controller --> Mount2[Mount Overlay]
    Controller --> Mount3[Mount CIOPFS<br/>optional]
    Controller --> Spawn[Spawn Janitor]

    Mount1 --> Layer0[Layer 0]
    Mount1 --> Layer1[Layer 1]
    Mount1 --> LayerN[Layer N]

    Mount2 --> Union{Overlay Type?}
    Union -->|unionfs| UnionFS[UnionFS-FUSE]
    Union -->|overlayfs| OverlayFS[FUSE-OverlayFS]
    Union -->|builtin| Native[Native Overlay]

    Mount3 --> CIOPFS[Case-Insensitive<br/>Layer]

    Layer0 --> Merged[Merged Root<br/>Filesystem]
    Layer1 --> Merged
    LayerN --> Merged
    UnionFS --> Merged
    OverlayFS --> Merged
    Native --> Merged
    CIOPFS --> Merged

    style Controller fill:#FFD700
    style Merged fill:#90EE90
```

**Responsibilities:**

- Mount DwarFS compressed layers
- Set up overlay filesystem (writable layer)
- Optionally mount CIOPFS for case-insensitivity
- Coordinate filesystem lifecycle
- Spawn janitor for cleanup

**Layer Stack:**
```
┌─────────────────────┐
│ CIOPFS (optional)   │ ← Case-insensitive
├─────────────────────┤
│ Overlay (writable)  │ ← Changes go here
├─────────────────────┤
│ Layer N             │
│ Layer 1             │
│ Layer 0             │
└─────────────────────┘
```

Layers are gathered in a fixed source order — the in-binary chain, then the data directory's `layers/`, then `FIM_LAYERS`

## 5. Janitor Module

The janitor is a **cleanup daemon** that ensures filesystems are properly unmounted if the parent process crashes.

```mermaid
sequenceDiagram
    participant Parent as FlatImage Process
    participant Janitor as Janitor Daemon
    participant FS as Mounted Filesystems

    Parent->>Janitor: spawn(parent_pid, log, work_dir, mountpoints)
    Janitor->>Janitor: Store parent PID

    loop Monitor
        Janitor->>Parent: Check if alive (kill pid 0)
        Parent-->>Janitor: Still alive
    end

    Note over Parent: Process crashes

    Janitor->>Parent: Check if alive
    Parent-->>Janitor: No response

    Janitor->>FS: Unmount all filesystems
    FS-->>Janitor: Unmounted
    Janitor->>Janitor: Remove work/{pid} (bounded backoff)
    Janitor->>Janitor: Exit
```

**Responsibilities:**

- Monitor parent process health
- Un-mount filesystems on parent death
- Remove the instance's mount piont work directory
- Prevent stale FUSE mounts

**Why It's Needed:**

- If FlatImage crashes, FUSE mounts remain
- Stale mounts can cause system issues
- Janitor ensures clean cleanup

## 6. Portal Module

The portal module provides **IPC between host and container** using FIFO-based message passing. It is designed to work across PID namespaces (`--unshare-pid`) using heartbeat FIFOs for liveness detection and signal FIFOs for cross-namespace signal forwarding.

```mermaid
graph TB
    subgraph HostDaemon["Portal Daemon (Host Mode)"]
        HostHB["Heartbeat Monitor<br/>poll daemon/host.heartbeat.fifo"]
        HostLoop["Loop: Poll daemon/host.fifo<br/>for JSON requests"]
        HostFork["Fork child process"]
        HostExec["Execute on host<br/>with I/O via FIFOs"]

        HostHB -.keeps alive.-> HostLoop
        HostLoop -->|Request received| HostFork
        HostFork --> HostExec
        HostExec -.Return to loop.-> HostLoop
    end

    subgraph GuestDaemon["Portal Daemon (Guest Mode)"]
        GuestHB["Heartbeat Monitor<br/>poll daemon/guest.heartbeat.fifo"]
        GuestLoop["Loop: Poll daemon/guest.fifo<br/>for JSON requests"]
        GuestFork["Fork child process"]
        GuestExec["Execute in container<br/>with I/O via FIFOs"]

        GuestHB -.keeps alive.-> GuestLoop
        GuestLoop -->|Request received| GuestFork
        GuestFork --> GuestExec
        GuestExec -.Return to loop.-> GuestLoop
    end

    FimPortal["fim_portal<br/>Inside Container"]
    FimInstance["fim-instance exec<br/>On Host"]

    FimPortal -->|Send JSON request| HostLoop
    HostExec -->|7 FIFOs: stdio + exit +<br/>pid + heartbeat + signal| FimPortal

    FimInstance -->|Send JSON request| GuestLoop
    GuestExec -->|7 FIFOs: stdio + exit +<br/>pid + heartbeat + signal| FimInstance

    style HostDaemon fill:#E8F5E9
    style GuestDaemon fill:#E3F2FD
    style FimPortal fill:#FFF3E0
    style FimInstance fill:#FFF3E0
```

**Responsibilities:**

- Enable host-container command execution
- Redirect stdin/stdout/stderr between processes
- Forward signals
- Fork sentinel process for liveness checks

**How It Works:**

1. **Daemon** listens on its FIFO for requests, alive while the launcher's heartbeat ticks
2. **Dispatcher** sends JSON request with FIFOs to daemon
3. **Daemon** forks child process to execute command
4. **Child** redirects I/O through FIFOs, writes heartbeat, monitors signal FIFO
5. **Dispatcher** forks sentinel (monitors heartbeat), starts redirect threads
6. **Exit code** returned via FIFO after grandchild exits

**Use Cases:**

- Execute host commands from container (`fim_portal`)
- Execute container commands from host (`fim-instance exec`, when using the same data directory)

## 7. Sandbox Module

The sandbox module **assembles and runs the isolated process**. It composes the settings stored in reserved space, the root filesystem mounted by the filesystems module, the resolved user identity, and the capsule manifest into a single bubblewrap invocation whose exit code becomes the image's exit code.

**Responsibilities:**

- Drive the startup sequence
- Refuse a concurrent instance on the same data directory (work-registry guard)
- Apply permission-based filesystem binds
- Configure symlinks with flatcapsule
- Configure container namespaces
- Set user/group identity
- Apply environment variables
- Start portal heartbeats and host daemon
- Run the sandboxed environment

## Module Interaction Flow

Here's how the modules work together during a typical FlatImage execution:

```mermaid
sequenceDiagram
    participant User
    participant Boot
    participant Config
    participant Reserved
    participant Parser
    participant FS as Filesystems
    participant Janitor
    participant Portal
    participant Sandbox
    participant Container

    User->>Boot: Execute FlatImage
    Boot->>Boot: Relocate to /tmp (extract tools, re-exec)
    Boot->>Config: Create configuration

    Config->>Config: Resolve the active root (FIM_ROOT or reserved space)
    Config->>Reserved: Read flags (casefold, notify), overlay type
    Reserved-->>Config: Return settings

    Config->>Config: Gather layer stack, create data-dir skeleton
    Config->>Config: Set environment variables

    Boot->>Parser: Parse command (fim-perms, fim-exec, etc.)

    alt Configuration Command
        Parser->>Reserved: Write configuration
        Reserved-->>Parser: Updated
        Parser-->>User: Configuration saved
    else Container Command
        Parser->>Sandbox: Launch::start()

        Sandbox->>FS: Initialize filesystem controller
        FS->>FS: Mount DwarFS layers
        FS->>FS: Mount overlay (unionfs/overlayfs — builtin defers to bwrap)
        FS->>FS: Mount CIOPFS (if casefold)
        FS->>Janitor: Spawn janitor daemon
        Janitor-->>FS: Running

        Sandbox->>Sandbox: Configure user, environment, permissions, capsules
        Sandbox->>Sandbox: setup() (system binds, portal config)

        Sandbox->>Portal: Start heartbeats + spawn host daemon
        Portal-->>Sandbox: Running

        Sandbox->>Container: run() (execute bwrap)
        Container->>Portal: (Optional) Execute host commands
        Portal-->>Container: Command results
        Container-->>User: Exit code

        Sandbox->>FS: Drop controller
        FS->>Janitor: SIGTERM (janitor removes the work dir, init reaps it)
        FS->>FS: Unmount filesystems
    end
```