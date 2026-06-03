---
tags:
  - cli
  - architecture
---

# CLI Design

This page explores the design of FlatImage's CLI. The interface is built on two operation vocabularies:

- **Collection** — an unordered set of items.
- **Item** — a single configurable resource.

Each vocabulary defines a small set of verbs with crisp, non-overlapping meanings. Most `fim-*` commands map directly to one of these grammars; some group their surface under **sub-commands** (nouns naming the target a verb operates on); a handful that don't fit the family patterns are documented as **ad-hoc** with their own verb sets.

The sections below cover the operation vocabulary in detail, the argument placeholder conventions, the dispatch model, the design principles (drawn from POSIX, GNU, and clig.dev), and a per-command grammar map.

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

### Sub-commands

Some commands take a sub-command — a noun that names the target (item, resource, object) the verb operates on. Each sub-command has its own grammar:

- **`fim-desktop`** — five Item sub-commands (`manifest`, `integrations`, `entry`, `mimetype`, `icon`).
- **`fim-layer`** — one Item sub-command (`overlay`) and one Collection sub-command (`stack`).

### Ad-hoc commands

A handful of commands manage domain-specific operations that don't fit the families above. Each defines its own verbs: **`fim-instance`**, **`fim-help`**, **`fim-exec`**, **`fim-root`**, **`fim-version`**.

Ad-hoc does not mean inconsistent. Each command reuses the family vocabulary wherever applicable: `fim-layer stack list` and the collection-grammar `list` do the same thing — print the current collection, one item per line.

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
    | `fim-version` | Ad-hoc | `--format=<plain\|short\|json>` |
    | `fim-desktop manifest` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-desktop integrations` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-desktop entry` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-desktop mimetype` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-desktop icon` | Item (sub-command) | `set` / `show` / `clear` |
    | `fim-layer overlay` | Item (sub-command) | `save` |
    | `fim-layer stack` | Collection (sub-command) | `add` / `list` |
    | `fim-instance` | Ad-hoc | `exec` |
    | `fim-help` | Ad-hoc | `<topic>` |
    | `fim-exec` | Ad-hoc (with flags) | `[--uid <u>] [--gid <g>] <program> [args...]` |
    | `fim-root system` | Ad-hoc (in-process) | `list` / `use <id>` / `show` |
    | `fim-root builder` | Ad-hoc (passthrough to flatroot) | `install` / `search` / `query` / `remote` / `release` |

Per-command details — argument shapes, examples, edge cases — are in their respective sections below and on the per-command pages under **Commands** in the navigation.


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

??? info "Output language"

    **Abstract syntax**

    ```
    Tree   ::= Object | Array | Leaf
    Object ::= { (Key, Tree)* }       (* keys unique within an Object *)
    Array  ::= ( Tree )*
    Leaf   ::= UTF-8, no '\n'
    Key    ::= UTF-8, no '.', no '='
    ```

    Traversal: pre-order DFS. Object members in lexicographic key order; Array members in index order.

    **Plain encoding (default)**

    ```
    plain     ::= leaf*
    leaf      ::= path '=' value '\n'
    path      ::= component ( '.' component )*
    component ::= Key | Index             (* Key: see Abstract syntax *)
    Index     ::= '0' | [1-9] [0-9]*
    value     ::= UTF-8, no '\n'
    ```

    **JSON encoding (`--format=json`)**

    [RFC 8259](https://datatracker.ietf.org/doc/html/rfc8259), with:

    - 2-space indent (`nlohmann::json::dump(2)`).
    - Object members in lexicographic key order; Array members in index order.
    - Every Leaf rendered as a JSON string.
    - Trailing `\n`.

    **Empty Tree**

    | `--format` | Output       |
    |------------|--------------|
    | plain      | (zero bytes) |
    | json       | `{}\n`       |

    **Example**

    ```text
    bind.0.src=/etc/resolv.conf
    bind.0.type=ro
    ```

    ```json
    {
      "bind": [
        { "src": "/etc/resolv.conf", "type": "ro" }
      ]
    }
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

    2. **The plain format is dotted `KEY=VALUE`.** One record per line, hierarchical paths separated by `.`, a single `=` separating key from value. Bijective with JSON; round-trips losslessly. Models the convention used by `sysctl -a`, `git config --list`, `/etc/os-release`, and Java `.properties` files.

    3. **Composes with bare POSIX tooling without external parsers.** `grep '^prefix\.'` filters a section, `cut -d= -f2-` extracts a value, `eval` sources trusted output as shell variables.

??? info "Verb output contracts"

    Output behavior is fixed per grammar verb, independent of which command uses it.

    1. **Mutating verbs are silent on success.** `add`, `del`, `set`, `clear`, `use` emit nothing on stdout; only stderr on error.

    2. **Reading verbs emit data on stdout.** `list`, `show`, `info` produce dotted `KEY=VALUE` by default; respect `--format`.

    3. **Mixed verbs keep stdout silent and pass child-process progress through stderr.** `fetch` and `save` cede progress lines to subprocesses (wget, mkdwarfs); their own stdout stays empty.

    4. **Passthrough verbs cede stdout entirely to a child.** `install`, `fim-exec`, `fim-instance exec`, and bare invocation forward the child process's stdout and stderr unchanged.

    5. **Empty containers emit no lines.** A `list` whose collection is empty produces 0 bytes on stdout. Exit code conveys success; absence of output conveys emptiness.

??? info "Format flag"

    1. **`--format` is family-level — documented once, applied to every read verb (`list`, `show`, `info`).**

    2. **Values: `plain`, `json`, `short`.** `plain` (default) is dotted `KEY=VALUE`. `json` is pretty-printed JSON with 2-space indent. `short` is the most condensed form a command can produce — still in dotted `KEY=VALUE` shape (never a bare value, since that would break the project's output convention). For most commands `short` is identical to `plain`; for `fim-version` it emits only `version.tag=<semver>` and so matches the default flag-absent behavior.

    3. **Mutating and passthrough verbs reject `--format`.** A silent verb has no encoding; a passthrough verb's encoding is the child's.

## Dispatch model

A FlatImage binary is the application binary. Running `./app.flatimage` launches the configured boot command — `bash` by default, or whatever was set with `fim-boot set <cmd>`. Any argument vector that does not begin with `fim-` is forwarded to the application unchanged. Subcommand parsing is gated on the `fim-` prefix in `argv[1]`.

```bash
# No fim- prefix → boot command runs, --foo is the application's flag
./app.flatimage --foo bar

# fim-* → FlatImage's own admin verbs
./app.flatimage fim-perms add home network
./app.flatimage fim-boot set firefox
```

This is why FlatImage has **no global flag layer**. A binary that doubles as the application launcher cannot reserve `--help`, `--version`, or any other top-level flag for itself — those argv slots belong to the bundled application.

## Per-command design

### Configuring permissions

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-perms` controls which host resources the container can access. The default is none — every permission is opt-in.

It uses the **collection grammar** in full. Permission names are a closed enum (`audio`, `dbus_system`, `dbus_user`, `dev`, `gpu`, `home`, `input`, `media`, `network`, `optical`, `shm`, `udev`, `usb`, `wayland`, `xorg`) plus the special value `all`.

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

It uses the **collection grammar** in full. `add` and `set` take `KEY=VALUE` strings; `del` takes bare keys (the value isn't needed to identify what to remove).

```bash
fim-env add APP_NAME=hello HOME=/home/my-app
fim-env set LANG=C.UTF-8             # replace the whole set
fim-env del APP_NAME HOME
fim-env list
fim-env clear
```

### Configuring namespace isolation

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-unshare` selects which Linux namespaces are unshared from the host. Each option maps to a `bwrap --unshare-*` flag.

It uses the **collection grammar** in full. Options are a closed enum (`user`, `ipc`, `pid`, `net`, `uts`, `cgroup`) plus the special value `all`.

```bash
fim-unshare add ipc pid net
fim-unshare set user ipc             # replace
fim-unshare del net
fim-unshare list
fim-unshare clear
```

The `all` option enables every unshare and cannot be combined with others.

### Binding host paths

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-bind` exposes specific host paths inside the container. Each binding is encoded as a single `<src>:<dst>:<mode>` token, where `<mode>` is `ro`, `rw`, or `dev`.

It uses the **collection grammar** in full. `add` and `set` are both variadic in `<src>:<dst>:<mode>` tokens; `del` identifies entries by index from `fim-bind list` rather than by value.

```bash
fim-bind add /etc/resolv.conf:/etc/resolv.conf:ro
fim-bind add $HOME/Documents:/Documents:rw $PWD:/workspace:rw
fim-bind set /etc/resolv.conf:/etc/resolv.conf:ro $HOME:/home:rw
fim-bind list                        # numbered output
fim-bind del 0
fim-bind clear                       # remove all bindings
```

Source / destination paths containing literal `:` are not supported; this matches the docker convention.

### Configuring the boot command

<span class="md-tag" markdown>:octicons-tag-24: Item</span>

`fim-boot` configures the program that runs when the container is launched without a `fim-*` argv. Defaults to `bash`.

It uses the **Item grammar**. The `set` form takes the command name and any literal arguments to bake into the boot.

```bash
fim-boot set firefox --private-window
fim-boot show
fim-boot clear                       # back to bash
```

### Selecting the overlay backend

<span class="md-tag" markdown>:octicons-tag-24: Item</span>

`fim-overlay` chooses which overlay filesystem stacks the writable layer on top of the read-only layers. The choices are a closed enum: `overlayfs`, `unionfs`, `builtin`.

It uses the **Item grammar**. `clear` reverts to the built-in default (`builtin`), which is the value used when nothing has ever been set.

```bash
fim-overlay set overlayfs
fim-overlay show
fim-overlay clear                    # revert to builtin
```

### Configuring runtime options

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-options` toggles boolean runtime behaviors stored as a single bitfield. The closed enum is `casefold` (case-insensitive path lookup via CIOPFS, useful for Wine / Proton) and `notify` (fire `notify-send` when the container starts), plus the special value `all`.

It uses the **collection grammar** in full.

```bash
fim-options add casefold notify
fim-options set casefold              # replace
fim-options del notify
fim-options list
fim-options clear
```

The `all` option enables every option and cannot be combined with others.

### Configuring host driver capsules

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

`fim-capsule` toggles which host userspace driver stacks (`gpu`, `audio`, plus
the special value `all`) are captured into the sandbox at launch. It uses the
**collection grammar** in full, mirroring `fim-options`.

Each capsule layers on top of the matching `fim-perms` permission — the
permission opens the device/socket, the capsule brings the host's userspace
libraries in behind it — so the two are normally enabled together.

```bash
fim-perms add gpu audio
fim-capsule add gpu audio
fim-capsule set audio                 # replace
fim-capsule del audio
fim-capsule list
fim-capsule clear
```

The `all` capsule enables every capsule and cannot be combined with others.

### Showing version information

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-version` prints version metadata. It replaces what would otherwise be a global `--version` flag (see [Dispatch model](#dispatch-model)).

The default form is a single dotted line — `version.tag=<semver>` — matching the rest of the CLI's KEY=VALUE shape. `--format=short` is a redundant alias for the default (same output byte-for-byte); `--format=plain` and `--format=json` expand the full build metadata plus the bundled-dependency tree.

```bash
fim-version                          # version.tag=v1.4.2
fim-version --format=short           # version.tag=v1.4.2  (identical to default)
fim-version --format=plain           # full tree, dotted KEY=VALUE
fim-version --format=json            # same content as JSON
```

### Showing command help

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-help` prints usage information for a single `fim-*` command. It replaces what would otherwise be a global `--help` flag (see [Dispatch model](#dispatch-model)).

```bash
fim-help                             # list available topics
fim-help bind                        # full usage for fim-bind
```

### Configuring desktop integration

<span class="md-tag" markdown>:octicons-tag-24: Sub-commands</span>

`fim-desktop` manages the application's integration with the host desktop — `.desktop` entries, MIME types, and icons under `$XDG_DATA_HOME`.

It groups five Item sub-commands, each with `set`/`show`/`clear`:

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

Each sub-command's `set` writes its slot, `show` prints back exactly what was stored (raw bytes for `icon`), `clear` empties the slot. There is no `dump` verb — `show` is the single read verb across all sub-commands. Binary content on stdout follows the Unix convention (`cat`, `dd`, `base64`); pipe or redirect for inspection.

`integrations` and the per-item sub-commands (`entry`, `mimetype`, `icon`) are decoupled: `integrations set` declares what's *active on disk*; the per-item sub-commands control what's *stored*. An item can be stored without being active (prepared but off), or active without being explicitly stored — `manifest set <json>` is the convenience that populates every slot from one file (extracting name and categories, fetching the icon if it's a URL, generating default content for `entry`/`mimetype` from the name, and seeding the active list from the JSON's `integrations` field).

On-disk reconciliation happens at container boot: each launch syncs `$XDG_DATA_HOME` to match the current active set, generating files for active items from their stored slots and removing files for items removed from the active set. There is no explicit `clean` verb — disabling an integration and re-launching is enough to remove its on-disk artifact.

### Managing layers

<span class="md-tag" markdown>:octicons-tag-24: Sub-commands</span>

`fim-layer` builds, loads, snapshots, and inspects the compressed DwarFS layers stacked into the container. It groups two sub-commands of different grammar types:

| Sub-command | Grammar | Holds |
|--------------|---------|-------|
| `overlay` | Item | The live runtime state — the writable working layer that accumulates changes during a container session |
| `stack` | Collection | The committed layer stack — the ordered list of read-only layers mounted under the overlay |

#### `fim-layer overlay`

<span class="md-tag" markdown>:octicons-tag-24: Item</span>

The overlay's only verb is `save` — produce a layer artifact from the overlay (or, with `--from`, from any directory) and write it to a destination.

```bash
fim-layer overlay save                                  # live → in-binary stack (default)
fim-layer overlay save --to='$FIM_DIR_LAYERS'           # live → managed layers dir (auto-numbered)
fim-layer overlay save --to=./out.layer                 # live → explicit file
fim-layer overlay save --from=./mydir --to=./out.layer  # explicit dir → explicit file
```

Defaults: `--from` is the live overlay state; `--to` is the FlatImage binary. When `--to` is a directory, `save` writes a new auto-numbered file inside it.

#### `fim-layer stack`

<span class="md-tag" markdown>:octicons-tag-24: Collection</span>

The stack uses the Collection grammar — though the only mutating verb currently exposed is `add`:

```bash
fim-layer stack add ./mylayer.layer    # append an existing layer file to the stack
fim-layer stack list                   # print the stack (layer.stack.<N>.{index,offset,size,path})
```

`del`/`set`/`clear`/`fetch`/`install`/`info` are reserved by the Collection grammar but not currently implemented for the stack.

### Managing instances

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-instance` runs a command inside the running container. One instance runs per data
directory, so it takes no identifier — it targets the instance bound to the invoking
data directory (use a separate `FIM_DIR_DATA` to address a different instance).

Ad-hoc verbs:

| Verb | Effect |
|------|--------|
| `exec <args...>` | Run `<args...>` inside the running instance |

```bash
fim-instance exec echo hello world
```

### Executing programs in the container

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-exec` runs an arbitrary program inside the running container. It is the **only command with native flags** in FlatImage's CLI: `--uid` and `--gid` configure how the program runs (these are FlatImage's own configuration of `fim-exec`, not the program's).

```bash
fim-exec firefox
fim-exec --uid 0 --gid 0 id
fim-exec --uid 1000 -- ls -la
```

`--` ends FlatImage's flag parsing; everything after it reaches the program untouched, even if it begins with a dash. This is the POSIX guideline 10 form, and it matters here precisely because the program is arbitrary.

### Managing root systems

<span class="md-tag" markdown>:octicons-tag-24: Ad-hoc</span>

`fim-root` has two top-level subcommands. `fim-root builder <args...>` is a **passthrough to flatroot** — the parser forwards every argument verbatim (the flatroot CLI defines the verbs `install`, `search`, `query`, `remote`, `release` and the global flags `--from`, `--arch`, `--http-retries`). `fim-root system <list|use|show>` runs in-process and manages the roots already installed in the binary.

```bash
fim-root builder --from debian:bookworm install bash firefox
fim-root builder --from arch:rolling search 'firefox*'
fim-root system use arch-rolling
```

`fim-root system` (`list`, `use <id>`, `show`) is the in-process side — it operates only on roots already installed and never invokes flatroot.

For the full grammar of the passthrough flags and verbs, see the [flatroot CLI design](https://flatroot.github.io/docs/architecture/cli/).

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

## Configuring via environment

FlatImage's environment variables fall into two clearly separated groups: **inputs** the user sets to influence FlatImage's behavior, and **outputs** FlatImage sets so processes inside the container or its child daemons can locate themselves.

For inputs that have an equivalent admin command (e.g. `FIM_OVERLAY` ↔ `fim-overlay set`), **the environment variable wins for the current invocation**. The admin command writes a persistent value to reserved space; the env var is a per-invocation override that bypasses it. This is the inverse of clig.dev rule 10 ("flags > env"), and intentionally so: in FlatImage the persistent admin setting is the *default*, and the per-invocation env var is the *override*.

### Inputs — set by the user, read by FlatImage

| Variable | Role | Default |
|----------|------|---------|
| `FIM_DIR_DATA` | Override the host data directory (where layers, instances, and runtime state are stored) | `<dir-of-binary>/.<binary-name>.data` |
| `FIM_OVERLAY` | Override the overlay backend for this invocation. Values: `overlayfs`, `unionfs`, `builtin` | Whatever was set with `fim-overlay set` |
| `FIM_OPTIONS` | Override the active options set for this invocation (colon-separated, e.g. `casefold:notify`). Empty string is an explicit empty set | Whatever was set with `fim-options` |
| `FIM_LAYERS` | Colon-separated paths (files and/or directories) added on top of the built-in stack; directories are scanned for layer files, files are mounted directly | empty |
| `FIM_COMPRESSION_LEVEL` | DwarFS compression level used when committing layers (clamped to 0–9) | `7` |
| `FIM_INSTANCE_TIMEOUT` | Seconds to wait for another instance sharing the data directory to exit before refusing to launch | `60` |
| `FIM_DEBUG` | Set to `1` to enable verbose diagnostic output on stderr | unset |
| `FIM_MAIN_OFFSET` | Diagnostic aid: when set, FlatImage prints the byte offset of the embedded data section and exits without running | unset |

### Outputs — set by FlatImage, visible inside the container

These variables are exported into the container's environment so the bundled application and its tooling can locate themselves and the surrounding FlatImage. Variables that also appear in the inputs table (notably `FIM_DIR_DATA`) round-trip with their resolved value.

| Variable | Meaning |
|----------|---------|
| `FIM_VERSION` | FlatImage version (semver) |
| `FIM_COMMIT` | Build commit hash |
| `FIM_TIMESTAMP` | Build timestamp |
| `FIM_BIN_SELF` | Absolute path to the running FlatImage binary on the host |
| `FIM_OFFSET` | Byte offset of the embedded data section inside the binary |
| `FIM_PID` | PID of the FlatImage parent process |
| `FIM_ROOT_ACTIVE` | Name of the currently active root system (e.g. `debian-bookworm`) |
| `FIM_DIR_SELF` | Directory containing the FlatImage binary |
| `FIM_DIR_GLOBAL` | Per-host shared FlatImage runtime root (under `/tmp/fim`) |
| `FIM_DIR_APP` | Per-application data directory |
| `FIM_DIR_APP_BIN`, `FIM_DIR_APP_SBIN` | Application bin / sbin extracted from layers |
| `FIM_DIR_INSTANCE` | Per-PID instance runtime state |
| `FIM_DIR_LAYERS` | Directory containing committed layer files |
| `FIM_DIR_DATA` | Resolved host data directory (matches the `FIM_DIR_DATA` input or its default) |
| `FIM_DIR_RUNTIME`, `FIM_DIR_RUNTIME_HOST` | Runtime FIFO and socket directories (guest-side and host-side) |

Internal IPC variables consumed by the portal daemon and dispatcher (e.g. `FIM_DAEMON_CFG`, `FIM_DISPATCHER_CFG`, `FIM_DAEMON_LOG`) are implementation detail and not part of the public surface — do not depend on them.

## Strictness — trailing arguments and unknown flags

Every FlatImage command rejects what it does not understand:

- **Unknown subcommand verbs** are rejected with the list of accepted verbs.
- **Unknown flags** (in `fim-exec`) are rejected by name.
- **Trailing arguments** beyond what a verb accepts are rejected with the offending tokens echoed back.

```text
$ fim-bind add /a:/b
Error: Invalid binding '/a:/b' — expected <src>:<dst>:<mode>
```

This is deliberate. Silently swallowing extra tokens would mask user typos and lock the CLI out of using those token positions in future versions. Strict input is the only way to keep changes additive (rule 14): if today's command rejects unknown verbs and flags, tomorrow's release can introduce new ones without breaking anyone who was relying on them being silently ignored.

## Per-subcommand reference

Each `fim-*` command has its own page under **Commands** in the navigation. Those pages are the authoritative reference for arguments, examples, and edge cases of each individual command. This page covers the design rules; the per-command pages cover the surface.
