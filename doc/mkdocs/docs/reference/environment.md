---
tags:
  - reference
  - environment
---

# Environment Variables

FlatImage uses environment variables as to override settings, configures behavior, and enable/disable options.

| Variable | Category | Description |
|---|---|---|
| `FIM_BIN_SELF` | Boot input / Published | Path to the original FlatImage binary path. |
| `FIM_DEBUG` | Boot input | When `1`, lets warn/info/debug records through to stderr; only errors print otherwise. |
| `FIM_MAIN_OFFSET` | Boot input | Diagnostic flag: if set to any value, the boot relocator prints the byte offset where the reserved region begins and exits 0. |
| `FIM_DIR_DATA` | Boot input / Published | Override location of the persistent host data directory. |
| `FIM_OVERLAY` | Boot input | Override the overlay backend for this invocation. |
| `FIM_SANDBOX` | Boot input | Override the execution mode for this invocation |
| `FIM_OPTIONS` | Boot input | Colon-separated active options. |
| `FIM_COMPRESSION_LEVEL` | Boot input | DwarFS compression level. |
| `FIM_LAYERS` | Boot input | Colon-separated list of extra layer files or directories. |
| `FIM_ROOT` | Boot input / Published | Name of the selected root system to boot |
| `FIM_INSTANCE_TIMEOUT` | Boot input | Seconds the startup busy-check waits for another instance sharing the data directory to exit. |
| `FLATROOT_CACHE_HOME` | flatroot hand-off | Cache directory handed to flatroot |
| `UID` | Identity | Numeric user ID for the synthetic `/etc/passwd` sandbox user. |
| `GID` | Identity | Numeric group ID for the sandbox user. |
| `USER` | Identity / Published | Username written into `/etc/passwd` and re-exported into the sandbox. |
| `HOME` | Identity / Published | Home directory written into `/etc/passwd` and exported into the sandbox. |
| `SHELL` | Identity / Published | Login shell written into `/etc/passwd` and exported into the sandbox. |
| `PS1` | Identity | Bash prompt template written into the per-instance `bashrc`. |
| `FIM_VERSION` | Published (build metadata) | Semver version baked at build time. |
| `FIM_COMMIT` | Published (build metadata) | Short git commit hash baked at build time. |
| `FIM_TIMESTAMP` | Published (build metadata) | Build timestamp in `YYYYMMDDHHMMSS`. |
| `FIM_PID` | Published (instance identity) | PID of the launching FlatImage process. |
| `FIM_ROOT_ACTIVE` | Published (instance identity) | Root system this instance runs on |
| `FIM_OFFSET` | Published (instance identity) | Byte offset at which the reserved region begins inside the binary. |
| `FIM_DIR_SELF` | Published (directory layout) | Directory holding the binary (`dirname $FIM_BIN_SELF`). |
| `FIM_DIR_GLOBAL` | Published (directory layout) | Shared root for all FlatImage instances on the host. |
| `FIM_DIR_APP` | Published (directory layout) | Per-build application directory. |
| `FIM_DIR_APP_BIN` | Published (directory layout) | Where the embedded tools are extracted. |
| `FIM_DIR_APP_SBIN` | Published (directory layout) | Symlink directory for tools. |
| `FIM_DIR_INSTANCE` | Published (directory layout) | Per-instance directory. |
| `FIM_DIR_RUNTIME` | Published (directory layout) | Runtime working directory. |
| `FIM_DIR_RUNTIME_HOST` | Published (directory layout) | Read-only mount of the host root inside the sandbox. |
| `FIM_DIR_LAYERS` | Published (directory layout) | Managed layers directory automatically mounted on top of the binary's layers. |
| `TERM` | Published (shell) | Set to `xterm` for sandboxed programs that do not have a controlling terminal. |
| `BASHRC_FILE` | Published (shell) | Path to the per-instance `bashrc` the embedded bash sources at startup. |