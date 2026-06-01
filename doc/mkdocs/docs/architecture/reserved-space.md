---
tags:
  - architecture
  - reserved-space
---

# Reserved Space

## Overview

FlatImage's reserved space is an embedded configuration storage area within the binary itself. This enables **post-build reconfiguration** without recompilation - you can modify permissions, environment variables, boot commands, and other settings after the binary has been built.

This architecture makes commands like `fim-perms add`, `fim-env set`, and `fim-boot set` possible by directly modifying the reserved section of the binary file.

## Conceptual Architecture

The reserved space acts as an embedded key-value store within the ELF binary, positioned between the executable code and the filesystem data:

```mermaid
flowchart LR
    Binary["FlatImage Binary"] --> Structure

    subgraph Structure["Binary Structure"]
        direction TB
        S1["ELF Header & Code<br/>Executable program"]
        S2["Reserved Space Marker<br/>Offset symbol"]
        S3["Configuration Storage<br/>Embedded settings"]
        S4["Filesystem Layers<br/>Compressed DwarFS data"]

        S1 --> S2
        S2 --> S3
        S3 --> S4
    end

    Structure --> Access

    subgraph Access["Configuration Access"]
        direction TB
        A1["Read operations<br/>Load settings at boot"]
        A2["Write operations<br/>Modify via fim-* commands"]

        A1 -.-> A2
    end

    style Structure fill:#E3F2FD
    style Access fill:#E8F5E9
    style Binary fill:#90EE90
```

**Key Concepts:**

- **Embedded Storage**: Configuration lives inside the binary file, not in external config files
- **Fixed Offsets**: Each configuration type has a dedicated region with known boundaries
- **Post-Build Modification**: Settings can be changed after compilation
- **Portable**: Configuration travels with the binary - no separate files needed

## Configuration Components

Reserved space stores multiple types of configuration data, each serving a specific purpose:

```mermaid
flowchart LR
    Start([Reserved Space]) --> Categories

    subgraph Categories["Configuration Types"]
        direction TB
        C1["🔒 Security Settings<br/>Permissions, isolation"]
        C2["🎨 Desktop Integration<br/>Icons, menus, MIME types"]
        C3["⚙️ Runtime Config<br/>Environment, boot commands"]
        C4["📁 Filesystem Config<br/>Bind mounts, overlay type"]

        C1 -.-> C2
        C2 -.-> C3
        C3 -.-> C4
    end

    Categories --> Management

    subgraph Management["Configuration Management"]
        direction TB
        M1["Read at boot<br/>Apply settings"]
        M2["Modify via fim-* tools<br/>Update on demand"]
        M3["Persist in binary<br/>No external files"]

        M1 --> M2
        M2 --> M3
    end

    style Categories fill:#E3F2FD
    style Management fill:#E8F5E9
    style Start fill:#90EE90
```

### Security Settings

**Permissions**

- Controls access to host resources (home directory, network, GPU, audio, etc.)
- Stored as a 64-bit bitfield where each bit represents a permission flag
- 15 permissions are currently defined (the `uint64` field leaves room for more)
- **Commands:** `fim-perms add`, `fim-perms del`, `fim-perms list`

**Overlay Type**

- Selects which overlay filesystem to use (UNIONFS, OVERLAYFS, BUILTIN)
- Affects performance and compatibility
- BUILTIN uses the sandbox's native overlay
- **Commands:** `fim-overlay set`, `fim-overlay show`, `fim-overlay clear`

**Options Bitfield**

- 8-byte `uint64_t` bitfield with one bit per runtime option
- Current options: `casefold` (bit 0, case-insensitive paths via CIOPFS — incompatible with BUILTIN overlay) and `notify` (bit 1, `notify-send` on container start)
- Read at boot to populate `Flags::is_casefold` and `Flags::is_notify`; the `FIM_OPTIONS` env var (colon-separated) overrides the slot per invocation
- **Commands:** `fim-options add`, `fim-options del`, `fim-options set`, `fim-options list`, `fim-options clear`

**Unshare Namespaces**

- 2-byte (`uint16_t`) bitfield selecting which Linux namespaces are unshared from the host
- Bits: `user`, `ipc`, `pid`, `net`, `uts`, `cgroup` (each maps to a `bwrap --unshare-*` flag)
- **Commands:** `fim-unshare add`, `fim-unshare del`, `fim-unshare set`, `fim-unshare list`, `fim-unshare clear`

### Desktop Integration

The desktop integration occupies four contiguous slots near the end of the reserved layout: `desktop_manifest`, `desktop_icon`, `desktop_entry`, `desktop_mimetype` (the capsules bitfield follows them). The `fim-desktop` command exposes them as five sub-nouns (the active integrations set lives as a field inside the manifest JSON, not in its own slot).

**Manifest Slot** (`desktop_manifest`)

- JSON config: application name, categories, and the active integrations set (`ENTRY`/`MIMETYPE`/`ICON`)
- Populated by `fim-desktop manifest set <json>` (which also extracts the icon bytes into the icon slot)
- **Commands:** `fim-desktop manifest <set|show|clear>`, `fim-desktop integrations <set|show|clear>`

**Icon Slot** (`desktop_icon`)

- Embedded application icon (PNG, JPG, or SVG bytes) plus a 4-character extension marker
- Automatically scaled to standard sizes (PNG) or copied as scalable (SVG) at boot
- **Commands:** `fim-desktop icon <set|show|clear>` (or written as a side-effect of `manifest set`)

**Entry Slot** (`desktop_entry`)

- Optional override for the `.desktop` file body. Empty by default; when populated, its content is written verbatim to disk on every boot.
- **Commands:** `fim-desktop entry <set|show|clear>`

**Mimetype Slot** (`desktop_mimetype`)

- Optional override for the MIME type XML body. Empty by default; when populated, its content is written verbatim to disk on every boot.
- **Commands:** `fim-desktop mimetype <set|show|clear>`

### Host Driver Capsules

**Capsules Bitfield**

- 8-byte `uint64_t` bitfield (the last reserved field) selecting which host userspace driver stacks are captured into the sandbox at launch
- Bits: `gpu` (bit 0), `audio` (bit 1)
- Read at boot; a capsule-enabled image runs the embedded `flatcapsule` tool against the host and the active root and binds the captured libraries before launch
- **Commands:** `fim-capsule add`, `fim-capsule del`, `fim-capsule set`, `fim-capsule list`, `fim-capsule clear`

### Runtime Configuration

**Boot Command**

- Default command executed when FlatImage starts
- Defines the primary application to run
- Defaults to interactive shell if not set
- Includes command path and arguments
- **Commands:** `fim-boot set`, `fim-boot show`, `fim-boot clear`

**Environment Variables**

- Custom environment variables for the container
- Applied during container initialization
- Supports variable expansion
- Each entry is a key-value pair
- **Commands:** `fim-env add`, `fim-env set`, `fim-env del`, `fim-env list`

### Filesystem Configuration

**Bind Mounts**

- Host-to-guest filesystem mappings
- Defines what host directories are accessible inside the container
- Each bind has a source, destination, and access mode (read-only, read-write, device)
- **Commands:** `fim-bind add`, `fim-bind set`, `fim-bind del`, `fim-bind list`, `fim-bind clear`

**Active Root**

- Name of the active root system (e.g., `"debian-bookworm"`)
- Determines which `roots/<name>/` subdirectory is mounted as the container's `/`
- 256-byte field, UTF-8 null-terminated string
- **Commands:** `fim-root builder install` (auto-selects first root), `fim-root system use`

## How Reserved Space Works

### Configuration Lifecycle

```mermaid
flowchart LR
    Start([User Action]) --> Modify

    subgraph Modify["Modification Phase"]
        direction TB
        M1["User runs fim-* command<br/>e.g., fim-perms add network"]
        M2["Parse command arguments<br/>Extract settings to change"]
        M3["Read current configuration<br/>Load from reserved space"]
        M4["Update configuration<br/>Merge with new values"]

        M1 --> M2
        M2 --> M3
        M3 --> M4
    end

    Modify --> Write

    subgraph Write["Write Phase"]
        direction TB
        W1["Validate new data<br/>Check size limits"]
        W2["Open binary file<br/>Acquire write access"]
        W3["Clear target region<br/>Zero-initialize"]
        W4["Write new data<br/>Update configuration"]

        W1 --> W2
        W2 --> W3
        W3 --> W4
    end

    Write --> Next

    subgraph Next["Next Execution"]
        direction TB
        N1["FlatImage starts"]
        N2["Read reserved space<br/>Load configuration"]
        N3["Apply settings<br/>Configure container"]

        N1 --> N2
        N2 --> N3
    end

    style Modify fill:#E3F2FD
    style Write fill:#FFF3E0
    style Next fill:#E8F5E9
    style Start fill:#90EE90
```

### Read and Write Operations

**Write Process:**

1. Validate that new data fits within allocated space
2. Open the binary file with write permissions
3. Navigate to the configuration's region
4. Clear existing data (zero-initialization)
5. Write new configuration data
6. Close the file

**Read Process:**

1. Open the binary file in read-only mode
2. Navigate to the configuration's region
3. Read the configuration data
4. Parse and validate the data
5. Return the configuration

**Safety Guarantees:**

- **Bounds Checking**: All operations validate that data fits within allocated space
- **Atomic Regions**: Each configuration type has an isolated region
- **Zero-Initialization**: Regions are cleared before writing to prevent data leakage
- **Error Handling**: Operations return success/failure status for robust error handling

### Practical Example

When you modify permissions, the following conceptual flow occurs:

```mermaid
flowchart LR
    Start([fim-perms add network]) --> Parse

    subgraph Parse["Command Processing"]
        direction TB
        P1["Parse 'network' argument"]
        P2["Map to permission bit"]
        P3["Identify target region"]

        P1 --> P2
        P2 --> P3
    end

    Parse --> Read

    subgraph Read["Read Current State"]
        direction TB
        R1["Open binary file"]
        R2["Read permissions region"]
        R3["Parse current bitfield"]

        R1 --> R2
        R2 --> R3
    end

    Read --> Update

    subgraph Update["Update Configuration"]
        direction TB
        U1["Set network bit"]
        U2["Preserve other bits"]
        U3["Create new bitfield"]

        U1 --> U2
        U2 --> U3
    end

    Update --> WriteBack

    subgraph WriteBack["Persist Changes"]
        direction TB
        W1["Clear permissions region"]
        W2["Write updated bitfield"]
        W3["Close binary file"]

        W1 --> W2
        W2 --> W3
    end

    WriteBack --> Effect

    subgraph Effect["Next Execution"]
        direction TB
        E1["FlatImage boots"]
        E2["Reads permissions"]
        E3["Network access enabled"]

        E1 --> E2
        E2 --> E3
    end

    style Parse fill:#E3F2FD
    style Read fill:#FFF3E0
    style Update fill:#E8F5E9
    style WriteBack fill:#FFE4B5
    style Effect fill:#F3E5F5
    style Start fill:#90EE90
```

## Advantages of Reserved Space

**Post-Build Reconfiguration**

- Modify settings without rebuilding the binary
- Changes take effect on next execution
- No recompilation needed

**Portability**

- Configuration embedded in the binary
- No external config files required
- Single file contains complete application

**Atomic Updates**

- Each configuration type isolated in its own region
- Changes to one setting don't affect others
- Safe concurrent reads

## Limitations

**Fixed Size Constraints**

- Each configuration type has a maximum size
- Operations fail if data exceeds limits
- Trade-off between flexibility and binary size

**Binary Modification Required**

- Every change modifies the binary file
- Requires write permissions
- Not ideal for read-only filesystems (requires copy)