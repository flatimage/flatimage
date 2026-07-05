//! Host-driver capsules at launch: the flatcapsule manifest (mirrors
//! `flatcapsule/src/manifest.rs`), resolved fresh on every launch and
//! translated into bwrap binds.

use super::args::BwrapArgs;
use crate::config::Guest;
use crate::internal::process::Subprocess;
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::path::Path;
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
  /// Sandbox-side `spa-0.2/` paths the captured SPA plugin tree is bound
  /// at, in priority order.
  #[serde(default)]
  pub paths_dir_spa_plugin_aliases: Vec<String>,
  /// Sandbox-side `alsa-lib/` paths the captured ALSA bridge plugin tree
  /// is bound at, in priority order.
  #[serde(default)]
  pub paths_dir_alsa_plugin_aliases: Vec<String>,
}

/// Top-level flatcapsule manifest. The audio fields and `audio_server` are
/// present iff `flatcapsule generate` ran with `--kind` covering audio
/// (`audio` or `all`).
#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
  /// One entry per captured architecture: single-element on a single-arch
  /// rootfs, multi-element on multilib.
  pub archs: Vec<ArchManifest>,
  /// Relative path under the cache dir to the rewritten Vulkan ICD
  /// directory; an empty string means flatcapsule did not rewrite the
  /// host's ICDs — the rootfs's own are kept.
  #[serde(default)]
  pub path_dir_vulkan_icd: String,
  /// Relative path to the alsa.conf.d redirect file (e.g.
  /// `etc/alsa/conf.d/99-pipewire-default.conf` on a PipeWire host, or
  /// `50-pulseaudio.conf` on a PulseAudio host).
  #[serde(default, deserialize_with = "de_opt_nonempty")]
  pub path_file_alsa_config: Option<String>,
  /// Relative subdirectory under each arch's lib dir holding the captured
  /// ALSA bridge plugins (`libasound_module_pcm_pipewire.so` and friends).
  #[serde(default, deserialize_with = "de_opt_nonempty")]
  pub path_dir_alsa_plugin: Option<String>,
  /// Relative subdirectory holding the captured PipeWire SPA support
  /// plugins (`libspa-support.so`, `libspa-dbus.so`, `libspa-journal.so`).
  #[serde(default, deserialize_with = "de_opt_nonempty")]
  pub path_dir_spa_plugin: Option<String>,
  /// Relative path to the mirrored ALSA data tree (typically
  /// `share/alsa`): the host's UCM configs as symlinks pointing back at
  /// the host through the launcher's host-bind prefix.
  #[serde(default, deserialize_with = "de_opt_nonempty")]
  pub path_dir_alsa_data: Option<String>,
  /// Relative path to the mirrored PipeWire client config tree (typically
  /// `share/pipewire`): `client.conf`, `client-rt.conf`, `jack.conf`,
  /// `pulse.conf`, etc.
  #[serde(default, deserialize_with = "de_opt_nonempty")]
  pub path_dir_pipewire_data: Option<String>,
  /// Relative path to the mirrored SOF firmware topology directory
  /// (typically `lib/firmware/intel/sof-tplg`), used by Intel laptops
  /// with on-die DSPs.
  #[serde(default, deserialize_with = "de_opt_nonempty")]
  pub path_dir_alsa_topology: Option<String>,
  /// Sound server label as detected by flatcapsule: `pipewire`,
  /// `pulseaudio`, or `alsa-only`.
  #[serde(default, deserialize_with = "de_opt_nonempty")]
  pub audio_server: Option<String>,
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
}

impl<'a> CapsuleBinder<'a> {
  pub fn new(args: &'a mut BwrapArgs, manifest: &'a Manifest, path_dir_out: &'a Path) -> CapsuleBinder<'a> {
    CapsuleBinder {
      args,
      manifest,
      path_dir_out,
    }
  }

  /// Apply the shared per-arch binds, then the enabled kinds. The shared
  /// binds happen once here because every captured library — GPU lib,
  /// audio client lib, ALSA bridge plugin — lives under the same per-arch
  /// lib tree; sharing them avoids double-binding when both GPU and audio
  /// are active.
  pub fn apply(&mut self, enable_gpu: bool, enable_audio: bool, user_ld_library_path: Option<&str>) {
    self.shared(user_ld_library_path);
    if enable_gpu {
      self.gpu();
    }
    if enable_audio {
      self.audio();
    }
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

  /// GPU-specific portion of the manifest: bind the rewritten Vulkan ICD
  /// directory when one was emitted. An empty `path_dir_vulkan_icd` means
  /// no host ICDs could be captured — the rootfs's own `/etc/vulkan/icd.d`
  /// is left in place.
  fn gpu(&mut self) {
    log::debug!("CAPSULE(GPU)");
    if !self.manifest.path_dir_vulkan_icd.is_empty() {
      let src = self.path_dir_out.join(&self.manifest.path_dir_vulkan_icd);
      self.args.bind_ro(&src, Path::new(Guest::PATH_DIR_VULKAN_ICD));
    }
  }

  /// Audio-specific portion of the manifest: the host's plugin trees and
  /// configuration data, bound on top of the shared per-arch lib binds.
  fn audio(&mut self) {
    log::debug!("CAPSULE(AUDIO)");
    if let Some(server) = &self.manifest.audio_server {
      log::debug!("CAPSULE(AUDIO): host server = {server}");
    }
    // PipeWire SPA support plugins — libpipewire dlopens
    // `<SPA_PLUGIN_DIR>/support/libspa-support.so` (and friends) at
    // process startup. The host's libpipewire was compiled with a
    // LIBDIR-derived SPA_PLUGIN_DIR that varies per distro
    // (Debian/Ubuntu: /usr/lib/<tuple>/spa-0.2; Arch/Alpine:
    // /usr/lib/spa-0.2; Fedora/RHEL: /usr/lib64/spa-0.2), and 32-bit
    // Wine through libpipewire(i386) needs /usr/lib32/spa-0.2. Binding
    // the captured per-arch spa-0.2 tree at every alias the manifest
    // lists lets libpipewire find the plugins via its own compile-time
    // default regardless of which distro built it and which arch is
    // running. Setting SPA_PLUGIN_DIR instead would break multilib: the
    // env var is single-valued, so a 32-bit process would inherit the
    // 64-bit path and try to load wrong-class ELFs.
    if let Some(spa) = &self.manifest.path_dir_spa_plugin {
      for arch in &self.manifest.archs {
        let src = self.path_dir_out.join(&arch.path_dir_lib).join(spa);
        if !src.exists() {
          continue;
        }
        for dst in &arch.paths_dir_spa_plugin_aliases {
          self.args.bind_ro(&src, Path::new(dst));
        }
      }
    }
    // ALSA bridge plugins — same shape and same multilib reasoning as
    // the SPA bind above: libasound's LIBDIR-derived ALSA_PLUGIN_DIR
    // default varies per distro, so the captured alsa-lib tree is bound
    // at every per-arch alias instead of setting the single-valued env.
    if let Some(alsa) = &self.manifest.path_dir_alsa_plugin {
      for arch in &self.manifest.archs {
        let src = self.path_dir_out.join(&arch.path_dir_lib).join(alsa);
        if !src.exists() {
          continue;
        }
        for dst in &arch.paths_dir_alsa_plugin_aliases {
          self.args.bind_ro(&src, Path::new(dst));
        }
      }
    }
    // alsa.conf.d redirect — points pcm.!default at the bridge plugin.
    // Bound as a single file (not the whole conf.d dir) so any other
    // redirects the rootfs ships in /etc/alsa/conf.d (custom dmix, JACK
    // overrides, distro defaults) survive — a dir-bind would mask them.
    if let Some(conf) = &self.manifest.path_file_alsa_config {
      self
        .args
        .bind_ro(&self.path_dir_out.join(conf), &Guest::path_absolute(Path::new(conf)));
    }
    // ALSA UCM/cards/data tree — the host's per-card configs.
    if let Some(data) = &self.manifest.path_dir_alsa_data {
      self
        .args
        .bind_ro(&self.path_dir_out.join(data), Path::new(Guest::PATH_DIR_ALSA_DATA));
    }
    // PipeWire client config tree — client.conf (and friends) that
    // libpipewire reads at startup. Without it, every libpipewire-using
    // process logs `pw.conf: can't load config client.conf` and fails to
    // initialise; the mirror is version-locked to the captured library.
    if let Some(data) = &self.manifest.path_dir_pipewire_data {
      self
        .args
        .bind_ro(&self.path_dir_out.join(data), Path::new(Guest::PATH_DIR_PIPEWIRE_DATA));
    }
    // SOF DSP firmware topology — Intel laptops with on-die DSPs.
    if let Some(topo) = &self.manifest.path_dir_alsa_topology {
      self
        .args
        .bind_ro(&self.path_dir_out.join(topo), Path::new(Guest::PATH_DIR_SOF_TOPOLOGY));
    }
  }
}
