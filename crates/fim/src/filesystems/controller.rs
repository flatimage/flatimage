//! Orchestrates the filesystem stack: the DwarFS base layers, then the
//! overlay (only when layers exist), then the optional CIOPFS case-fold,
//! then the janitor watchdog.
//!
//! Teardown order matters and is the reverse of mount order (top-of-stack
//! first, base last): `Drop` signals the janitor, then drains the mount list
//! back-to-front. The janitor is deliberately not reaped — its work-dir
//! removal backoff may outlast the launcher, and init reaps it.

use super::mount::{Backend, Dwarfs, Mount};
use crate::config::{logs, Fuse};
use crate::reserved::overlay::OverlayType;
use anyhow::{ensure, Context, Result};
use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// Owns every active mount + the janitor; unmounts everything on drop.
pub struct Controller {
  mounts: Vec<Mount>,
  janitor: Option<Child>,
}

impl Controller {
  /// Mount the whole stack per `config`, grafting mount layers under the
  /// active root `name_root`.
  pub fn new(logs: &logs::Filesystems, config: &Fuse, name_root: &str) -> Result<Controller> {
    // The controller owns the mount-stack tree: the instance-scoped
    // dirs first, then each layer's mountpoint as the walk reaches it.
    config.materialize()?;
    let mut mounts: Vec<Mount> = Vec::new();
    let mut mountpoints: Vec<PathBuf> = Vec::new();

    // Every layer is DwarFS-mounted. A plain layer mounts flat at
    // `layers/<index>`; a mount layer is grafted at
    // `layers/<index>/<name_root>/<dst>`, so its content joins the root
    // overlay under the active root at `dst`.
    for (index, layer) in config.layers.as_slice().iter().enumerate() {
      log::debug!(
        "Mounting layer from '{}' with offset '{}'",
        layer.path.file_name().unwrap_or_default().to_string_lossy(),
        layer.offset
      );
      if !Dwarfs::is_image(&layer.path, layer.offset) {
        log::error!("Invalid dwarfs filesystem appended on the image");
        continue;
      }
      let path_dir_mountpoint = config.path_dir_layer_target(index, name_root, layer);
      // A failed mountpoint would shift every later layer's index,
      // so this is fatal.
      crate::internal::fs::Fs::create_directories(&path_dir_mountpoint)?;

      let m = Mount::new(
        Backend::Dwarfs {
          path_file_image: &layer.path,
          offset: layer.offset,
          size_image: layer.size,
        },
        &path_dir_mountpoint,
        &logs.path_file_dwarfs,
      )
      .with_context(|| {
        format!("Could not mount dwarfs filesystem '{}' to '{}'", layer.path.display(), path_dir_mountpoint.display())
      })?;
      mounts.push(m);
      mountpoints.push(path_dir_mountpoint);
    }

    // Every mounted layer feeds the root overlay; its lower is the flat
    // `layers/<index>` exposing that layer's `<root>/…` tree.
    let layers_mounted = config.paths_overlay_lower(name_root);

    if !layers_mounted.is_empty() {
      match config.overlay_type {
        OverlayType::Unionfs => {
          log::debug!("Overlay type: UNIONFS_FUSE");
          let m = Mount::new(
            Backend::Unionfs {
              path_dir_upper: &config.path_dir_upper,
              layers: &layers_mounted,
              read_only: false,
            },
            &config.path_dir_mount,
            &logs.path_file_unionfs,
          )?;
          mounts.push(m);
          mountpoints.push(config.path_dir_mount.clone());
        }
        OverlayType::Overlayfs => {
          log::debug!("Overlay type: FUSE_OVERLAYFS");
          // The work dir is this instance's registry entry
          // (work/<pid>): registration precedes mounting on every
          // launch path.
          ensure!(
            config.path_dir_work.is_dir(),
            "overlay work dir '{}' is missing — register before mounting",
            config.path_dir_work.display()
          );
          let m = Mount::new(
            Backend::Overlayfs {
              path_dir_upper: &config.path_dir_upper,
              path_dir_work: &config.path_dir_work,
              layers: &layers_mounted,
            },
            &config.path_dir_mount,
            &logs.path_file_overlayfs,
          )?;
          mounts.push(m);
          mountpoints.push(config.path_dir_mount.clone());
        }
        OverlayType::Builtin => {
          log::debug!("Overlay type: BUILTIN");
          // BUILTIN assembles the overlay inside bwrap's mount
          // namespace, so nothing is merged on the host. A host-side
          // reader (the capsule scanner runs before bwrap) needs a
          // real merged view, so mount a READ-ONLY union at the
          // dedicated capsule mountpoint when requested.
          if config.require_host_merge {
            log::debug!("Mounting read-only host merge at '{}'", config.path_dir_capsule.display());
            let m = Mount::new(
              Backend::Unionfs {
                path_dir_upper: &config.path_dir_upper,
                layers: &layers_mounted,
                read_only: true,
              },
              &config.path_dir_capsule,
              &logs.path_file_unionfs,
            )?;
            mounts.push(m);
            mountpoints.push(config.path_dir_capsule.clone());
          }
        }
      }
    } else {
      log::debug!("No layers mounted, using upper directory directly");
    }

    if config.is_casefold {
      ensure!(config.overlay_type != OverlayType::Builtin, "casefold is incompatible with builtin overlay");
      let source = if layers_mounted.is_empty() {
        &config.path_dir_upper
      } else {
        &config.path_dir_mount
      };
      let m = Mount::new(Backend::Ciopfs { path_dir_lower: source }, &config.path_dir_ciopfs, &logs.path_file_ciopfs)?;
      mounts.push(m);
      mountpoints.push(config.path_dir_ciopfs.clone());
      log::debug!("casefold is enabled");
    } else {
      log::debug!("casefold is disabled");
    }

    let mut controller = Controller { mounts, janitor: None };
    // The janitor is best-effort — flatimage works without it.
    if let Err(e) = controller.spawn_janitor(config, &logs.path_file_janitor, &mountpoints) {
      log::error!("Could not spawn janitor: {e:#}");
    }
    Ok(controller)
  }

  fn spawn_janitor(&mut self, config: &Fuse, path_file_log: &std::path::Path, mountpoints: &[PathBuf]) -> Result<()> {
    let log = std::fs::OpenOptions::new()
      .create(true)
      .append(true)
      .open(path_file_log)?;
    let log_err = log.try_clone()?;
    let mut cmd = Command::new(&config.path_bin_janitor);
    cmd
      .arg(std::process::id().to_string())
      .arg(path_file_log)
      .arg(&config.path_dir_work);
    for mp in mountpoints {
      cmd.arg(mp);
    }
    cmd.stdout(Stdio::from(log)).stderr(Stdio::from(log_err));
    let child = cmd.spawn().context("failed to spawn janitor")?;
    log::debug!("Spawned janitor with PID '{}'", child.id());
    self.janitor = Some(child);
    Ok(())
  }
}

impl Drop for Controller {
  fn drop(&mut self) {
    // SIGTERM tells the janitor the shutdown is normal; the child is
    // deliberately not reaped — its work-dir removal backoff may outlast
    // us, and init reaps it after we exit. If the signal races our own
    // death, the janitor takes its abnormal path, whose extra unmount
    // attempts on already-unmounted paths are harmless.
    if let Some(child) = self.janitor.take() {
      let _ = kill(Pid::from_raw(child.id() as i32), Signal::SIGTERM);
    }
    // Unmount top-of-stack first (reverse of mount order).
    while self.mounts.pop().is_some() {}
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::layer::stack::Layers;

  // A real on-disk tree for one test, removed on drop.
  struct Tree {
    root: PathBuf,
  }

  impl Tree {
    fn new(tag: &str) -> Tree {
      let root = std::env::temp_dir().join(format!("fim-controller-{tag}-{}", std::process::id()));
      let tree = Tree { root };
      for dir in ["mount", "capsule", "work", "upper", "layers", "ciopfs", "logs"] {
        std::fs::create_dir_all(tree.root.join(dir)).unwrap();
      }
      tree
    }

    fn config(&self, overlay_type: OverlayType, require_host_merge: bool) -> Fuse {
      Fuse {
        is_casefold: false,
        compression_level: 7,
        overlay_type,
        path_dir_mount: self.root.join("mount"),
        path_dir_capsule: self.root.join("capsule"),
        path_dir_work: self.root.join("work"),
        path_dir_upper: self.root.join("upper"),
        path_dir_layers: self.root.join("layers"),
        path_dir_ciopfs: self.root.join("ciopfs"),
        path_bin_janitor: self.root.join("no-such-janitor"),
        path_bin_self: self.root.join("no-such-self"),
        layers: Layers::new(),
        require_host_merge,
      }
    }

    fn logs(&self) -> logs::Filesystems {
      logs::Filesystems::new(&self.root.join("logs"))
    }
  }

  impl Drop for Tree {
    fn drop(&mut self) {
      let _ = std::fs::remove_dir_all(&self.root);
    }
  }

  // With zero layers the overlay branch is never entered, so even a
  // capsule-enabled BUILTIN launch mounts nothing at the capsule
  // mountpoint — the scan then reads the upper directly, like a
  // layerless image. Guards the merge's placement inside the
  // layers-mounted branch: moved outside it, this create would try to
  // spawn unionfs (absent here) and fail.
  #[test]
  fn layerless_host_merge_mounts_nothing() {
    let tree = Tree::new("layerless-merge");
    let config = tree.config(OverlayType::Builtin, true);
    let controller = Controller::new(&tree.logs(), &config, "root").unwrap();
    let entries = std::fs::read_dir(&config.path_dir_capsule).unwrap().count();
    assert_eq!(entries, 0);
    drop(controller);
  }

  // BUILTIN + committed layers + require_host_merge: the controller mounts
  // the DwarFS layer and a READ-ONLY unionfs merge at the capsule
  // mountpoint — the host-side view the capsule scanner reads before bwrap
  // assembles its own overlay. Real mkdwarfs, real dwarfs mount, real
  // unionfs; teardown on drop unmounts the whole stack.
  #[test]
  fn builtin_with_layers_mounts_a_read_only_capsule_merge() {
    use crate::filesystems::mount::Mountpoint;
    use crate::internal::env::Env;
    use crate::internal::process::Subprocess;

    let tree = Tree::new("capsule-merge");
    std::fs::write(tree.root.join("upper/upper-file.txt"), b"from-upper").unwrap();

    let src = tree.root.join("layer-src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("layer-file.txt"), b"from-layer").unwrap();
    let layer_file = tree.root.join("fixture.layer");
    let mkdwarfs = Env::search_path("mkdwarfs").unwrap();
    let code = Subprocess::run(
      Command::new(mkdwarfs)
        .arg("-i")
        .arg(&src)
        .arg("-o")
        .arg(&layer_file)
        .args(["-l", "1"])
        .stdout(Stdio::null())
        .stderr(Stdio::null()),
    )
    .unwrap();
    assert_eq!(code, 0, "mkdwarfs must produce the fixture layer");

    let mut layers = Layers::new();
    layers.push(&layer_file).unwrap();
    assert_eq!(layers.as_slice().len(), 1);

    let mut config = tree.config(OverlayType::Builtin, true);
    config.layers = layers;
    let controller = Controller::new(&tree.logs(), &config, "root").unwrap();

    // The merge is a live FUSE mount exposing both sources...
    assert!(Mountpoint::new(&config.path_dir_capsule).is_fuse().unwrap());
    assert_eq!(std::fs::read(config.path_dir_capsule.join("upper-file.txt")).unwrap(), b"from-upper");
    assert_eq!(std::fs::read(config.path_dir_capsule.join("layer-file.txt")).unwrap(), b"from-layer");
    // ...and every branch is read-only: nothing may write through it.
    assert!(std::fs::write(config.path_dir_capsule.join("intruder"), b"x").is_err());

    drop(controller);
    assert!(!Mountpoint::new(&config.path_dir_capsule).is_fuse().unwrap());
  }

  // A mount layer is grafted under the active root at its mountpoint: its
  // prefix-less DwarFS image is mounted at layers/<index>/<root>/<dst>, so
  // its content appears there ready to join the root overlay. Real mkdwarfs +
  // real dwarfs; teardown on drop unmounts the graft.
  #[test]
  fn mount_layer_is_grafted_under_the_active_root() {
    use crate::filesystems::mount::Mountpoint;
    use crate::internal::env::Env;
    use crate::internal::process::Subprocess;
    use crate::layer::stack::Layer;
    use crate::reserved::layer_kinds::LayerKind;

    let tree = Tree::new("mount-graft");
    let src = tree.root.join("content-src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("level.txt"), b"from-mount-layer").unwrap();
    let layer_file = tree.root.join("content.layer");
    let mkdwarfs = Env::search_path("mkdwarfs").unwrap();
    let code = Subprocess::run(
      Command::new(mkdwarfs)
        .arg("-i")
        .arg(&src)
        .arg("-o")
        .arg(&layer_file)
        .args(["-l", "1"])
        .stdout(Stdio::null())
        .stderr(Stdio::null()),
    )
    .unwrap();
    assert_eq!(code, 0, "mkdwarfs must produce the content layer");

    let size = std::fs::metadata(&layer_file).unwrap().len();
    let layers = Layers::from_vec(vec![Layer {
      path: layer_file.clone(),
      offset: 0,
      size,
      kind: LayerKind::Included,
      mount: Some(PathBuf::from("/opt/game")),
    }]);

    let mut config = tree.config(OverlayType::Builtin, false);
    config.layers = layers;
    let controller = Controller::new(&tree.logs(), &config, "debian").unwrap();

    // The layer is a live mount at layers/0/debian/opt/game, its top-level
    // file readable directly under the graft path.
    let graft = tree.root.join("layers/0/debian/opt/game");
    assert!(Mountpoint::new(&graft).is_fuse().unwrap());
    assert_eq!(std::fs::read(graft.join("level.txt")).unwrap(), b"from-mount-layer");

    drop(controller);
    assert!(!Mountpoint::new(&graft).is_fuse().unwrap());
  }
}
