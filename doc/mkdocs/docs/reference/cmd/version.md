---
tags:
  - reference
  - version
---

# Version Information

## What is it?

This command queries the version and build information of FlatImage and its dependencies.

## How to Use

You can use `./app.flatimage fim-help version` to get the following usage details:

```txt
fim-version : Displays version information of FlatImage
Usage: fim-version [--format=<plain|short|json>]
  <--format=plain> : Full build metadata + dependency tree, dotted KEY=VALUE
  <--format=short> : Just 'version.tag=<semver>' (alias for the default)
  <--format=json>  : Same content as plain, formatted as JSON
Note: With no --format flag, prints only 'version.tag=<semver>'.
```

The default form is the application's tag, in the same dotted `KEY=VALUE` shape as every other read verb. `--format=short` is a redundant alias — it emits the same byte-for-byte:

```bash
$ ./app.flatimage fim-version
version.tag=v2.0.1
$ ./app.flatimage fim-version --format=short
version.tag=v2.0.1
```

Use `--format=plain` for the full build metadata plus the embedded dependency tree, all in dotted form:

```bash
$ ./app.flatimage fim-version --format=plain
version.commit=d420e5b
version.dependencies.bash.licenses.0.type=GPL-3.0
version.dependencies.bash.licenses.0.url=https://www.gnu.org/licenses/gpl.html
version.dependencies.bash.sha=8ff64e560ea80121bc10d91cc1f540cf29516c77029f1ef6b9b5475d890de7a7
version.dependencies.bash.source=http://ftpmirror.gnu.org/gnu/bash/bash-5.3.tar.gz
version.dependencies.bash.version=5.3.0(1)
version.dependencies.busybox.version=1.37.0.git
...
version.root=
version.tag=v2.0.1
version.timestamp=20260428101417
```

The `version.root` field shows the currently active root system name. It is empty if no root has been configured yet.

`--format=json` emits the same content as a structured JSON tree, suitable for piping to [jq](https://github.com/jqlang/jq):

```bash
$ ./app.flatimage fim-version --format=json
{
  "version": {
    "commit": "d420e5b",
    "dependencies": {
      "bash": {
        "licenses": [
          { "type": "GPL-3.0", "url": "https://www.gnu.org/licenses/gpl.html" }
        ],
        "sha": "8ff64e560ea80121bc10d91cc1f540cf29516c77029f1ef6b9b5475d890de7a7",
        "source": "http://ftpmirror.gnu.org/gnu/bash/bash-5.3.tar.gz",
        "version": "5.3.0(1)"
      },
      ...
    },
    "root": "",
    "tag": "v2.0.1",
    "timestamp": "20260428101417"
  }
}
```

```bash
$ ./app.flatimage fim-version --format=json | jq -r .version.dependencies.bash.version
5.3.0(1)
```

The plain form is bash-friendly without `jq` — `grep` and `cut` are enough to pick out a single field:

```bash
$ ./app.flatimage fim-version --format=plain | grep '^version\.dependencies\.bash\.version=' | cut -d= -f2-
5.3.0(1)
```

## How it Works

During build time, binary dependency metadata is embedded via `#embed` in the source code. The version is retrieved from the latest git tag in `CMakeLists.txt`, and the timestamp is generated from the current date and time.

The `version.root` field reads the active root name from the `FIM_ROOT_ACTIVE` environment variable, which is set during FlatImage initialization from the reserved space in the binary.
