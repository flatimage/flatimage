//! The filesystem-stack configuration: decides which directory serves as
//! the container's root.

use crate::layer::stack::{Layer, Layers};
use crate::reserved::overlay::OverlayType;
use fim_derive::Materialize;
use std::path::{Path, PathBuf};

/// Filesystem stack configuration.
#[derive(Clone, Debug, Materialize)]
#[materialize(exclude(path_dir_work))]
pub struct Fuse {
  pub is_casefold: bool,
  pub compression_level: u32,
  pub overlay_type: OverlayType,
  pub path_dir_mount: PathBuf,
  pub path_dir_capsule: PathBuf,
  pub path_dir_work: PathBuf,
  pub path_dir_upper: PathBuf,
  pub path_dir_layers: PathBuf,
  pub path_dir_ciopfs: PathBuf,
  pub path_bin_janitor: PathBuf,
  pub path_bin_self: PathBuf,
  pub layers: Layers,
  pub require_host_merge: bool,
}

impl Fuse {
  /// `{layers}/{index}` — the overlay `lower` for the layer index.
  pub fn path_dir_layer_mount(&self, index: usize) -> PathBuf {
    self.path_dir_layers.join(index.to_string())
  }

  /// `{layers}/{index}/{name_root}/{dst}` — where a mount layer's DwarFS
  /// image is grafted so its prefix-less content appears under the active
  /// root at `dst`.
  pub fn path_dir_layer_graft(&self, index: usize, name_root: &str, dst: &Path) -> PathBuf {
    let rel = dst.strip_prefix("/").unwrap_or(dst);
    self.path_dir_layer_mount(index).join(name_root).join(rel)
  }

  /// The DwarFS mountpoint for layer `index`: the graft path when the layer
  /// carries a mountpoint, else the flat `{layers}/{index}`.
  pub fn path_dir_layer_target(&self, index: usize, name_root: &str, layer: &Layer) -> PathBuf {
    match &layer.mount {
      Some(dst) => self.path_dir_layer_graft(index, name_root, dst),
      None => self.path_dir_layer_mount(index),
    }
  }

  /// The overlay lower dirs, in stack order: `{layers}/{index}` for each
  /// layer that mounted. A layer grafted at `/opt/game` is mounted at
  /// `{layers}/{index}/{root}/opt/game`, so its flat `{layers}/{index}`
  /// lower places that content at `/opt/game` of the merged root.
  pub fn paths_overlay_lower(&self, name_root: &str) -> Vec<PathBuf> {
    self
      .layers
      .as_slice()
      .iter()
      .enumerate()
      .filter(|(i, l)| self.path_dir_layer_target(*i, name_root, *l).exists())
      .map(|(i, _)| self.path_dir_layer_mount(i))
      .collect()
  }

  /// The multi-root convention: every tree keeps each root system as a
  /// top-level directory — `roots/debian-bookworm/usr/…` in the upper,
  /// `mount/debian-bookworm/usr/…` in the merge. One method per tree.
  pub fn path_dir_root_in_upper(&self, name: &str) -> PathBuf {
    self.path_dir_upper.join(name)
  }
  pub fn path_dir_root_in_mount(&self, name: &str) -> PathBuf {
    self.path_dir_mount.join(name)
  }
  pub fn path_dir_root_in_ciopfs(&self, name: &str) -> PathBuf {
    self.path_dir_ciopfs.join(name)
  }
  pub fn path_dir_root_in_capsule(&self, name: &str) -> PathBuf {
    self.path_dir_capsule.join(name)
  }

  /// The same convention over a runtime-enumerated layer mountpoint.
  pub fn path_dir_root_in_layer(path_dir_layer: &Path, name: &str) -> PathBuf {
    path_dir_layer.join(name)
  }

  /// Whether a root directory carries content: a populated root has a
  /// `usr/` or `bin/` top-level entry (the FHS markers every supported
  /// distro ships).
  pub fn is_root_populated(path_dir_root: &Path) -> bool {
    path_dir_root.join("usr").exists() || path_dir_root.join("bin").exists()
  }

  /// The container root the launch binds, resolved from the overlay type,
  /// the mounted-layer set, and the case-fold flag.
  pub fn root_view(&self, name: &str, layers_mounted: &[PathBuf]) -> PathBuf {
    if self.is_casefold && self.overlay_type != OverlayType::Builtin {
      // Casefold with a FUSE overlay: CIOPFS provides the
      // case-insensitive view.
      self.path_dir_root_in_ciopfs(name)
    } else if self.overlay_type == OverlayType::Builtin {
      // BUILTIN: bwrap merges the layers itself, inside the sandbox,
      // so no merged directory exists on the host — the writable
      // upper is the root's host-side location.
      self.path_dir_root_in_upper(name)
    } else if !layers_mounted.is_empty() {
      // FUSE overlay with mounted layers: the merge point carries all
      // roots.
      self.path_dir_root_in_mount(name)
    } else {
      // No layers: the upper directory (roots/) is used directly.
      self.path_dir_root_in_upper(name)
    }
  }

  /// The rootfs directory the capsule scan reads. flatcapsule runs on
  /// the host, before bwrap, and needs the complete root — base layers
  /// plus the writes on top. Under BUILTIN with layers only the
  /// read-only merge at `capsule/` holds that; every other setup's root
  /// directory is already complete.
  pub fn root_view_for_capsule(&self, name: &str, layers_mounted: &[PathBuf]) -> PathBuf {
    if self.overlay_type == OverlayType::Builtin && !layers_mounted.is_empty() {
      self.path_dir_root_in_capsule(name)
    } else {
      self.root_view(name, layers_mounted)
    }
  }

  /// The builder's merged-view configuration, derived from this one.
  ///
  /// The builder runs flatroot as a host subprocess, so the merged filesystem
  /// must exist on the host: a BUILTIN overlay falls back to UNIONFS for the
  /// duration of the install. Casefold is forced off — CIOPFS is a runtime
  /// presentation layer, and the resolver must see the real, case-sensitive
  /// tree.
  pub fn for_builder(&self) -> Fuse {
    Fuse {
      overlay_type: if self.overlay_type == OverlayType::Builtin {
        OverlayType::Unionfs
      } else {
        self.overlay_type
      },
      is_casefold: false,
      require_host_merge: false,
      ..self.clone()
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn fuse() -> Fuse {
    Fuse {
      is_casefold: false,
      compression_level: 7,
      overlay_type: OverlayType::Builtin,
      path_dir_mount: PathBuf::from("/i/mount"),
      path_dir_capsule: PathBuf::from("/i/capsule"),
      path_dir_work: PathBuf::from("/d/work/7"),
      path_dir_upper: PathBuf::from("/d/roots"),
      path_dir_layers: PathBuf::from("/i/layers"),
      path_dir_ciopfs: PathBuf::from("/d/casefold"),
      path_bin_janitor: PathBuf::from("/a/bin/fim_janitor"),
      path_bin_self: PathBuf::from("/apps/tool"),
      layers: Layers::new(),
      require_host_merge: false,
    }
  }

  #[test]
  fn materialize_creates_the_mount_tree_and_skips_the_work_dir() {
    let root = std::env::temp_dir().join(format!("fim-fuse-materialize-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut f = fuse();
    f.path_dir_mount = root.join("mount");
    f.path_dir_capsule = root.join("capsule");
    f.path_dir_work = root.join("work").join("7");
    f.path_dir_upper = root.join("roots");
    f.path_dir_layers = root.join("layers");
    f.path_dir_ciopfs = root.join("casefold");
    f.materialize().unwrap();
    for dir in ["mount", "capsule", "roots", "layers", "casefold"] {
      assert!(root.join(dir).is_dir(), "materialize must create '{dir}'");
    }
    // work/<pid> is the registry's liveness entry: materialize must not
    // register this process as a live instance.
    assert!(!root.join("work").exists());
    let _ = std::fs::remove_dir_all(&root);
  }

  #[test]
  fn layer_mounts_are_indexed_subdirs() {
    assert_eq!(fuse().path_dir_layer_mount(3), PathBuf::from("/i/layers/3"));
  }

  #[test]
  fn every_view_exposes_a_root_as_a_named_top_level_dir() {
    let f = fuse();
    assert_eq!(f.path_dir_root_in_upper("deb"), PathBuf::from("/d/roots/deb"));
    assert_eq!(f.path_dir_root_in_mount("deb"), PathBuf::from("/i/mount/deb"));
    assert_eq!(f.path_dir_root_in_ciopfs("deb"), PathBuf::from("/d/casefold/deb"));
    assert_eq!(f.path_dir_root_in_capsule("deb"), PathBuf::from("/i/capsule/deb"));
    assert_eq!(Fuse::path_dir_root_in_layer(Path::new("/i/layers/0"), "deb"), PathBuf::from("/i/layers/0/deb"));
  }

  #[test]
  fn graft_path_nests_a_mount_layer_under_the_active_root() {
    let f = fuse();
    assert_eq!(f.path_dir_layer_graft(1, "deb", Path::new("/opt/game")), PathBuf::from("/i/layers/1/deb/opt/game"));
  }

  #[test]
  fn layer_target_is_flat_for_a_plain_layer_and_grafted_for_a_mount_layer() {
    use crate::reserved::layer_kinds::LayerKind;
    let f = fuse();
    let plain = Layer {
      path: PathBuf::from("/b"),
      offset: 8,
      size: 4,
      kind: LayerKind::Committed,
      mount: None,
    };
    let mounted = Layer {
      path: PathBuf::from("/b"),
      offset: 20,
      size: 4,
      kind: LayerKind::Included,
      mount: Some(PathBuf::from("/opt/game")),
    };
    assert_eq!(f.path_dir_layer_target(0, "deb", &plain), PathBuf::from("/i/layers/0"));
    assert_eq!(f.path_dir_layer_target(1, "deb", &mounted), PathBuf::from("/i/layers/1/deb/opt/game"));
  }

  #[test]
  fn overlay_lowers_are_every_layer_that_mounted_in_stack_order() {
    use crate::reserved::layer_kinds::LayerKind;
    // The mountpoint each layer materialises at must exist for it to count:
    // the plain layer at `layers/0`, the mount layer at its graft path.
    let root = std::env::temp_dir().join(format!("fim-fuse-lowers-{}", std::process::id()));
    let layers_dir = root.join("layers");
    std::fs::create_dir_all(layers_dir.join("0")).unwrap();
    std::fs::create_dir_all(layers_dir.join("1/deb/opt/game")).unwrap();

    let mut f = fuse();
    f.path_dir_layers = layers_dir.clone();
    f.layers = Layers::from_vec(vec![
      Layer {
        path: PathBuf::from("/b"),
        offset: 8,
        size: 4,
        kind: LayerKind::Committed,
        mount: None,
      },
      Layer {
        path: PathBuf::from("/b"),
        offset: 20,
        size: 4,
        kind: LayerKind::Included,
        mount: Some(PathBuf::from("/opt/game")),
      },
    ]);

    // Both layers feed the overlay; each lower is its flat `layers/<i>`.
    assert_eq!(f.paths_overlay_lower("deb"), vec![layers_dir.join("0"), layers_dir.join("1")]);
    let _ = std::fs::remove_dir_all(&root);
  }

  // The root-view ladder: casefold (non-builtin) takes precedence, builtin
  // reads the upper, a FUSE overlay with layers reads the merge, and no
  // layers falls back to the upper.
  #[test]
  fn root_view_follows_the_selection_ladder() {
    let layers = vec![PathBuf::from("/i/layers/0")];
    let mut f = fuse();
    assert_eq!(f.root_view("deb", &layers), PathBuf::from("/d/roots/deb"));
    f.overlay_type = OverlayType::Unionfs;
    assert_eq!(f.root_view("deb", &layers), PathBuf::from("/i/mount/deb"));
    assert_eq!(f.root_view("deb", &[]), PathBuf::from("/d/roots/deb"));
    f.is_casefold = true;
    assert_eq!(f.root_view("deb", &layers), PathBuf::from("/d/casefold/deb"));
  }

  // The capsule scan reads the read-only host merge only under builtin
  // with layers; every other combination sees the launch's own root view.
  #[test]
  fn capsule_root_view_uses_the_host_merge_only_under_builtin_with_layers() {
    let layers = vec![PathBuf::from("/i/layers/0")];
    let mut f = fuse();
    assert_eq!(f.root_view_for_capsule("deb", &layers), PathBuf::from("/i/capsule/deb"));
    assert_eq!(f.root_view_for_capsule("deb", &[]), PathBuf::from("/d/roots/deb"));
    f.overlay_type = OverlayType::Unionfs;
    assert_eq!(f.root_view_for_capsule("deb", &layers), PathBuf::from("/i/mount/deb"));
  }

  // BUILTIN maps to UNIONFS — no host-side merge exists under bwrap's native
  // overlay, and unionfs is the project's standard FUSE fallback.
  #[test]
  fn builder_config_maps_builtin_to_unionfs() {
    let f = fuse().for_builder();
    assert_eq!(f.overlay_type, OverlayType::Unionfs);
  }

  #[test]
  fn builder_config_keeps_explicit_fuse_backends() {
    let mut base = fuse();
    base.overlay_type = OverlayType::Unionfs;
    assert_eq!(base.for_builder().overlay_type, OverlayType::Unionfs);
    base.overlay_type = OverlayType::Overlayfs;
    assert_eq!(base.for_builder().overlay_type, OverlayType::Overlayfs);
  }

  // Casefold is forced off — the resolver sees the real tree — and the
  // read-only capsule merge is disabled — no capsule scan on the builder
  // path.
  #[test]
  fn builder_config_disables_casefold_and_the_capsule_merge() {
    let mut base = fuse();
    base.is_casefold = true;
    base.require_host_merge = true;
    let f = base.for_builder();
    assert!(!f.is_casefold);
    assert!(!f.require_host_merge);
  }

  #[test]
  fn builder_config_carries_paths_and_compression_over_unchanged() {
    let mut base = fuse();
    base.overlay_type = OverlayType::Unionfs;
    let f = base.for_builder();
    assert_eq!(f.compression_level, base.compression_level);
    assert_eq!(f.path_dir_mount, base.path_dir_mount);
    assert_eq!(f.path_dir_capsule, base.path_dir_capsule);
    assert_eq!(f.path_dir_work, base.path_dir_work);
    assert_eq!(f.path_dir_upper, base.path_dir_upper);
    assert_eq!(f.path_dir_layers, base.path_dir_layers);
    assert_eq!(f.path_dir_ciopfs, base.path_dir_ciopfs);
    assert_eq!(f.path_bin_janitor, base.path_bin_janitor);
    assert_eq!(f.path_bin_self, base.path_bin_self);
  }
}
