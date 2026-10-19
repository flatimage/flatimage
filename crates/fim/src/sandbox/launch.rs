//! The launch lifecycle: [`Launch`] drives one sandbox run, assembling one
//! [`BwrapArgs`] per attempt.

use crate::config::{FlatImage, Fuse, Guest, Host, Portal};
use crate::filesystems::controller::Controller;
use crate::filesystems::registry::Registry;
use crate::internal::env::Env;
use crate::internal::fs::DirGuard;
use crate::internal::payload::Payload;
use crate::internal::process::Subprocess;
use crate::portal;
use crate::reserved::capsules::Capsule;
use crate::reserved::environment::EnvironmentSlot;
use crate::reserved::overlay::OverlayType;
use crate::reserved::sandbox::Sandbox;
use crate::reserved::unshare::Unshare;
use crate::reserved::Store;
use crate::sandbox::args::BwrapArgs;
use crate::sandbox::capsule::{CapsuleBinder, Manifest};
use crate::sandbox::host::HostBinder;
use crate::sandbox::runtime::BwrapRuntime;
use crate::sandbox::types::Overlay;
use crate::sandbox::user::User;
use anyhow::{ensure, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// One bwrap attempt's result: a final exit code, or the SYS_mount +
/// builtin-overlay signal that tells [`Launch::start`] to switch the backend
/// to unionfs, remount, and retry once.
enum RunOutcome {
  Exit(i32),
  RetryUnionfs,
}

/// One sandbox run: assembles the bwrap invocation from the stored
/// settings and drives it to exit.
pub struct Launch<'a> {
  fim: &'a mut FlatImage,
  uid_override: Option<u32>,
  gid_override: Option<u32>,
}

impl<'a> Launch<'a> {
  pub fn new(fim: &'a mut FlatImage, uid_override: Option<u32>, gid_override: Option<u32>) -> Launch<'a> {
    Launch {
      fim,
      uid_override,
      gid_override,
    }
  }

  /// Run the lifecycle and the bwrap process; on a `SYS_mount` failure
  /// with the builtin overlay the whole mount-and-assemble sequence
  /// retries once with unionfs.
  pub fn start(&mut self, program: &Path, args: &[String]) -> Result<i32> {
    let sandbox = Store::new(&self.fim.paths.bin.path_bin_self).sandbox().resolve()?;
    if sandbox == Sandbox::None && self.fim.config.fuse.overlay_type == OverlayType::Builtin {
      log::warn!("sandbox 'none' cannot merge inside the sandbox, falling back to unionfs");
      self.fim.config.fuse.overlay_type = OverlayType::Unionfs;
    }

    {
      let store = Store::new(&self.fim.paths.bin.path_bin_self);
      let reconciler = crate::desktop::Reconciler::new(&store, &self.fim.paths.scratch, self.fim.flags.is_notify);
      if let Err(e) = reconciler.apply() {
        log::warn!("Could not perform desktop integration: {e:#}");
      }
    }

    if let Err(e) = crate::internal::kernel::Kernel::module_loaded("fuse") {
      log::warn!("'fuse' module might not be loaded: {e}");
    }
    Env::search_path("fusermount3").context("Could not find 'fusermount3'")?;

    // Refuse a concurrent instance on this data dir. Order matters:
    // register first (a checker that registers after the check lets two
    // racers both see an empty registry), wait for other live instances,
    // then sweep the stale entries left by crashed or killed instances.
    // The guard is declared before the controller so at scope exit the
    // controller drops first (unmount + janitor SIGTERM), then the guard
    // removes work/<pid>. The registry itself stays inside the block: it
    // borrows the config, which the lifecycle later mutates.
    let _registration = if sandbox == Sandbox::Bwrap {
      let registry = Registry::new(&self.fim.paths.dir);
      let registration = registry.register()?;
      registry.wait_idle_env()?;
      registry.sweep();
      Some(registration)
    } else {
      None
    };

    if self.fim.flags.is_casefold && self.fim.config.fuse.overlay_type == OverlayType::Builtin {
      log::warn!("casefold cannot be used with builtin overlay, falling back to unionfs");
      self.fim.config.fuse.overlay_type = OverlayType::Unionfs;
    }

    self.fim.logs.materialize()?;

    if sandbox == Sandbox::None {
      self.fim.config.fuse.path_dir_work = self.fim.paths.scratch.path_dir_work();
    }
    let _work = match sandbox {
      Sandbox::Bwrap => None,
      Sandbox::None => Some(DirGuard::create(&self.fim.config.fuse.path_dir_work)?),
    };

    // One iteration per overlay backend: the second iteration exists
    // only for the SYS_mount fallback onto unionfs, which RunOutcome
    // bounds (it is signalled only while the backend is builtin).
    loop {
      let controller = Controller::new(&self.fim.logs.filesystems, &self.fim.config.fuse, &self.fim.name_root_active)?;

      // Every mounted layer — including mount layers grafted under the
      // active root — feeds the root overlay; this list drives root
      // resolution and the overlay assembly.
      let layers_mounted = self.fim.config.fuse.paths_overlay_lower(&self.fim.name_root_active);

      if sandbox == Sandbox::None {
        let store = Store::new(&self.fim.paths.bin.path_bin_self);
        let mut command = Command::new(program);
        command.args(args);
        for entry in store.environment().entries().unwrap_or_default() {
          if let Some((key, value)) = entry.split_once('=') {
            command.env(key, value);
          }
        }
        let code = Subprocess::run(&mut command);
        drop(controller);
        return code;
      }

      let bwrap_args = self.assemble(&layers_mounted)?;

      let _hb_host = portal::heartbeat::Heartbeat::start(&self.fim.config.daemon.host.path_fifo_heartbeat)?;
      let _hb_guest = portal::heartbeat::Heartbeat::start(&self.fim.config.daemon.guest.path_fifo_heartbeat)?;
      self
        .fim
        .config
        .daemon
        .host
        .spawn(&self.fim.logs.daemon_host)
        .context("Could not start portal daemon")?;

      match self.run(bwrap_args, program, args)? {
        RunOutcome::Exit(code) => return Ok(code),
        RunOutcome::RetryUnionfs => {
          log::warn!("Bwrap failed SYS_mount, retrying with fuse-unionfs...");
          self.fim.config.fuse.overlay_type = OverlayType::Unionfs;
          drop(controller);
        }
      }
    }
  }

  /// Assemble one attempt's argument vector: user identity, stored
  /// environment, system bindings + portal, permissions, capsules, custom
  /// bindings, unshares, the read-only host mount, and the leading overlay
  /// or root bind — in the exact order the arguments must reach bwrap.
  fn assemble(&mut self, layers_mounted: &[PathBuf]) -> Result<BwrapArgs> {
    let store = Store::new(&self.fim.paths.bin.path_bin_self);
    let mut args = BwrapArgs::new();

    let path_dir_root = self
      .fim
      .config
      .fuse
      .root_view(&self.fim.name_root_active, layers_mounted);
    log::debug!("Sandbox root: {}", path_dir_root.display());
    if layers_mounted.is_empty() {
      // The hint's `fim-root init` shape is stale; the current command
      // is `fim-root builder`.
      ensure!(
        Fuse::is_root_populated(&path_dir_root),
        "Root '{name}' is empty. Re-initialize with: fim-root init --from <distro:release> install <packages>",
        name = self.fim.name_root_active
      );
    }

    let user = User::resolve(&store, &self.fim.paths, self.uid_override, self.gid_override)?;
    args.set_uid_gid(user.id.uid, user.id.gid);
    args.set_env("USER", &user.name);
    args.set_env("HOME", &user.path_dir_home.to_string_lossy());
    args.set_env("SHELL", &user.path_file_shell.to_string_lossy());
    Env::set("BASHRC_FILE", user.path_file_bashrc.to_string_lossy());

    // Emit a `--setenv` for every `KEY=VALUE` stored in the binary.
    for var in store.environment().entries().unwrap_or_default() {
      log::info!("ENV: {var}");
      if let Some((k, v)) = var.split_once('=') {
        args.set_env(k, v);
      }
    }

    self.setup(&mut args, layers_mounted)?;

    let runtime_host = self.fim.paths.dir.path_dir_runtime_host.clone();
    HostBinder::new(&mut args).apply(&store.permissions())?;

    self.apply_capsules(&store, &mut args, layers_mounted)?;

    // Apply the custom bind mounts from the binary's reserved space,
    // shell-expanding each source and destination path.
    for bind in store.bindings().read().context("read bindings")? {
      let src = PathBuf::from(
        Env::expand(&bind.src.to_string_lossy()).unwrap_or_else(|_| bind.src.to_string_lossy().into_owned()),
      );
      let dst = PathBuf::from(
        Env::expand(&bind.dst.to_string_lossy()).unwrap_or_else(|_| bind.dst.to_string_lossy().into_owned()),
      );
      match bind.kind {
        crate::reserved::bindings::BindType::Ro => args.bind_ro(&src, &dst),
        crate::reserved::bindings::BindType::Rw => args.bind_rw(&src, &dst),
        crate::reserved::bindings::BindType::Dev => args.bind_dev(&src, &dst),
      }
    }

    // Translate the unshare bitfield from the binary's reserved space
    // into the corresponding `--unshare-*` flags.
    let unshare_field = store.unshare();
    for (flag, variant, label) in [
      ("--unshare-user-try", Unshare::User, "USER"),
      ("--unshare-ipc", Unshare::Ipc, "IPC"),
      ("--unshare-pid", Unshare::Pid, "PID"),
      ("--unshare-net", Unshare::Net, "NET"),
      ("--unshare-uts", Unshare::Uts, "UTS"),
      ("--unshare-cgroup-try", Unshare::Cgroup, "CGROUP"),
    ] {
      if unshare_field.contains(variant)? {
        log::debug!("UNSHARE({label})");
        args.push(&[flag]);
      }
    }

    args.bind_ro(Path::new(Host::PATH_DIR_ROOT), &runtime_host);

    // Overlay or root bind: the native overlay replaces the plain
    // `--bind <root> /` when committed layers carry the active root.
    match self.native_overlay(layers_mounted)? {
      Some(overlay) => args.prepend_overlay(&overlay),
      None => args.prepend_root_bind(&path_dir_root),
    }

    Ok(args)
  }

  /// Sandbox preparation: system bindings, `XDG_RUNTIME_DIR`, and the
  /// portal configuration.
  fn setup(&mut self, args: &mut BwrapArgs, _layers_mounted: &[PathBuf]) -> Result<()> {
    args.host_env("TERM=xterm");
    args.push(&["--dev", Guest::PATH_DIR_DEV, "--proc", Guest::PATH_DIR_PROC]);
    args.push(&["--bind", Guest::PATH_DIR_TMP, Guest::PATH_DIR_TMP]);
    args.push(&["--bind", Guest::PATH_DIR_SYS, Guest::PATH_DIR_SYS]);
    args.push(&["--bind-try", Guest::PATH_FILE_GROUP, Guest::PATH_FILE_GROUP]);
    // The generated passwd file is a rw binding because some package
    // managers try to update it.
    let passwd = self.fim.paths.file.path_file_passwd.to_string_lossy().into_owned();
    args.push(&["--bind-try", &passwd, Guest::PATH_FILE_PASSWD]);

    let xdg = Host::path_dir_runtime_user().to_string_lossy().into_owned();
    log::info!("XDG_RUNTIME_DIR: {xdg}");
    args.set_env("XDG_RUNTIME_DIR", &xdg);

    self.setup_portal(args)?;
    ensure!(self.fim.paths.bin.path_bin_portal_daemon.exists(), "Missing portal daemon binary");
    Ok(())
  }

  /// Serialize the portal configuration into the sandbox environment
  /// (`FIM_DISPATCHER_CFG`, `FIM_DAEMON_CFG`, `FIM_DAEMON_LOG`).
  fn setup_portal(&self, args: &mut BwrapArgs) -> Result<()> {
    let dispatcher = Portal::new(&self.fim.paths.dir).dispatcher(
      self.fim.pid,
      portal::daemon::Mode::Host,
      &self.fim.logs.dispatcher,
    )?;
    args.set_env("FIM_DISPATCHER_CFG", &dispatcher.to_json()?);
    args.set_env("FIM_DAEMON_CFG", &self.fim.config.daemon.guest.to_json()?);
    args.set_env("FIM_DAEMON_LOG", &self.fim.logs.daemon_guest.to_json()?);
    Ok(())
  }

  /// The native overlay for multi-root (BUILTIN only): collect the active
  /// root's directory from every mounted layer; when at least one exists
  /// the launch uses bwrap --overlay (layers as sources, upper as the
  /// writable branch) instead of a plain root bind.
  fn native_overlay(&self, layers_mounted: &[PathBuf]) -> Result<Option<Overlay>> {
    if self.fim.config.fuse.overlay_type != OverlayType::Builtin || layers_mounted.is_empty() {
      return Ok(None);
    }
    let name = &self.fim.name_root_active;
    let mut layers_root = Vec::new();
    for layer in layers_mounted {
      let root_in_layer = Fuse::path_dir_root_in_layer(layer, name);
      if root_in_layer.exists() {
        layers_root.push(root_in_layer);
      }
    }
    let upper_root = self.fim.config.fuse.path_dir_root_in_upper(name);
    ensure!(!layers_root.is_empty() || upper_root.exists(), "Root '{name}' not found in any layer or upper directory");
    if layers_root.is_empty() {
      return Ok(None);
    }
    Ok(Some(Overlay {
      vec_path_dir_layer: layers_root,
      path_dir_upper: upper_root,
      path_dir_work: self.fim.config.fuse.path_dir_work.clone(),
    }))
  }

  /// Resolve the enabled capsules and translate the manifest into binds.
  /// Every launch reruns flatcapsule (no on-disk caching), so driver,
  /// sound-server, or host-package changes never produce stale binds.
  fn apply_capsules(&self, store: &Store, args: &mut BwrapArgs, layers_mounted: &[PathBuf]) -> Result<()> {
    let field = store.capsules();
    let enable_gpu = field.contains(Capsule::Gpu)?;
    let enable_audio = field.contains(Capsule::Audio)?;
    if !enable_gpu && !enable_audio {
      return Ok(());
    }
    let path_dir_out = self.fim.paths.dir.path_dir_capsule_out(&self.fim.name_root_active);
    // flatcapsule scans the rootfs from the host before bwrap runs; the
    // fuse config picks the view a host-side reader can actually see.
    let path_dir_rootfs = self
      .fim
      .config
      .fuse
      .root_view_for_capsule(&self.fim.name_root_active, layers_mounted);
    let manifest = Manifest::resolve(
      &self.fim.paths.bin.path_bin_flatcapsule,
      &path_dir_out,
      &path_dir_rootfs,
      &self.fim.paths.dir.path_dir_runtime_host,
      &self.fim.logs.sandbox.path_file_capsule,
    )
    .context("CAPSULE failed to resolve manifest")?;

    let user_env = EnvironmentSlot::to_map(&store.environment().entries().unwrap_or_default());
    let user_ld = user_env.get("LD_LIBRARY_PATH").map(|s| s.as_str());
    let path_dir_upper = self.fim.paths.dir.path_dir_root(&self.fim.name_root_active);
    CapsuleBinder::new(args, &manifest, &path_dir_out, &path_dir_rootfs, &path_dir_upper)
      .apply(enable_gpu, enable_audio, user_ld)
      .context("CAPSULE failed to prepare binds")?;
    Ok(())
  }

  /// Launch the bwrap process and classify its outcome: a `SYS_mount`
  /// failure under the builtin overlay reports
  /// [`RunOutcome::RetryUnionfs`], everything else exits with the child's
  /// code (125 when bwrap could not run at all).
  fn run(&mut self, args: BwrapArgs, program: &Path, argv: &[String]) -> Result<RunOutcome> {
    let bash = Env::search_path("bash")?;
    let bwrap = Env::search_path("bwrap")?;
    let bwrap = BwrapRuntime::resolve(&bwrap, &self.fim.logs.sandbox.path_file_apparmor)?;

    // Error pipe — bwrap writes <syscall,errno> on failure.
    let mut fds = [0i32; 2];
    ensure!(unsafe { libc::pipe(fds.as_mut_ptr()) } == 0, "could not open bwrap error pipe");
    let (rfd, wfd) = (fds[0], fds[1]);
    unsafe {
      let flags = libc::fcntl(rfd, libc::F_GETFL, 0);
      libc::fcntl(rfd, libc::F_SETFL, flags | libc::O_NONBLOCK);
    }

    // Inside the sandbox: start the guest portal daemon in the
    // background, then run the requested program.
    let inner = format!(
      r#"&>/dev/null nohup "{}" & disown; "{}" "$@""#,
      self.fim.paths.bin.path_bin_portal_daemon.display(),
      program.display()
    );
    let (bwrap_args, env) = args.into_parts();
    let mut cmd = Command::new(&bash);
    cmd
      .arg("-c")
      .arg(format!(r#""{}" "$@""#, bwrap.display()))
      .arg("--")
      .arg("--error-fd")
      .arg(wfd.to_string())
      .args(&bwrap_args)
      .arg(&bash)
      .arg("-c")
      .arg(inner)
      .arg("--")
      .args(argv);
    for entry in &env {
      if let Some((k, v)) = entry.split_once('=') {
        cmd.env(k, v);
      }
    }
    let code = Subprocess::run(&mut cmd).unwrap_or(125);

    // Read the syscall/errno bwrap may have reported.
    let mut syscall_nr: i32 = -1;
    let mut errno_nr: i32 = -1;
    unsafe {
      libc::read(rfd, &mut syscall_nr as *mut i32 as *mut libc::c_void, 4);
      libc::read(rfd, &mut errno_nr as *mut i32 as *mut libc::c_void, 4);
      libc::close(rfd);
      libc::close(wfd);
    }
    // SYS_mount fallback — retry the whole mount-and-assemble sequence
    // with unionfs.
    if self.fim.config.fuse.overlay_type == OverlayType::Builtin && syscall_nr as i64 == libc::SYS_mount {
      log::warn!("Bwrap failed syscall '{syscall_nr}' with errno '{errno_nr}'");
      return Ok(RunOutcome::RetryUnionfs);
    }
    if errno_nr > 0 {
      log::error!("Bwrap failed syscall '{syscall_nr}' with errno '{errno_nr}'");
    }
    Ok(RunOutcome::Exit(code))
  }
}
