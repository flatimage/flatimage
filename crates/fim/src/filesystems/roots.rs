//! Root-system discovery: union of upper-dir subdirs and the top-level dirs
//! of committed DwarFS layers, listed via `dwarfsck --image-size`.

use crate::internal::process::Subprocess;
use crate::layer::stack::Layers;
use anyhow::{bail, Result};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// Parsed root name (`debian-bookworm` → name=`debian`, release=`bookworm`).
#[derive(Clone, Debug)]
pub struct Distribution {
  pub name: String,
  pub release: String,
}

impl Distribution {
  /// Split a root name on its first `-`.
  pub fn parse(name_root: &str) -> Result<Distribution> {
    match name_root.split_once('-') {
      Some((name, release)) => Ok(Distribution {
        name: name.to_string(),
        release: release.to_string(),
      }),
      None => bail!("Invalid root name '{name_root}': expected format 'name-release'"),
    }
  }
}

/// Root-system discovery across the upper dir and committed layers.
pub struct Roots;

impl Roots {
  /// All root names across the upper dir and committed layers (sorted,
  /// deduped).
  pub fn list(path_dir_roots: &Path, layers: &Layers, path_bin_dwarfsck: &Path) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();

    if path_dir_roots.exists() {
      for entry in std::fs::read_dir(path_dir_roots)?.flatten() {
        let path = entry.path();
        if path.is_dir() && !path.is_symlink() {
          names.insert(entry.file_name().to_string_lossy().into_owned());
        }
      }
    }

    for layer in layers.as_slice() {
      // A mount layer carries prefix-less content grafted at its own path,
      // not a root; its top-level dirs must not pollute root discovery.
      if layer.mount.is_some() {
        continue;
      }
      let mut cmd = Command::new(path_bin_dwarfsck);
      cmd.args(["-i".as_ref(), layer.path.as_os_str()]).args([
        "-l",
        "-O",
        &layer.offset.to_string(),
        "--image-size",
        &layer.size.to_string(),
      ]);
      let (code, stdout, stderr) = Subprocess::output(&mut cmd, None)?;
      if code != 0 {
        log::warn!(
          "dwarfsck failed for layer at offset {} in '{}': {}",
          layer.offset,
          layer.path.display(),
          String::from_utf8_lossy(&stderr)
        );
        continue;
      }
      for line in String::from_utf8_lossy(&stdout).lines() {
        if line.is_empty() {
          continue;
        }
        let top = line.split('/').next().unwrap_or(line);
        names.insert(top.to_string());
      }
    }

    Ok(names)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::internal::env::Env;
  use std::path::PathBuf;

  struct TempDir(PathBuf);

  impl TempDir {
    fn new(name: &str) -> TempDir {
      let path = std::env::temp_dir().join(format!("fim-roots-test-{}-{name}", std::process::id()));
      let _ = std::fs::remove_dir_all(&path);
      std::fs::create_dir_all(&path).unwrap();
      TempDir(path)
    }
  }

  impl Drop for TempDir {
    fn drop(&mut self) {
      let _ = std::fs::remove_dir_all(&self.0);
    }
  }

  fn names(set: &BTreeSet<String>) -> Vec<&str> {
    set.iter().map(|s| s.as_str()).collect()
  }

  /// Compress `src` into a DwarFS layer with the real mkdwarfs, returning the
  /// layer file — the exact artifact `fim-layer stack add` would append.
  fn mkdwarfs_layer(src: &Path, dst: &Path) {
    let mkdwarfs = Env::search_path("mkdwarfs").unwrap();
    let code = Subprocess::run(
      Command::new(mkdwarfs)
        .arg("-i")
        .arg(src)
        .arg("-o")
        .arg(dst)
        .args(["-l", "1"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null()),
    )
    .unwrap();
    assert_eq!(code, 0, "mkdwarfs must produce the fixture layer");
  }

  #[test]
  fn distribution_parse_splits_on_the_first_dash() {
    let dist = Distribution::parse("alpine-v3.21").unwrap();
    assert_eq!(dist.name, "alpine");
    assert_eq!(dist.release, "v3.21");
  }

  #[test]
  fn distribution_parse_rejects_a_name_without_a_dash() {
    let err = Distribution::parse("alpine").unwrap_err();
    assert_eq!(err.to_string(), "Invalid root name 'alpine': expected format 'name-release'");
  }

  #[test]
  fn discovers_directories_in_upper_dir() {
    let dir = TempDir::new("discover");
    std::fs::create_dir(dir.0.join("debian-bookworm")).unwrap();
    std::fs::create_dir(dir.0.join("arch-rolling")).unwrap();
    let dwarfsck = Env::search_path("dwarfsck").unwrap();
    let found = Roots::list(&dir.0, &Layers::new(), &dwarfsck).unwrap();
    assert_eq!(names(&found), ["arch-rolling", "debian-bookworm"]);
  }

  #[test]
  fn ignores_symlinks() {
    let dir = TempDir::new("symlinks");
    std::fs::create_dir(dir.0.join("real-root")).unwrap();
    std::os::unix::fs::symlink(dir.0.join("real-root"), dir.0.join("linked-root")).unwrap();
    let dwarfsck = Env::search_path("dwarfsck").unwrap();
    let found = Roots::list(&dir.0, &Layers::new(), &dwarfsck).unwrap();
    assert_eq!(names(&found), ["real-root"]);
  }

  #[test]
  fn ignores_regular_files() {
    let dir = TempDir::new("files");
    std::fs::create_dir(dir.0.join("debian-bookworm")).unwrap();
    std::fs::write(dir.0.join("stray-file"), b"x").unwrap();
    let dwarfsck = Env::search_path("dwarfsck").unwrap();
    let found = Roots::list(&dir.0, &Layers::new(), &dwarfsck).unwrap();
    assert_eq!(names(&found), ["debian-bookworm"]);
  }

  #[test]
  fn handles_non_existent_roots_dir() {
    let dir = TempDir::new("missing-parent");
    let dwarfsck = Env::search_path("dwarfsck").unwrap();
    let found = Roots::list(&dir.0.join("no-such-dir"), &Layers::new(), &dwarfsck).unwrap();
    assert!(found.is_empty());
  }

  #[test]
  fn handles_empty_roots_dir() {
    let dir = TempDir::new("empty");
    let dwarfsck = Env::search_path("dwarfsck").unwrap();
    let found = Roots::list(&dir.0, &Layers::new(), &dwarfsck).unwrap();
    assert!(found.is_empty());
  }

  #[test]
  fn returns_sorted_results() {
    let dir = TempDir::new("sorted");
    for name in ["c-root", "a-root", "b-root"] {
      std::fs::create_dir(dir.0.join(name)).unwrap();
    }
    let dwarfsck = Env::search_path("dwarfsck").unwrap();
    let found = Roots::list(&dir.0, &Layers::new(), &dwarfsck).unwrap();
    assert_eq!(names(&found), ["a-root", "b-root", "c-root"]);
  }

  #[test]
  fn mount_layers_are_not_discovered_as_roots() {
    use crate::layer::stack::Layer;
    use crate::reserved::layer_kinds::LayerKind;
    let dir = TempDir::new("mount-skip");
    std::fs::create_dir(dir.0.join("debian-bookworm")).unwrap();
    // A mount layer with a deliberately bogus path: `list` must skip it on
    // `mount.is_some()` before ever invoking dwarfsck, so the missing file
    // never surfaces as an error and its content never pollutes the roots.
    let layers = Layers::from_vec(vec![Layer {
      path: PathBuf::from("/nonexistent.layer"),
      offset: 0,
      size: 1,
      kind: LayerKind::Included,
      mount: Some(PathBuf::from("/opt/game")),
    }]);
    let dwarfsck = Env::search_path("dwarfsck").unwrap();
    let found = Roots::list(&dir.0, &layers, &dwarfsck).unwrap();
    assert_eq!(names(&found), ["debian-bookworm"]);
  }

  #[test]
  fn deduplicates_across_upper_dir_and_committed_layers() {
    // A layer carrying debian-bookworm/ and fedora-42/ unioned with an
    // upper that also has debian-bookworm/ plus its own arch-rolling/.
    let dir = TempDir::new("dedup");
    let src = dir.0.join("layer-src");
    std::fs::create_dir_all(src.join("debian-bookworm/usr/bin")).unwrap();
    std::fs::write(src.join("debian-bookworm/usr/bin/sh"), b"#!").unwrap();
    std::fs::create_dir_all(src.join("fedora-42/usr")).unwrap();
    let layer_file = dir.0.join("fixture.layer");
    mkdwarfs_layer(&src, &layer_file);

    let upper = dir.0.join("roots");
    std::fs::create_dir_all(upper.join("debian-bookworm")).unwrap();
    std::fs::create_dir_all(upper.join("arch-rolling")).unwrap();

    let mut layers = Layers::new();
    layers.push(&layer_file).unwrap();
    assert_eq!(layers.as_slice().len(), 1, "the fixture layer must be a valid DwarFS image");

    let dwarfsck = Env::search_path("dwarfsck").unwrap();
    let found = Roots::list(&upper, &layers, &dwarfsck).unwrap();
    assert_eq!(names(&found), ["arch-rolling", "debian-bookworm", "fedora-42"]);
  }
}
