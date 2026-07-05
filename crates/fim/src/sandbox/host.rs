//! The permission binders: each granted permission bit translates into the
//! concrete host-resource binds pushed onto the launch's argument vector.

use super::args::BwrapArgs;
use crate::config::Host;
use crate::internal::env::Env;
use crate::reserved::bitfield::Field;
use crate::reserved::permissions::Permission;
use anyhow::{ensure, Result};
use std::path::{Path, PathBuf};

/// Applies the permission bitfield onto one attempt's [`BwrapArgs`].
pub struct HostBinder<'a> {
  args: &'a mut BwrapArgs,
}

impl<'a> HostBinder<'a> {
  pub fn new(args: &'a mut BwrapArgs) -> HostBinder<'a> {
    HostBinder { args }
  }

  /// Dispatch the permission bitfield to the per-resource binders.
  pub fn apply(&mut self, permissions: &Field<Permission>) -> Result<()> {
    use Permission as P;
    let has = |p: P| permissions.contains(p);
    if has(P::Home)? {
      self.home()?;
    }
    if has(P::Media)? {
      self.media();
    }
    if has(P::Audio)? {
      self.audio();
    }
    if has(P::Wayland)? {
      self.wayland();
    }
    if has(P::Xorg)? {
      self.xorg();
    }
    if has(P::DbusUser)? {
      self.dbus_user();
    }
    if has(P::DbusSystem)? {
      self.dbus_system();
    }
    if has(P::Udev)? {
      self.udev();
    }
    if has(P::Input)? {
      self.input();
    }
    if has(P::Usb)? {
      self.usb();
    }
    if has(P::Network)? {
      self.network();
    }
    if has(P::Shm)? {
      self.shm();
    }
    if has(P::Optical)? {
      self.optical();
    }
    if has(P::Dev)? {
      self.dev();
    }
    if has(P::Gpu)? {
      self.gpu();
    }
    Ok(())
  }

  /// Bind the host `$HOME` into the guest. Skipped when running as root —
  /// root's home is `/root` inside the container, not the host user's.
  fn home(&mut self) -> Result<()> {
    log::debug!("PERM(HOME)");
    if self.args.is_root() {
      return Ok(());
    }
    let home = PathBuf::from(Env::get("HOME")?);
    ensure!(home.is_absolute(), "HOME must be an absolute path, got {}", home.display());
    self.args.bind_rw(&home, &home);
    Ok(())
  }

  /// Bind the host media directories (`/media`, `/run/media`, `/mnt`).
  fn media(&mut self) {
    log::debug!("PERM(MEDIA)");
    for p in Host::PATHS_DIR_MEDIA {
      self.args.bind_rw(Path::new(p), Path::new(p));
    }
  }

  /// Bind audio sockets and devices: the PulseAudio and PipeWire sockets
  /// under `XDG_RUNTIME_DIR`, plus the ALSA/OSS device nodes.
  fn audio(&mut self) {
    log::debug!("PERM(AUDIO)");
    let xdg = Host::path_dir_runtime_user();
    let pulse = Host::path_socket_pulse(&xdg);
    self.args.bind_rw(&pulse, &pulse);
    self.args.set_env("PULSE_SERVER", &format!("unix:{}", pulse.display()));
    let pipewire = Host::path_socket_pipewire(&xdg);
    self.args.bind_rw(&pipewire, &pipewire);
    self
      .args
      .bind_dev(Path::new(Host::PATH_DEV_DSP), Path::new(Host::PATH_DEV_DSP));
    self
      .args
      .bind_rw(Path::new(Host::PATH_DIR_SND), Path::new(Host::PATH_DIR_SND));
    self
      .args
      .bind_rw(Path::new(Host::PATH_DIR_PROC_ASOUND), Path::new(Host::PATH_DIR_PROC_ASOUND));
  }

  /// Bind the Wayland socket; requires `WAYLAND_DISPLAY` to be set.
  fn wayland(&mut self) {
    log::debug!("PERM(WAYLAND)");
    let Ok(display) = Env::get("WAYLAND_DISPLAY") else {
      log::error!("WAYLAND_DISPLAY is undefined");
      return;
    };
    let socket = Host::path_socket_wayland(&Host::path_dir_runtime_user(), &display);
    self.args.bind_rw(&socket, &socket);
    self.args.set_env("WAYLAND_DISPLAY", &display);
  }

  /// Bind the X11 authority file; requires `DISPLAY` and `XAUTHORITY`.
  fn xorg(&mut self) {
    log::debug!("PERM(XORG)");
    let Ok(display) = Env::get("DISPLAY") else {
      log::error!("DISPLAY is undefined");
      return;
    };
    let Ok(xauthority) = Env::get("XAUTHORITY") else {
      log::error!("XAUTHORITY is undefined");
      return;
    };
    self.args.bind_ro(Path::new(&xauthority), Path::new(&xauthority));
    self.args.set_env("XAUTHORITY", &xauthority);
    self.args.set_env("DISPLAY", &display);
  }

  /// Bind the D-Bus user session bus; requires `DBUS_SESSION_BUS_ADDRESS`.
  fn dbus_user(&mut self) {
    log::debug!("PERM(DBUS_USER)");
    let Ok(addr) = Env::get("DBUS_SESSION_BUS_ADDRESS") else {
      log::error!("DBUS_SESSION_BUS_ADDRESS is undefined");
      return;
    };
    // Extract the socket path from the address: an entry like
    // `unix:path=/run/user/1000/bus,guid=...` keeps everything from the
    // first `/` up to the first `,`.
    let mut path = addr.clone();
    if let Some(pos) = path.find('/') {
      path.drain(..pos);
    }
    if let Some(pos) = path.find(',') {
      path.truncate(pos);
    }
    self.args.set_env("DBUS_SESSION_BUS_ADDRESS", &addr);
    self.args.bind_rw(Path::new(&path), Path::new(&path));
  }

  /// Bind the D-Bus system bus socket.
  fn dbus_system(&mut self) {
    log::debug!("PERM(DBUS_SYSTEM)");
    let p = Path::new(Host::PATH_SOCKET_DBUS_SYSTEM);
    self.args.bind_rw(p, p);
  }

  /// Bind the udev runtime directory (`/run/udev`).
  fn udev(&mut self) {
    log::debug!("PERM(UDEV)");
    let p = Path::new(Host::PATH_DIR_UDEV);
    self.args.bind_rw(p, p);
  }

  /// Bind input devices (`/dev/input`, `/dev/uinput`).
  fn input(&mut self) {
    log::debug!("PERM(INPUT)");
    for p in Host::PATHS_DEV_INPUT {
      self.args.bind_dev(Path::new(p), Path::new(p));
    }
  }

  /// Bind USB devices (`/dev/bus/usb`, `/dev/usb`).
  fn usb(&mut self) {
    log::debug!("PERM(USB)");
    for p in Host::PATHS_DEV_USB {
      self.args.bind_dev(Path::new(p), Path::new(p));
    }
  }

  /// Bind the host's network configuration files read-only.
  fn network(&mut self) {
    log::debug!("PERM(NETWORK)");
    for p in Host::PATHS_FILE_NETWORK {
      self.args.bind_ro(Path::new(p), Path::new(p));
    }
  }

  /// Bind POSIX shared memory (`/dev/shm`).
  fn shm(&mut self) {
    log::debug!("PERM(SHM)");
    let p = Path::new(Host::PATH_DIR_SHM);
    self.args.bind_dev(p, p);
  }

  /// Bind optical drives (`/dev/sr*` CD/DVD nodes and their `/dev/sg*`
  /// SCSI-generic pairs), stopping at the first index with neither node.
  fn optical(&mut self) {
    log::debug!("PERM(OPTICAL)");
    for i in 0..256 {
      let (sr, sg) = Host::path_dev_optical(i);
      let (sr_e, sg_e) = (sr.exists(), sg.exists());
      if !sr_e && !sg_e {
        break;
      }
      if sr_e {
        self.args.bind_dev(&sr, &sr);
      }
      if sg_e {
        self.args.bind_dev(&sg, &sg);
      }
    }
  }

  /// Bind the entire host `/dev`.
  fn dev(&mut self) {
    log::debug!("PERM(DEV)");
    let p = Path::new(Host::PATH_DIR_DEV);
    self.args.bind_dev(p, p);
  }

  /// Bind GPU device nodes: `/dev/dri` plus the NVIDIA nodes
  /// (`/dev/nvidiactl`, `/dev/nvidia-uvm`, `/dev/nvidia0`, …). Driver
  /// userspace is the capsule's concern (`fim-capsule add gpu`), not the
  /// permission's.
  fn gpu(&mut self) {
    log::debug!("PERM(GPU)");
    self
      .args
      .bind_dev(Path::new(Host::PATH_DIR_DRI), Path::new(Host::PATH_DIR_DRI));
    for entry in std::fs::read_dir(Host::PATH_DIR_DEV).into_iter().flatten().flatten() {
      let path = entry.path();
      if entry.file_name().to_string_lossy().contains("nvidia") {
        self.args.bind_dev(&path, &path);
      }
    }
  }
}
