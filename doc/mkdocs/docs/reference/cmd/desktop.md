---
tags:
  - reference
  - desktop
---

# Desktop Integration

## What is it?

Desktop integration allows FlatImage applications to behave like native desktop applications by adding:

- **Menu entries** - Application appears in your desktop's start menu/application launcher
- **Application icons** - Custom icon displayed in menus and file managers
- **MIME type associations** - File manager shows FlatImage-specific file types with custom icons
- **File associations** - Double-click to open files with your FlatImage application

**Use Cases:**

- Making portable applications feel native to the desktop environment
- Creating professional application distributions
- Allowing users to launch applications from GUI menus instead of terminal
- Associating file types with your packaged application
- Improving discoverability of installed FlatImage applications

## Command Shape

`fim-desktop` exposes five sub-nouns, each using the singleton grammar (`set` / `show` / `clear`):

| Sub-noun | What it stores | Slot is populated by |
|---|---|---|
| `manifest` | JSON config (`name`, `categories`, `integrations` field) | `manifest set <json-file>` |
| `integrations` | The active set, stored as a field inside the manifest JSON | `integrations set <items...>` (or by `manifest set`) |
| `entry` | `.desktop` file body — **user override**, empty by default | `entry set <path>` |
| `mimetype` | MIME type XML body — **user override**, empty by default | `mimetype set <path>` |
| `icon` | Icon image bytes (PNG, JPG, or SVG) | `icon set <path>` (or by `manifest set`) |

`entry` and `mimetype` slots are *optional overrides*: when populated, their content is written verbatim to disk; when empty, the corresponding artifact is generated from the manifest's `name` field at boot time.

## How to Use

You can use `./app.flatimage fim-help desktop` to get the full usage details:

```txt
fim-desktop : Configure the desktop integration
Usage: fim-desktop manifest <set> <json-file>
  <manifest> : Manage the JSON config (name, icon, categories, integrations)
  <set> : Load metadata from a JSON file (also extracts icon to icon slot)
  <json-file> : Path to the JSON file
Usage: fim-desktop manifest <show|clear>
  <show> : Print the stored JSON
  <clear> : Wipe the stored JSON
Usage: fim-desktop integrations <set> <items...>
  <integrations> : Manage which integrations are active on disk
  <set> : Replace the active set
  <items...> : One or more of: entry, mimetype, icon
Usage: fim-desktop integrations <show|clear>
  <show> : Print the currently active items
  <clear> : Empty the active set
Usage: fim-desktop entry <set> <.desktop-file>
  <entry> : Manage the .desktop file content (override; empty = use generated default)
  <set> : Replace the stored .desktop content
  <.desktop-file> : Path to a .desktop file
Usage: fim-desktop entry <show|clear>
Usage: fim-desktop mimetype <set> <xml-file>
  <mimetype> : Manage the MIME type XML content (override; empty = use generated default)
  <set> : Replace the stored MIME XML
  <xml-file> : Path to an XML file
Usage: fim-desktop mimetype <show|clear>
Usage: fim-desktop icon <set> <png|svg|jpg-file>
  <icon> : Manage the icon image bytes
  <set> : Replace the stored icon (PNG, JPG, or SVG)
  <png|svg|jpg-file> : Path to a PNG, JPG, or SVG file
Usage: fim-desktop icon <show|clear>
  <show> : Print the stored icon bytes to stdout (binary)
  <clear> : Wipe the stored icon
```

### Setting up via JSON (`manifest set`)

#### Step 1: Create the configuration file

Create a JSON file describing your desktop integration:

**Using a remote icon** (downloaded during `manifest set`):

```json
{
  "name": "MyApp",
  "icon": "https://upload.wikimedia.org/wikipedia/commons/a/a0/Firefox_logo%2C_2019.svg",
  "categories": ["System", "Audio"],
  "integrations": ["ENTRY", "MIMETYPE", "ICON"]
}
```

**Using a local icon** (read directly from disk):

```json
{
  "name": "MyApp",
  "icon": "./my_app.png",
  "categories": ["System", "Audio"],
  "integrations": ["ENTRY", "MIMETYPE", "ICON"]
}
```

**Configuration fields:**

- **name** - Application name (shown in menus and file managers)
- **icon** - Path or URL to icon file (PNG, JPG, or SVG)
- **categories** - Desktop menu categories (see [valid categories](https://specifications.freedesktop.org/menu-spec/latest/category-registry.html))
- **integrations** - Which integrations are active on disk (`ENTRY`, `MIMETYPE`, `ICON`)

**Common category combinations:**

- **Development tools**: `["Development"]`
- **Graphics applications**: `["Graphics", "2DGraphics"]`
- **Audio applications**: `["Audio", "AudioVideo"]`
- **Video applications**: `["Video", "AudioVideo"]`
- **Internet browsers**: `["Network", "WebBrowser"]`
- **Games**: `["Game"]`
- **Office applications**: `["Office"]`
- **System utilities**: `["System", "Utility"]`

#### Step 2: Apply the manifest

```bash
./app.flatimage fim-desktop manifest set ./desktop.json
```

`manifest set` does two things in one shot:

1. Stores the JSON (minus the `icon` path field) in the **manifest slot**.
2. Reads the icon bytes (downloading them if `icon` is a URL) and stores them in the **icon slot**.

The `entry` and `mimetype` slots are *not* touched — they remain empty, and `integrate()` will fall back to generating their content from the manifest's `name` at boot time.

#### Step 3: Inspect

```bash
# Print the stored JSON
./app.flatimage fim-desktop manifest show

# Print the active set
./app.flatimage fim-desktop integrations show

# Inspect the icon (binary stream → file)
./app.flatimage fim-desktop icon show > /tmp/icon.png
```

#### Step 4: Wipe

```bash
./app.flatimage fim-desktop manifest clear
```

This empties only the manifest slot. The icon, entry, and mimetype slots are untouched (use their own `clear` verbs to wipe them).

### Enabling / disabling individual integrations

The active set lives inside the manifest JSON. Adjust it without re-running `manifest set`:

```bash
# Activate three items
./app.flatimage fim-desktop integrations set entry mimetype icon

# Activate just one
./app.flatimage fim-desktop integrations set entry

# List currently active
./app.flatimage fim-desktop integrations show

# Deactivate all (replaces the legacy 'enable none')
./app.flatimage fim-desktop integrations clear
```

On the next launch, `integrate()` reconciles `$XDG_DATA_HOME` against this set: items in the set get their on-disk artifacts written; items removed from the set get their on-disk artifacts removed. There is no explicit `clean` verb — reconciliation is automatic.

### Overriding individual artifacts

The `entry`, `mimetype`, and `icon` sub-nouns let you replace the auto-generated content with your own bytes. Each follows the same `set` / `show` / `clear` shape.

#### Custom `.desktop` file

```bash
# Replace the generated entry with your own
./app.flatimage fim-desktop entry set ./my-custom.desktop

# Inspect the stored override
./app.flatimage fim-desktop entry show

# Wipe the override (boot-time generator takes over again)
./app.flatimage fim-desktop entry clear
```

While the entry slot is non-empty, its content is written verbatim to `$XDG_DATA_HOME/applications/flatimage-<name>.desktop` on every boot. While empty, `integrate()` generates a default entry from the manifest's `name`.

#### Custom MIME XML

Same shape:

```bash
./app.flatimage fim-desktop mimetype set ./my-custom.xml
./app.flatimage fim-desktop mimetype show
./app.flatimage fim-desktop mimetype clear
```

#### Replacing the icon

```bash
./app.flatimage fim-desktop icon set ./new-icon.png
./app.flatimage fim-desktop icon show > /tmp/snapshot.png
./app.flatimage fim-desktop icon clear
```

`icon show` writes raw bytes to stdout — redirect to a file to inspect. Unlike entry/mimetype, the icon slot is **required**: when `ICON` is in the active set but the slot is empty, the boot-time integrator logs a warning and skips icon installation.

### Integration file locations

Desktop integration writes files into standard XDG locations:

**Base directory:**

- `$XDG_DATA_HOME` (defaults to `~/.local/share` if undefined)

**Desktop entry:**

- `$XDG_DATA_HOME/applications/flatimage-<name>.desktop`

**MIME type definitions:**

- `$XDG_DATA_HOME/mime/packages/flatimage-<name>.xml` (application-specific)
- `$XDG_DATA_HOME/mime/packages/flatimage.xml` (generic FlatImage type, written when `MIMETYPE` is active)

**Application icons (SVG):**

- `$XDG_DATA_HOME/icons/hicolor/scalable/apps/flatimage_<name>.svg`
- `$XDG_DATA_HOME/icons/hicolor/scalable/mimetypes/application-flatimage_<name>.svg`

**Application icons (PNG):**

- `$XDG_DATA_HOME/icons/hicolor/<size>/apps/flatimage_<name>.png`
- `$XDG_DATA_HOME/icons/hicolor/<size>/mimetypes/application-flatimage_<name>.png`

Where `<size>` = 16, 22, 24, 32, 48, 64, 96, 128, 256.

## How it Works

### Storage model

Four slots live in the FlatImage binary's reserved space:

| Slot | Type | Required for the integration to fire |
|---|---|---|
| manifest | JSON string (UTF-8) | yes — provides `name`, `categories`, and the active set |
| icon | byte buffer + 4-char extension | only if `ICON` is in the active set |
| entry | `.desktop` body (UTF-8) | optional override |
| mimetype | MIME XML body (UTF-8) | optional override |

The active set is a field inside the manifest JSON, not a separate slot. `integrations set/show/clear` deserialize the manifest, mutate the field, and re-serialize.

### Boot-time reconciliation

On every launch, `integrate()` runs against the active set. For each `IntegrationItem` in `{ENTRY, MIMETYPE, ICON}`:

- **If the item is active**:
  - For `ENTRY` and `MIMETYPE`: read the corresponding override slot. If non-empty, write the slot content directly to the on-disk path. If empty, generate the default body from the manifest's `name` and write that.
  - For `ICON`: read the icon slot. If empty, log a warning and skip (no fallback). Otherwise install the bytes at the appropriate hicolor paths (PNG: scaled to 16/22/24/32/48/64/96/128/256; SVG: copied as scalable).
- **If the item is not active**: remove the corresponding on-disk file if present. For `MIMETYPE`, also call `update-mime-database` after removal so the desktop environment's MIME cache reflects the change.

This means there is no explicit "clean" verb — clearing the active set (`integrations clear` or `integrations set` without the relevant item) removes the on-disk artifacts on the next boot.

### Auto-update of the binary path

The desktop entry's `Exec=` field embeds the absolute path to the FlatImage binary. When the binary is moved or renamed, the next boot regenerates the entry (and the MIME glob pattern) automatically — `is_update_mime_database()` detects the filename change and forces a rewrite + cache refresh.

### Specifications

- [Desktop Entry Specification](https://specifications.freedesktop.org/desktop-entry-spec/latest/)
- [Shared MIME Info Specification](https://specifications.freedesktop.org/shared-mime-info-spec/latest/)
- [Icon Theme Specification](https://specifications.freedesktop.org/icon-theme-spec/latest/) — hicolor base theme
