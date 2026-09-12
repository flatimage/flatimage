//! Host-driver capsules at launch: the flatcapsule manifest (mirrors
//! `flatcapsule/src/manifest.rs`), resolved fresh on every launch and
//! translated into bwrap binds.

use super::args::BwrapArgs;
use crate::config::Guest;
use crate::internal::process::Subprocess;
use anyhow::{anyhow, ensure, Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

fn nonempty(opt: Option<String>) -> Option<String> {
  opt.filter(|s| !s.is_empty())
}

/// Per-architecture record of the flatcapsule manifest. Path fields come in
/// the form they appear in the manifest: `path_dir_lib` is relative to the
/// cache dir; the `pt_interp` paths are absolute in the rootfs's namespace;
/// `path_file_ld_linux_override` is an absolute host path. The launcher binds
/// the override over `path_file_pt_interp_canonical` and ignores the raw
/// `path_file_pt_interp`/aliases. Matched-pair invariant: the canonical path
/// is `Some` iff the override is `Some`.
#[derive(Clone, Debug, Deserialize)]
pub struct ArchManifest {
  /// Multiarch tuple identifying this architecture (`x86_64-linux-gnu`,
  /// `i386-linux-gnu`, …); doubles as the per-arch lib subdirectory name.
  pub tuple: String,
  /// Relative path under the cache dir to this architecture's
  /// captured-libs directory; bound in and prepended to the loader's
  /// search list.
  pub path_dir_lib: String,
  /// The host's dynamic-loader path in the host (outer) namespace,
  /// present iff the host's libc was captured; `None` leaves the
  /// rootfs's own loader in place.
  #[serde(default, deserialize_with = "de_opt_nonempty")]
  pub path_file_ld_linux_override: Option<String>,
  /// The path the kernel reads from this arch's binaries' ELF
  /// interpreter field.
  pub path_file_pt_interp: String,
  /// Distro-specific alternative paths pointing at the same loader.
  #[serde(default)]
  pub paths_file_pt_interp_aliases: Vec<String>,
  /// `path_file_pt_interp` and its aliases resolved through the rootfs's
  /// symlinks to a single real-file destination — the bind target for
  /// the override.
  #[serde(default, deserialize_with = "de_opt_nonempty")]
  pub path_file_pt_interp_canonical: Option<String>,
}

/// One mount from the manifest: a captured tree and the sandbox paths it
/// must appear at.
#[derive(Clone, Debug, Deserialize)]
pub struct Bind {
  /// The capsule that must be enabled for this mount to apply.
  pub kind: BindKind,
  /// The captured tree, relative to the capsule output dir.
  pub path_rel_src: String,
  /// Absolute sandbox destinations, most-preferred first.
  pub paths_dst: Vec<String>,
}

/// The capsule a bind belongs to, in the same vocabulary as the
/// `fim-capsule` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BindKind {
  Gpu,
  Audio,
}

/// Audio facts detected at capture time, present iff audio capture ran.
#[derive(Clone, Debug, Deserialize)]
pub struct AudioInfo {
  /// Sound server label: `pipewire`, `pulseaudio`, or `alsa-only`.
  pub server: String,
}

/// Top-level flatcapsule manifest. The `audio` record is present iff
/// `flatcapsule generate` ran with `--kind` covering audio (`audio` or
/// `all`).
#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
  /// One entry per captured architecture: single-element on a single-arch
  /// rootfs, multi-element on multilib.
  pub archs: Vec<ArchManifest>,
  /// Mounts to apply after the per-arch lib binds, in order.
  #[serde(default)]
  pub binds: Vec<Bind>,
  /// Audio facts; absent for a GPU-only run.
  #[serde(default)]
  pub audio: Option<AudioInfo>,
}

/// Treat a present-but-empty string as absent: a field is populated only
/// when the JSON has the key AND its value is non-empty, so the launcher's
/// downstream `is_some()` checks see one notion of "absent".
fn de_opt_nonempty<'de, D>(d: D) -> Result<Option<String>, D::Error>
where
  D: serde::Deserializer<'de>,
{
  Ok(nonempty(Option::<String>::deserialize(d)?))
}

impl Manifest {
  /// Run flatcapsule against the rootfs and host, then parse the manifest
  /// it produced. `path_dir_host_prefix` is the sandbox-side path the
  /// launcher binds the host root at — captured-libs symlink targets are
  /// emitted with this prefix, so the launcher must already bind the host
  /// there. flatcapsule's stdout/stderr is redirected into
  /// `path_file_log`, so its diagnostics never leak onto the launched
  /// application's stdout.
  pub fn resolve(
    path_bin_flatcapsule: &Path,
    path_dir_out: &Path,
    path_dir_rootfs: &Path,
    path_dir_host_prefix: &Path,
    path_file_log: &Path,
  ) -> Result<Manifest> {
    crate::internal::fs::Fs::create_directories(path_dir_out)?;
    log::info!("CAPSULE: generating manifest at '{}'", path_dir_out.display());
    let log = std::fs::OpenOptions::new()
      .create(true)
      .append(true)
      .open(path_file_log)?;
    let log_err = log.try_clone()?;
    let mut cmd = Command::new(path_bin_flatcapsule);
    cmd
      .arg("generate")
      .arg(path_dir_rootfs)
      .arg(path_dir_out)
      .arg("--host")
      .arg(crate::config::Host::PATH_DIR_ROOT)
      .arg("--host-prefix")
      .arg(path_dir_host_prefix)
      .stdout(std::process::Stdio::from(log))
      .stderr(std::process::Stdio::from(log_err));
    let code = Subprocess::run(&mut cmd).context("flatcapsule generate failed to spawn")?;
    ensure!(code == 0, "flatcapsule generate exited with code {code}");

    let path_file_manifest = crate::config::Naming::path_file_capsule_manifest(path_dir_out);
    ensure!(path_file_manifest.exists(), "flatcapsule generate did not produce '{}'", path_file_manifest.display());
    let json = std::fs::read_to_string(&path_file_manifest).context("read manifest.json")?;
    serde_json::from_str(&json).context("parse manifest.json")
  }
}

/// Translates one resolved manifest into bwrap binds on the attempt's
/// [`BwrapArgs`].
pub struct CapsuleBinder<'a> {
  args: &'a mut BwrapArgs,
  manifest: &'a Manifest,
  path_dir_out: &'a Path,
  /// Host-visible merged rootfs, read to learn what already sits at a bind
  /// destination before bwrap exists.
  path_dir_rootfs: &'a Path,
  /// The active root's writable upper layer, where an unmountable
  /// destination is shadowed with a bindable placeholder.
  path_dir_upper: &'a Path,
}

impl<'a> CapsuleBinder<'a> {
  pub fn new(
    args: &'a mut BwrapArgs,
    manifest: &'a Manifest,
    path_dir_out: &'a Path,
    path_dir_rootfs: &'a Path,
    path_dir_upper: &'a Path,
  ) -> CapsuleBinder<'a> {
    CapsuleBinder {
      args,
      manifest,
      path_dir_out,
      path_dir_rootfs,
      path_dir_upper,
    }
  }

  /// Apply the shared per-arch binds, then every manifest bind whose kind
  /// matches an enabled capsule.
  pub fn apply(&mut self, enable_gpu: bool, enable_audio: bool, user_ld_library_path: Option<&str>) -> Result<()> {
    self.shared(user_ld_library_path);
    if let Some(audio) = &self.manifest.audio {
      log::debug!("CAPSULE(AUDIO): host server = {}", audio.server);
    }
    for bind in &self.manifest.binds {
      let enabled = match bind.kind {
        BindKind::Gpu => enable_gpu,
        BindKind::Audio => enable_audio,
      };
      if !enabled {
        continue;
      }
      log::debug!("CAPSULE: bind {} -> {:?}", bind.path_rel_src, bind.paths_dst);
      let src = self.path_dir_out.join(&bind.path_rel_src);
      for dst in &bind.paths_dst {
        let dst_resolved = self.prepare_dst(&src, dst)?;
        self.args.bind_ro(&src, &dst_resolved);
      }
    }
    Ok(())
  }

  /// Make one bind destination mountable and return the path to bind at.
  fn prepare_dst(&self, path_src: &Path, dst: &str) -> Result<PathBuf> {
    let rel = Path::new(dst.trim_start_matches('/'));
    let name = rel
      .file_name()
      .ok_or_else(|| anyhow!("capsule bind destination '{dst}' has no filename"))?;
    let parent = rel.parent().unwrap_or(Path::new(""));
    let path_dir_parent = crate::internal::fs::Fs::realpath_rooted(self.path_dir_rootfs, parent)
      .with_context(|| format!("preparing capsule bind destination '{dst}'"))?;
    // The sandbox-side destination after parent resolution: no symlinked
    // parents remain for bwrap to traverse.
    let rel_resolved = path_dir_parent
      .strip_prefix(self.path_dir_rootfs)
      .unwrap_or(Path::new(""))
      .join(name);
    let dst_resolved = Path::new(Guest::PATH_DIR_ROOT).join(&rel_resolved);

    let path_final = path_dir_parent.join(name);
    let Ok(meta) = path_final.symlink_metadata() else {
      // Absent: bwrap creates the mountpoint itself.
      return Ok(dst_resolved);
    };
    if meta.file_type().is_dir() || meta.file_type().is_file() {
      return Ok(dst_resolved);
    }
    let path_shadow = self.path_dir_upper.join(&rel_resolved);
    if let Some(parent) = path_shadow.parent() {
      crate::internal::fs::Fs::create_directories(parent)?;
    }
    log::debug!("CAPSULE: shadowing unmountable destination '{}'", dst_resolved.display());
    // The upper may hold the same unmountable entry (a copied-up symlink);
    // the placeholder must replace it, since the merged view prefers the
    // upper entry.
    if path_shadow.symlink_metadata().is_ok() {
      std::fs::remove_file(&path_shadow).with_context(|| format!("clearing '{}'", path_shadow.display()))?;
    }
    if path_src.is_dir() {
      crate::internal::fs::Fs::create_directories(&path_shadow)?;
    } else {
      std::fs::File::create(&path_shadow).with_context(|| format!("shadowing '{}'", path_shadow.display()))?;
    }
    Ok(dst_resolved)
  }

  /// Shared per-arch binds: the captured-libs dir and, when libc was
  /// captured, the matched-pair ld-linux override (host loader bound over
  /// the rootfs's canonical PT_INTERP path); then the composed
  /// `LD_LIBRARY_PATH` — the capsule paths first, then the user's value
  /// from `fim-env add LD_LIBRARY_PATH=...` if any — so a soname present
  /// in both resolves to the capsule's copy. Emitted as a
  /// single --setenv so it overrides whatever the environment application
  /// emitted earlier in the argument list.
  fn shared(&mut self, user_ld_library_path: Option<&str>) {
    let mut ld_parts: Vec<String> = Vec::new();
    for arch in &self.manifest.archs {
      let src = self.path_dir_out.join(&arch.path_dir_lib);
      let dst = Guest::path_dir_flatcapsule_libs(&arch.tuple);
      self.args.bind_ro(&src, &dst);
      ld_parts.push(dst.to_string_lossy().into_owned());
      if let (Some(over), Some(canon)) = (&arch.path_file_ld_linux_override, &arch.path_file_pt_interp_canonical) {
        self.args.bind_ro(Path::new(over), Path::new(canon));
      }
    }
    if !ld_parts.is_empty() {
      let mut ld = ld_parts.join(":");
      if let Some(user_ld) = user_ld_library_path.filter(|s| !s.is_empty()) {
        ld.push(':');
        ld.push_str(user_ld);
      }
      self.args.set_env("LD_LIBRARY_PATH", &ld);
    }
  }
}
