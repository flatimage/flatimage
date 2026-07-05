---
tags:
  - reference
  - desktop
---

# Desktop Integration

The desktop integration of FlatImage lets a packaged application show up in the system's start menu, have an icon, and carry type information — what a natively installed application gets from a package manager. It is configured with `fim-desktop`, and it covers three items, each switched on and off on its own:

- **`entry`** — the application appears in the start menu, under the categories given to it.
- **`icon`** — one image, drawn beside the application in the menu, and, together with `mimetype`, on the application's file in the file manager.
- **`mimetype`** — the image file gets a type of its own, so the file manager labels it a FlatImage application instead of a plain executable, and draws the application's icon on it.

The configuration is stored inside the FlatImage file, so it travels with the application: copy the file to another machine, run it there, and the same menu entry and icon appear.

For a walkthrough, see [Desktop Integration](../../howto/getting-started/desktop-integration.md).

## Manifest JSON

```json
{
  "name": "MyApp",
  "icon": "./my_app.png",
  "categories": ["System", "Audio"],
  "integrations": ["entry", "mimetype", "icon"]
}
```

| Field | Type | Required | Rule |
|---|---|---|---|
| `name` | string | yes | Rejected when it contains `/`. Appears in menus, and forms every on-disk file name |
| `icon` | string | yes | A local path, or an `http://` / `https://` URL whose last dot supplies the extension. Consumed into the icon slot; the stored manifest carries the other three fields |
| `categories` | array of strings | yes | Emitted into the `.desktop` file's `Categories=` line. See the [category registry](https://specifications.freedesktop.org/menu-spec/latest/category-registry.html) |
| `integrations` | array of strings | optional, empty by default | Any of `entry`, `mimetype`, `icon`, matched case-insensitively, so `"ICON"` and `"Icon"` both load |

## Commands

The commands govern the application's desktop identity: the name it is known by, the categories it is filed under, the image used as its icon.

### Manifest Management

```txt
fim-desktop manifest
├── set <json-file>               Store the desktop configuration
├── show [--format=<plain|json>]  Print the stored configuration
└── clear                         Take the desktop files off the host and wipe the configuration
```

**Setting a Manifest**

It stores `name`, `categories`, and `integrations` in the manifest slot, and the image the `icon` field points at in the icon slot. An image of 1 MiB or more is downscaled to a 256×256 PNG to fit the slot, rasterizing an SVG source in the process.

Storing a manifest also removes the files of the one it replaces, so switching the application's name doesn't leave the old menu entry and icon stranded on the desktop:

- The old files are deleted as the command runs.
- The new application's files appear on the next launch.

```bash
./app.flatimage fim-desktop manifest set ./desktop.json
```

**Dumping the Manifest**

Prints the stored fields, in [Shout](../../architecture/cli.md) form by default and as JSON under `--format=json`. A blank manifest slot prints zero bytes.

```bash
$ ./app.flatimage fim-desktop manifest show
desktop.manifest.show.categories.0=Audio
desktop.manifest.show.categories.1=System
desktop.manifest.show.integrations.0=entry
desktop.manifest.show.integrations.1=icon
desktop.manifest.show.name=MyApp
```

```bash
$ ./app.flatimage fim-desktop manifest show --format=json
{
  "name": "MyApp",
  "categories": [
    "Audio",
    "System"
  ],
  "integrations": [
    "entry",
    "icon"
  ]
}
```

**Clearing the Manifest**

The command does two things, both when you run it:

- Deletes the desktop files from disk: the menu entry, the MIME package, and the icons under ~/.local/share.
- Wipes the stored manifest inside the image — its name, categories, and integration list.

The custom icon, entry, and mimetype slots inside the image are left alone; each has its own clear verb.

```bash
./app.flatimage fim-desktop manifest clear
```

### Integrations Management

```txt
fim-desktop integrations
├── set <items...>                Replace the list of installed items
├── show [--format=<plain|json>]  Print the listed items
└── clear                         Take the desktop files off the host and empty the list
```

The list names which of `entry`, `mimetype`, and `icon` the host carries. A set item writes it's configuration file(s), and an item dropped from it is deleted, as the command runs.

**Setting the Integrations**

Takes one or more of `entry`, `mimetype`, `icon`, matched case-insensitively, and makes them the whole list. It requires a stored manifest, since the list lives inside the manifest JSON.

```bash
./app.flatimage fim-desktop integrations set entry mimetype icon
./app.flatimage fim-desktop integrations set entry
```

**Dumping the Integrations**

Prints the listed items, in Shout form by default and as JSON under `--format=json`. An empty list prints zero bytes.

```bash
$ ./app.flatimage fim-desktop integrations show
desktop.integrations.show.0=entry
desktop.integrations.show.1=mimetype
desktop.integrations.show.2=icon
```

```bash
$ ./app.flatimage fim-desktop integrations show --format=json
[
  "entry",
  "mimetype",
  "icon"
]
```

**Clearing the Integrations**

Erases the menu entry, the MIME package, and the icons off the disk, and empties the list. Both halves happen as the command runs, and an image whose manifest slot is blank has nothing to do. The list stays empty until a later `integrations set` or `manifest set` fills it, so the files stay off the desktop.

```bash
./app.flatimage fim-desktop integrations clear
```

### Entry Management

```txt
fim-desktop entry
├── set <.desktop-file>   Store a menu entry of your own
├── show                  Print the stored entry
└── clear                 Take the installed entry off the host and wipe the stored one
```

The `entry` item writes `applications/flatimage-MyApp.desktop`, from the entry slot when it holds content, and otherwise from this body, generated from the manifest. The file is small, so every launch just rewrites it:

```ini
[Desktop Entry]
Name=MyApp
Type=Application
Comment=FlatImage distribution of "MyApp"
Exec="/absolute/path/to/app.flatimage" %F
Icon=flatimage_MyApp
MimeType=application/flatimage_MyApp;
Categories=System;Audio;
```

`Exec=` carries the binary's absolute path as of that launch, so moving or renaming the binary and running it again updates the entry.

**Setting an Entry**

Takes the path to a `.desktop` file and stores its text, up to 4 KiB. While that slot holds content, and `entry` is on the integrations list, every launch writes those bytes verbatim as the menu entry.

```bash
./app.flatimage fim-desktop entry set ./my-custom.desktop
```

**Dumping the Entry**

Prints the stored text verbatim. A blank slot prints zero bytes.

```bash
./app.flatimage fim-desktop entry show
```

**Clearing the Entry**

Takes the installed menu entry off the desktop, and blanks the entry slot. The next launch puts back an entry generated from the manifest.

```bash
./app.flatimage fim-desktop entry clear
```

### Mimetype Management

```txt
fim-desktop mimetype
├── set <xml-file>   Store a MIME package of your own
├── show             Print the stored package
└── clear            Take the installed package off the host and wipe the stored one
```

The `mimetype` item writes two MIME packages. This image's own, `mime/packages/flatimage-MyApp.xml`, comes from the mimetype slot when it holds content, and otherwise from a generated package whose `glob` pattern is the binary's current file name. The generic `mime/packages/flatimage.xml` matches any `*.flatimage` file and the FlatImage magic bytes, covers every FlatImage on the host, and stays registered once written. Each package is written only when its content on disk differs from what the current configuration produces, so `update-mime-database` is not run on every launch.

**Setting a Mimetype**

Takes the path to an XML file and stores its text, up to 4 KiB. While that slot holds content, and `mimetype` is on the integrations list, every launch installs those bytes as this image's MIME package.

```bash
./app.flatimage fim-desktop mimetype set ./my-custom.xml
```

**Dumping the Mimetype**

Prints the stored XML verbatim. A blank slot prints zero bytes.

```bash
./app.flatimage fim-desktop mimetype show
```

**Clearing the Mimetype**

Takes this image's installed MIME package off the desktop, refreshes the MIME database, and blanks the mimetype slot. The next launch puts back a package generated from the manifest.

```bash
./app.flatimage fim-desktop mimetype clear
```

### Icon Management

```txt
fim-desktop icon
├── set <png|svg|jpg-file>   Store the image
├── show                     Print the stored image bytes
└── clear                    Take the installed icons off the host and wipe the stored image
```

The `icon` item installs the stored image into the host's hicolor theme, along with the FlatImage brand icon. An SVG is copied to the `scalable` destination; a PNG or JPG is scaled into each of the nine sizes (16, 22, 24, 32, 48, 64, 96, 128, 256). A launch that finds an icon already installed keeps it, rather than scaling the image again, so the image on the desktop is replaced by `icon set` rather than by a launch.

**Setting an Icon**

Takes the path to a `.png`, `.svg`, `.jpg`, or `.jpeg` file and stores the image, tagging a `.jpeg` source as `jpg`. An image of 1 MiB or more is downscaled to a 256×256 PNG to fit the slot, rasterizing an SVG source in the process. The icons installed from the previous image come off the desktop as the command runs, which is what lets the next launch install this one in their place.

```bash
./app.flatimage fim-desktop icon set ./new-icon.png
```

**Dumping the Icon**

Prints the stored image bytes on stdout, in the format they were stored in. Redirect them to a file to view them.

```bash
./app.flatimage fim-desktop icon show > /tmp/icon.png
```

**Clearing the Icon**

Takes the installed icons off the desktop, and blanks the icon slot. Both halves happen as the command runs.

```bash
./app.flatimage fim-desktop icon clear
```

## File locations

`$XDG_DATA_HOME` defaults to `~/.local/share`. For a manifest with `"name": "MyApp"`:

| File | Written for |
|---|---|
| `applications/flatimage-MyApp.desktop` | `entry` |
| `mime/packages/flatimage-MyApp.xml` | `mimetype` |
| `mime/packages/flatimage.xml` | `mimetype`, the generic FlatImage type |
| `icons/hicolor/<size>x<size>/apps/flatimage_MyApp.png` | `icon`, PNG and JPG sources |
| `icons/hicolor/<size>x<size>/mimetypes/application-flatimage_MyApp.png` | `icon`, PNG and JPG sources |
| `icons/hicolor/scalable/apps/flatimage_MyApp.svg` | `icon`, SVG sources |
| `icons/hicolor/scalable/mimetypes/application-flatimage_MyApp.svg` | `icon`, SVG sources |
| `icons/hicolor/scalable/apps/flatimage.svg` | `icon`, the brand icon |
| `icons/hicolor/scalable/mimetypes/application-flatimage.svg` | `icon`, the brand icon |

Where `<size>` is one of 16, 22, 24, 32, 48, 64, 96, 128, 256.

The `notify` option of [`fim-options`](./options.md) reads these icons: with it enabled, each launch sends a desktop notification carrying the installed 64px PNG, falling back to the scalable SVG.

## Specifications

- [Desktop Entry Specification](https://specifications.freedesktop.org/desktop-entry-spec/latest/)
- [Shared MIME Info Specification](https://specifications.freedesktop.org/shared-mime-info-spec/latest/)
- [Icon Theme Specification](https://specifications.freedesktop.org/icon-theme-spec/latest/) — hicolor base theme
