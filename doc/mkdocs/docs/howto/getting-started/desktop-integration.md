---
tags:
  - howto
  - getting-started
  - desktop
---

# Desktop Integration

Make your FlatImage applications appear in desktop menus with icons.

## Quick Setup

### 1. Create Configuration File

Create `desktop.json`:

```json
{
  "name": "MyApp",
  "icon": "./icon.png",
  "categories": ["Network", "WebBrowser"]
}
```

The `integrations` field is optional and lists which on-disk integrations are active, e.g., `"integrations": ["ENTRY", "MIMETYPE", "ICON"]`. Once a manifest has been set, you can adjust this set later with `fim-desktop integrations set` (it requires an existing manifest to modify).

**Fields:**

- `name` - Application name shown in menus
- `icon` - Path or URL to icon file (JPG, PNG, or SVG)
- `categories` - Desktop menu categories
- `integrations` - Which integrations are active on disk

### 2. Apply Configuration

```bash
./app.flatimage fim-desktop manifest set ./desktop.json
```

This stores the JSON in the manifest slot and the icon bytes in the icon slot.

### 3. Activate Integrations

```bash
./app.flatimage fim-desktop integrations set entry mimetype icon
```

Done! On the next launch the artifacts appear in `$XDG_DATA_HOME` and your application shows up in desktop menus.

## Common Categories

Choose appropriate categories for your application:

**Web Browsers:**
```json
"categories": ["Network", "WebBrowser"]
```

**Games:**
```json
"categories": ["Game"]
```

**Media Players:**
```json
"categories": ["AudioVideo", "Player"]
```

**Development Tools:**
```json
"categories": ["Development"]
```

**Graphics Applications:**
```json
"categories": ["Graphics", "2DGraphics"]
```

**Office Applications:**
```json
"categories": ["Office"]
```

See [valid categories](https://specifications.freedesktop.org/menu-spec/latest/category-registry.html) for complete list.

## Integration Options

Replace the active set:

```bash
# Activate only menu entry and icon
./app.flatimage fim-desktop integrations set entry icon

# Activate all three
./app.flatimage fim-desktop integrations set entry mimetype icon

# Deactivate all
./app.flatimage fim-desktop integrations clear
```

An item dropped from the set has its files taken off the desktop as the command runs. An item named by the set has its files installed on the next launch.

## Complete Example

Create a Firefox launcher with desktop integration:

```bash
# Download and setup
wget -O alpine.flatimage {{ FLATIMAGE_RELEASE_URL }}/core-x86_64.flatimage
chmod +x alpine.flatimage

# Initialize root and install Firefox
./alpine.flatimage fim-root builder --from alpine:v3.21 install firefox
./alpine.flatimage fim-perms set wayland xorg audio network gpu

# Set boot command
./alpine.flatimage fim-boot set firefox

# Create desktop configuration
cat > desktop.json << 'EOF'
{
  "name": "Firefox for Work",
  "icon": "https://upload.wikimedia.org/wikipedia/commons/a/a0/Firefox_logo%2C_2019.svg",
  "categories": ["Network", "WebBrowser"]
}
EOF

# Apply desktop integration
./alpine.flatimage fim-desktop manifest set ./desktop.json
./alpine.flatimage fim-desktop integrations set entry mimetype icon

# Commit changes
./alpine.flatimage fim-layer overlay save

# Rename
mv alpine.flatimage firefox.flatimage
```

Now Firefox appears in your application menu!

## Verify Integration

Inspect the stored data:

```bash
# Stored manifest JSON
./firefox.flatimage fim-desktop manifest show

# Active integrations
./firefox.flatimage fim-desktop integrations show

# Stored entry override (empty by default — generated at boot from manifest.name)
./firefox.flatimage fim-desktop entry show

# Stored mimetype XML override (empty by default)
./firefox.flatimage fim-desktop mimetype show

# Export the stored icon (binary stream → file)
./firefox.flatimage fim-desktop icon show > exported-icon.png
```

## Custom Overrides

Replace any auto-generated artifact with your own bytes:

```bash
# Custom .desktop file
./firefox.flatimage fim-desktop entry set ./my-custom.desktop

# Custom MIME XML
./firefox.flatimage fim-desktop mimetype set ./my-custom.xml

# Replace the icon
./firefox.flatimage fim-desktop icon set ./new-icon.png
```

The override slot is read at every boot; while non-empty, its content is written verbatim to disk. To revert to the auto-generated default, clear the slot:

```bash
./firefox.flatimage fim-desktop entry clear
./firefox.flatimage fim-desktop mimetype clear
```

## Remove Integration

Empty the set. The menu entry, the MIME package and the icons are off the desktop when the command returns:

```bash
./firefox.flatimage fim-desktop integrations clear
```

## Where Files Are Created

Desktop integration creates files in `~/.local/share/`:

- `applications/flatimage-MyApp.desktop` - Menu entry
- `mime/packages/flatimage-MyApp.xml` - MIME types
- `icons/hicolor/*/apps/flatimage_MyApp.*` - Application icons
- `icons/hicolor/*/mimetypes/application-flatimage_MyApp.*` - File type icons

## Learn More

See [fim-desktop](../../reference/cmd/desktop.md) for complete documentation including:

- All five sub-nouns and their `set/show/clear` verbs
- The override-vs-generated content model for entry / mimetype
- Boot-time reconciliation rules
