---
tags:
  - reference
  - version
---

# Version Information

`fim-version` prints the runtime's version, the build it came from, and the versions of the tools embedded in it.

## Commands

```txt
fim-version [--format=<plain|short|json>]   Print the version metadata
```

**Dumping the Version**

Prints the version tag on its own by default, in [Shout](../../architecture/cli.md) form.

```bash
$ ./app.flatimage fim-version
version.tag=v2.0.1
```

`--format=plain` prints the whole metadata: the tag, the commit and timestamp of the build, the root system this instance resolved, and every embedded tool with its version, source and license.

```bash
$ ./app.flatimage fim-version --format=plain
version.commit=d420e5b
version.dependencies.0.licenses.0.type=GPL-3.0
version.dependencies.0.licenses.0.url=https://www.gnu.org/licenses/gpl.html
version.dependencies.0.name=bash
version.dependencies.0.sha=8ff64e560ea80121bc10d91cc1f540cf29516c77029f1ef6b9b5475d890de7a7
version.dependencies.0.source=http://ftpmirror.gnu.org/gnu/bash/bash-5.3.tar.gz
version.dependencies.0.version=5.3.0(1)
version.dependencies.1.name=busybox
version.dependencies.1.version=1.37.0.git
version.root=debian-bookworm
version.tag=v2.0.1
version.timestamp=20260428101417
```

`--format=json` prints that same metadata as JSON, and `--format=short` prints the tag alone, which is what the flagless form does.