---
tags:
  - cli
  - architecture
---

# CLI Design

This page explores the design of FlatImage's CLI. The interface is built on two operation vocabularies:

- **Collection** — an unordered set of items.
- **Item** — a single configurable resource.

Each vocabulary defines a small set of verbs with non-overlapping meanings. Most `fim-*` commands map directly to one of these grammars. The sections below cover the operation vocabulary in detail, the argument placeholder conventions, the dispatch model, the design principles (drawn from POSIX, GNU, and clig.dev), and a per-command grammar map.

## Operation vocabulary

The verbs used across all grammars have crisp, non-overlapping meanings. Verbs are grouped by what they operate on: a **collection** (an unordered set of items) or an **item** (a single configurable resource).

??? info "Item types"

    | Type | Meaning |
    |------|---------|
    | `File` | A regular file on disk |
    | `Directory` | A directory on disk |
    | `String` | A UTF-8 string |

??? info "Collection operations"

    | Verb | Meaning |
    |------|---------|
    | `add <items...>` | Append one or more items to the collection |
    | `del <items...>` | Delete one or more items from the collection |
    | `set <items...>` | Replace the entire collection with the given items |
    | `fetch [<ids...>]` | Retrieve items from a remote source into the collection (specific ids, or all if none given) |
    | `install <ids...>` | Extract and configure one or more items by id into their context |
    | `list` | Enumerate the items in the collection |
    | `clear` | Empty the collection |
    | `use <id>` | Pick one member of the collection as the active one |
    | `show [<id>]` | Print one item (the active member, or one item by id) |
    | `info <ids...>` | Print metadata for one or more items by id |

??? info "Item operations"

    | Verb | Meaning |
    |------|---------|
    | `set <item>` | Write the item's value (incoming) |
    | `fetch` | Retrieve the item's value from a remote source |
    | `install` | Extract and configure the item's stored value into its context |
    | `show` | Print the item's current value |
    | `info` | Print the item's metadata |
    | `clear` | Reset the item to its default / empty state |
    | `save [--from=<src>] [--to=<dst>]` | Produce or export the item to a destination (outgoing) |

??? info "Verb distinctions"

    - `set` vs `add` / `del` — `set` replaces all contents in one shot; `add` / `del` mutate individual items.
    - `use` vs `set` — `use` doesn't write a new item; it picks one of the *existing* members of a collection as active.
    - `set` vs `fetch` — both write, but differ in source: `set` takes a literal value; `fetch` retrieves it from a remote source.
    - `add` vs `install` — differ in side-effects: `add` only changes membership; `install` extracts and configures the item into its surrounding context.
    - `save` vs `set` — differ in direction: `set` *writes* to the item; `save` *reads from* the item and writes the result to a destination.
    - `show` vs `info` — both read, but differ in detail: `show` prints the item's content; `info` prints its metadata.

??? info "Placeholder roles"

    - `<item>` / `<items...>` — literal values being declared (the contents being stored).
    - `<id>` / `<ids...>` — names the command resolves to find an item (locally cached, remote, or otherwise).

??? info "Command grammar map"

    | Command / sub-command | Grammar | Verbs |
    |--------------------|---------|-------|
    | `fim-perms` | Collection | `add` / `del` / `set` / `list` / `clear` |
    | `fim-env` | Collection | `add` / `del` / `set` / `list` / `clear` |
    | `fim-unshare` | Collection | `add` / `del` / `set` / `list` / `clear` |
    | `fim-bind` | Collection | `add` / `del` / `set` / `list` / `clear` |
    | `fim-options` | Collection | `add` / `del` / `set` / `list` / `clear` |
    | `fim-capsule` | Collection | `add` / `del` / `set` / `list` / `clear` |
    | `fim-boot` | Item | `set` / `show` / `clear` |
    | `fim-overlay` | Item | `set` / `show` / `clear` |
    | `fim-sandbox` | Item | `set` / `show` / `clear` |
    | `fim-version` | Ad-hoc | `--format=<plain\|short\|json>` |
    | `fim-desktop manifest` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-desktop integrations` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-desktop entry` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-desktop mimetype` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-desktop icon` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-layer overlay` | Item (sub-command) | `save` |
    | `fim-layer stack` | Collection (sub-command) | `add` / `list` |
    | `fim-layer mount` | Collection (sub-command) | `set` / `del` / `list` / `clear` |
    | `fim-instance` | Ad-hoc | `exec` |
    | `fim-help` | Ad-hoc | `<topic>` |
    | `fim-exec` | Ad-hoc (with flags) | `[--uid <u>] [--gid <g>] <program> [args...]` |
    | `fim-root system` | Ad-hoc | `list` / `use <id>` / `show` |
    | `fim-root builder` | Ad-hoc | `install` / `search` / `query` / `remote` / `release` / `export` / `analyze` |

## Design principles

The CLI design rules below synthesize established guidance from POSIX, GNU, clig.dev, 12-Factor CLI Apps, and the Heroku style guide. They stand independent of FlatImage's specific choices; the per-section content that follows shows where FlatImage applies each rule and where it deviates.

??? info "Arguments and flags"

    1. **Reject arbitrary prefix abbreviation of long options.**

        > "Don't accept arbitrary abbreviations (locks out future names)."
        > — [clig.dev, "Subcommands"](https://clig.dev)

    2. **Every short option has a long form; short letters reserved for the most-common options.**

        > "Have full-length versions of every short option." ... "Short letters only for most-common flags."
        > — [clig.dev, "Arguments and flags"](https://clig.dev)

    3. **Support bare `-` for stdin/stdout when the operand is a file.**

        > "A `-` operand used alone as an argument following the options shall be interpreted ... as standard input or standard output." (Guideline 12)
        > — [POSIX.1-2017 §12.2](https://pubs.opengroup.org/onlinepubs/9699919799/basedefs/V1_chap12.html)

    4. **Boolean flags use paired `--foo` / `--no-foo` for negation.**

        > "Paired `--foo` / `--no-foo` for negation ... avoids the 'flag day' problem where adding a flag that changes the default breaks existing invocations."
        > — [GNU Coding Standards §4.6](https://www.gnu.org/prep/standards/html_node/Command_002dLine-Interfaces.html)


??? info "Subcommands"

    1. **Resource-verb when a resource has a family of verbs; bare verb when the verb is the action.**

        > "Noun-verb (`docker container create`, `aws s3 cp`, `gh pr list`) scales better to many resources and is preferred by clig.dev."
        > — [clig.dev, "Subcommands"](https://clig.dev)

    2. **No catch-all subcommands.**

        > "Don't have catch-all subcommands (breaks future extensibility)."
        > — [clig.dev, "Subcommands"](https://clig.dev)

    3. **Avoid ambiguous subcommand pairs.**

        > "Avoid ambiguous pairs (don't ship both `update` and `upgrade`)."
        > — [clig.dev, "Subcommands"](https://clig.dev)

??? info "Configuration and precedence"

    1. **Precedence: CLI flags > environment variables > project config > user config > system config.**

        > "Precedence: flags > env > project > user > system."
        > — [clig.dev, "Configuration"](https://clig.dev)

??? info "Interaction and safety"

    1. **Strict input — reject trailing arguments and unknown flags.**

        > "Validate input."
        > — [clig.dev, "Robustness"](https://clig.dev)

    2. **Never require an interactive prompt — always allow flags / args / stdin to bypass.**

        > "Never require a prompt — always allow flags/args/stdin to bypass; if `--no-input` is passed, don't prompt."
        > — [clig.dev, "Interactivity"](https://clig.dev)

## Input/Output Model

The output side of the CLI is parameterized by stream (stdout vs. stderr), format (plain vs. JSON), and verb (mutating vs. reading vs. passthrough). The principles below derive the per-command shapes documented under [Per-command design](#per-command-design).

??? info "Shout"

    Reading verbs emit **Shout** (Shell Output), the workspace-wide output encoding. Every scalar value, however deeply nested, becomes a single line that names its full position and its value:

    ```
    <path>=<value>
    ```

    - `<path>` joins keys with `.`; the **first** `=` on the line separates path from value; the value is verbatim to the end of the line (it may itself contain `=` and `.`).
    - **Keys are structural, never data.** Every key is a label fixed in the program source — a field name, a command noun. Data that would naturally form a key (a name, a hash, a path) is modeled as an Array of records carrying it as an ordinary field, so it lands in a value.
    - Rendering is a pre-order depth-first descent: Object members in lexicographic key order, Array elements in positional order under 0-based canonical integer indices.
    - A leaf value must not contain `\n` or `\r` — one value is always exactly one line.
    - An empty document, an empty Object, and an empty Array emit **zero lines** (no `[]`/`{}` marker); an empty-string leaf emits `<path>=`; a null leaf emits no line.

    **JSON encoding (`--format=json`)** is the structural twin: the same tree rendered per [RFC 8259](https://datatracker.ietf.org/doc/html/rfc8259) with 2-space indent and a trailing `\n`; an empty tree renders its natural empty form (`[]` for a listing, `{}` for a record, `null` for an absent scalar). The projection is **one-way** — the plain form does not encode value types, so JSON is not reconstructible from it in general.

    **The scope is the full command path** (SHOUT §6): every line is prefixed by the command and sub-command tokens that produced it, verbs included — `perms list` emits under `perms.list.…`, `layer stack list` under `layer.stack.list.…`. The encoder is the workspace's shared `shout.rs`, byte-identical with the FlatRoot and FlatCapsule copies, so `fim-perms list` and a delegated `fim-root builder remote list` speak the same dialect.

    **Example**

    ```text
    bind.list.0.src=/etc/resolv.conf
    bind.list.0.type=ro
    ```

    ```json
    [
      { "src": "/etc/resolv.conf", "type": "ro" }
    ]
    ```

??? info "Streams"

    1. **stdout for data, stderr for diagnostics.** Errors, warnings, prompts, and child-process progress all go to stderr; a piped consumer of stdout never sees diagnostic noise.

        > "Send output to `stdout`. Send messaging to `stderr`. Log messages, errors, and so on should all be sent to `stderr`."
        > — [clig.dev, "Output"](https://clig.dev)

    2. **A command's stdout shape is its data contract.** Once published, treat it as an API — additions are backward-compatible, reorderings and deletions are not.

        > "Generally this means additional information is OK, but modifying existing output is problematic."
        > — [Heroku CLI Style Guide](https://devcenter.heroku.com/articles/cli-style-guide)

??? info "Output format"

    1. **Human-readable plain text by default; JSON opt-in.**

        > "Human-readable output is paramount. Humans come first, machines second."
        > — [clig.dev, "Output"](https://clig.dev)

    2. **The plain format is dotted `KEY=VALUE`.** One record per line, hierarchical paths separated by `.`, a single `=` separating key from value. A one-way projection of the same tree the JSON form serialises. Models the convention used by `sysctl -a`, `git config --list`, `/etc/os-release`, and Java `.properties` files.

    3. **Composes with bare POSIX tooling without external parsers.** `grep '^prefix\.'` filters a section, `cut -d= -f2-` extracts a value, `eval` sources trusted output as shell variables.

??? info "Verb output contracts"

    Output behavior is fixed per grammar verb, independent of which command uses it.

    1. **Mutating verbs are silent on success.** `add`, `del`, `set`, `clear`, `use` emit nothing on stdout; only stderr on error.

    2. **A mutating verb that names a missing element fails.** `del` of an index, key, hash, or an unset flag (`fim-perms del`, `fim-unshare del`, `fim-options del`) is an error: the message goes to stderr, the exit code is nonzero, and the stored document is unchanged. A variadic `del` validates every operand before deleting any, so a single miss deletes nothing.

    3. **Reading verbs emit data on stdout.** `list`, `show`, `info` produce dotted `KEY=VALUE` by default; respect `--format`.

    4. **Mixed verbs keep stdout silent and pass child-process progress through stderr.** `fetch` and `save` cede progress lines to subprocesses (wget, mkdwarfs); their own stdout stays empty.

    5. **Passthrough verbs cede stdout entirely to a child.** `install`, `fim-exec`, `fim-instance exec`, and bare invocation forward the child process's stdout and stderr unchanged.

    6. **Empty containers emit no lines.** A `list` whose collection is empty produces 0 bytes on stdout. Exit code conveys success; absence of output conveys emptiness.

??? info "Format flag"

    1. **`--format` is family-level — documented once, applied to every read verb (`list`, `show`, `info`).**

    2. **Values: `plain`, `json`, `short`.** `plain` (default) is dotted `KEY=VALUE`. `json` is pretty-printed JSON with 2-space indent. `short` is the most condensed form a command can produce — still in dotted `KEY=VALUE` shape (never a bare value, since that would break the project's output convention). For most commands `short` is identical to `plain`; for `fim-version` it emits only `version.tag=<semver>` and so matches the default flag-absent behavior.

    3. **Mutating and passthrough verbs reject `--format`.** A silent verb has no encoding; a passthrough verb's encoding is the child's.

## Per-command design

### Configuring permissions

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-perms` controls which host resources the container can access. The default is none — every permission is opt-in.

```bash
fim-perms add home network gpu
fim-perms set wayland audio          # replace the whole set
fim-perms del home
fim-perms list
fim-perms clear
```

The `all` permission expands to every individual permission and cannot be combined with others.

### Setting environment variables

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-env` configures environment variables exported into the container. Each entry is a free-form `KEY=VALUE` pair.

`add` and `set` take `KEY=VALUE` strings; `del` takes bare keys.

```bash
fim-env add APP_NAME=hello HOME=/home/my-app
fim-env del APP_NAME HOME
fim-env set LANG=C.UTF-8             # replace the whole set
fim-env list
fim-env clear
```

### Configuring namespace isolation

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-unshare` selects which Linux namespaces are unshared from the host.

```bash
fim-unshare add ipc pid net
fim-unshare set user ipc
fim-unshare del net
fim-unshare list
fim-unshare clear
```

### Binding host paths

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-bind` exposes specific host paths inside the container. Each binding is encoded as a single `<src>:<dst>:<mode>` token, where `<mode>` is `ro`, `rw`, or `dev`.

`add` and `set` are both variadic in `<src>:<dst>:<mode>` tokens; `del` identifies entries by index from `fim-bind list` rather than by value.

```bash
fim-bind add /etc/resolv.conf:/etc/resolv.conf:ro
fim-bind add $HOME/Documents:/Documents:rw $PWD:/workspace:rw
fim-bind set /etc/resolv.conf:/etc/resolv.conf:ro $HOME:/home:rw
fim-bind list                        # numbered output
fim-bind del 0
fim-bind clear                       # remove all bindings
```

Source / destination paths containing literal `:` are not supported;.

### Configuring the boot command

<span class="md-tag" markdown>:octicons-tag-24: Item</span>

`fim-boot` configures the program that runs when the container is launched without a `fim-*` argv. Defaults to `bash`.

The `set` form takes the command name and any literal arguments to bake into the boot.

```bash
fim-boot set firefox --private-window
fim-boot show
fim-boot clear                       # back to bash
```

### Selecting the overlay backend

<span class="md-tag" markdown>:octicons-tag-24: Item</span>

`fim-overlay` chooses which overlay filesystem stacks the writable layer on top of the read-only layers. The choices are a closed enum: `overlayfs`, `unionfs`, `builtin`.

`clear` reverts to the built-in default (`builtin`), which is the value used when nothing has ever been set.

```bash
fim-overlay set overlayfs
fim-overlay show
fim-overlay clear                    # revert to builtin
```

### Selecting the execution mode

<span class="md-tag" markdown>:octicons-tag-24: Item</span>

`fim-sandbox` chooses whether an execution runs the program inside bubblewrap or on the host. The choices are `none` or `bwrap`.

`bwrap` is the default value and `clear` restores it. `none` skips the sandbox entirely: no binds, no namespaces, and the program's `/` is the host's. It therefore needs a host-side filesystem merge, so `builtin` falls back to `unionfs` with a warning. With no layers the merge is skipped and the root stays in the upper directory.

```bash
fim-sandbox set none
fim-sandbox show                     # sandbox.show=none
fim-sandbox clear                    # back to bwrap
```

### Configuring runtime options

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-options` toggles boolean runtime behaviors stored as a single bitfield.

```bash
fim-options add casefold notify
fim-options set casefold              # replace
fim-options del notify
fim-options list
fim-options clear
```

### Configuring host driver capsules

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-capsule` toggles which host userspace driver stacks are captured into the sandbox at launch. Each capsule layers on top of the matching `fim-perms` permission — the permission opens the device/socket, the capsule brings the host's userspace libraries in behind it — so the two are normally enabled together.

```bash
fim-perms add gpu audio
fim-capsule add gpu audio
fim-capsule set audio                 # replace
fim-capsule del audio
fim-capsule list
fim-capsule clear
```

### Showing version information

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-version` prints version metadata, it replaces what would otherwise be a global `--version` flag. The default form is a single dotted line — `version.tag=<semver>` — matching the rest of the Shout format. `--format=short` is a redundant alias for the default; `--format=plain` and `--format=json` expand the full build metadata plus the bundled-dependency tree.

```bash
fim-version                          # version.tag=v1.4.2
fim-version --format=short           # version.tag=v1.4.2  (identical to default)
fim-version --format=plain           # full tree, dotted KEY=VALUE
fim-version --format=json            # same content as JSON
```

### Showing command help

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-help` prints usage information for a single `fim-*` command, it replaces what would otherwise be a global `--help` flag.

```bash
fim-help                             # prints the topic index on stderr, exits non-zero
fim-help bind                        # full usage for fim-bind
```

### Configuring desktop integration

<span class="md-tag" markdown>:octicons-tag-24: Sub-commands</span>

`fim-desktop` manages the application's integration with the host desktop — `.desktop` entries, MIME types, and icons under `$XDG_DATA_HOME`.

| Sub-command | What it holds |
|----------|--------|
| `manifest` | The JSON config (name, icon, categories, integrations field). One JSON sets every slot at once. |
| `integrations` | The active set — a closed-enum subset of `entry`, `mimetype`, `icon`. Controls what's installed on disk. |
| `entry` | The `.desktop` file content. |
| `mimetype` | The MIME type XML. |
| `icon` | The icon image bytes (PNG, JPG, or SVG). |

```bash
# Single-shot setup via JSON — populates every slot
fim-desktop manifest set ./desktop.json
fim-desktop manifest show
fim-desktop manifest clear

# Activate / deactivate items on disk
fim-desktop integrations set entry mimetype icon
fim-desktop integrations show
fim-desktop integrations clear

# Override or inspect individual sub-commands
fim-desktop entry set ./custom.desktop
fim-desktop entry show
fim-desktop entry clear

fim-desktop mimetype set ./custom.xml
fim-desktop icon set ./icon.png
fim-desktop icon show > /tmp/icon.png   # binary; redirect for inspection
```

### Managing layers

<span class="md-tag" markdown>:octicons-tag-24: Sub-commands</span>

`fim-layer` builds, loads, snapshots, and inspects the compressed DwarFS layers stacked into the container. It groups three sub-commands of different grammar types:

| Sub-command | Grammar | Holds |
|--------------|---------|-------|
| `overlay` | Item | The live runtime state — the writable working layer that accumulates changes during a container session |
| `stack` | Collection | The committed layer stack — the ordered list of read-only layers mounted under the overlay |
| `mount` | Collection | The per-layer mountpoints — the container path where an included layer is grafted |

Each layer records a **kind**: `committed` or `included`. The kind, and an included layer's optional **mountpoint**, decide a layer's role at launch — join the overlay at `/`, or graft under the active root at a path. Both travel with the binary in a hash-keyed reserved-space record (see [Reserved Space](reserved-space.md)).

#### `fim-layer overlay`

<span class="md-tag" markdown>:octicons-tag-24: Item</span>

The overlay's only verb is `save` — produce a layer artifact from the overlay (or, with `--from`, from any directory) and write it to a destination.

```bash
fim-layer overlay save                                  # live → in-binary stack (default)
fim-layer overlay save --to=@layers                     # live → managed layers dir (auto-numbered)
fim-layer overlay save --to=./out.layer                 # live → explicit file
fim-layer overlay save --from=./mydir --to=./out.layer  # explicit dir → explicit file
```

Defaults: `--from` is the live overlay state; `--to` is the FlatImage binary. When `--to` is a directory, `save` writes a new auto-numbered file inside it.

#### `fim-layer stack`

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

The stack uses the Collection grammar — though the only mutating verb currently exposed is `add`:

```bash
fim-layer stack add ./mylayer.layer                 # append a layer file (recorded 'included')
fim-layer stack add --mount=/opt/game ./game.layer  # append + graft under the active root at /opt/game
fim-layer stack list                                # print the stack (layer.stack.<N>.{index,hash,offset,size,path,kind,dst})
```

#### `fim-layer mount`

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

The mount sub-command edits per-layer mountpoints without re-adding any layer.

```bash
fim-layer mount set 9f2c… /opt/assets # give the layer with this hash a mountpoint
fim-layer mount list                  # print mounted layers (layer.mount.<N>.{hash,dst})
fim-layer mount del 9f2c…             # drop that layer's mountpoint (it merges into the overlay again)
fim-layer mount clear                  # drop every mountpoint
```

The `set` verb re-points a known `included` layer, or records an external `FIM_LAYERS` layer by hash; it is refused on a `committed` layer.

### Managing instances

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-instance` runs a command inside the running container. One instance runs per data directory and it targets the instance bound to the invoking data directory (use a separate `FIM_DIR_DATA` to address a different instance).

Ad-hoc verbs:

| Verb | Effect |
|------|--------|
| `exec <args...>` | Run `<args...>` inside the running instance |

```bash
fim-instance exec echo hello world
```

### Executing programs in the container

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-exec` launches the container and runs an arbitrary program inside it. It has special flags, `--uid` and `--gid`, to configure the user and group of the sandbox.

```bash
fim-exec firefox
fim-exec --uid 0 --gid 0 id
fim-exec --uid 1000 -- ls -la
```

`--` ends FlatImage's flag parsing; everything after it reaches the program untouched, even if it begins with a dash. This is the POSIX guideline, and it matters here precisely because the program is arbitrary.

### Managing root systems

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-root` has two top-level subcommands. `fim-root builder <args...>` is a **passthrough to flatroot**. The command `fim-root system <list|use|show>` runs in-process and manages the roots already installed in the binary.

```bash
fim-root builder --from debian:bookworm install bash firefox
fim-root builder --from arch:rolling search 'firefox*'
fim-root system use arch-rolling
```

## Multi-value arguments

Lists of items are **always space-separated**. Commas are never used as a separator inside a single argument.

```bash
# Closed-enum lists
fim-perms add home network gpu
fim-unshare add ipc pid net
fim-desktop integrations set entry mimetype icon

# Free-form lists
fim-env add APP_NAME=hello HOME=/home/my-app
fim-env del APP_NAME HOME
fim-instance exec echo hello world
```

A single separator across the entire CLI removes a class of small papercuts: users never have to remember which commands take commas and which take spaces. It also makes shell expansion (`$(cat list.txt)`, `${array[@]}`, brace expansion) work uniformly across every command.

## Strictness — trailing arguments and unknown flags

Every FlatImage command rejects what it does not understand:

- **Unknown subcommand verbs** are rejected with the list of accepted verbs.
- **Unknown flags** (in `fim-exec`) are rejected by name.
- **Trailing arguments** beyond what a verb accepts are rejected with the offending tokens echoed back.

```text
$ fim-bind add /a:/b
Error: The program exited with an error

Caused by:
    0: Could not parse arguments
    1: Invalid binding '/a:/b' — expected <src>:<dst>:<mode>
```

This is deliberate. Silently swallowing extra tokens would mask user typos and lock the CLI out of using those token positions in future versions. Strict input is the only way to keep changes additive (rule 14): if today's command rejects unknown verbs and flags, tomorrow's release can introduce new ones without breaking anyone who was relying on them being silently ignored.