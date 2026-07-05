//! The fixed endpoints a sandbox bind can name, on either side of the
//! boundary. Constants are the uppercase form of the workspace path
//! convention — `PATH_{FILETYPE}_{QUALIFIER}`, plural `PATHS_` for fixed
//! sets.

use crate::internal::env::Env;
use std::path::{Path, PathBuf};

/// Host-side endpoints (bind sources, probes, diagnostics).
pub struct Host;

impl Host {
  pub const PATH_DIR_ROOT: &'static str = "/";
  pub const PATH_DIR_DRI: &'static str = "/dev/dri";
  pub const PATH_DIR_SND: &'static str = "/dev/snd";
  pub const PATH_DEV_DSP: &'static str = "/dev/dsp";
  pub const PATH_DIR_SHM: &'static str = "/dev/shm";
  pub const PATH_DIR_DEV: &'static str = "/dev";
  pub const PATH_DIR_PROC_ASOUND: &'static str = "/proc/asound";
  pub const PATH_DIR_UDEV: &'static str = "/run/udev";
  pub const PATH_SOCKET_DBUS_SYSTEM: &'static str = "/run/dbus/system_bus_socket";
  pub const PATHS_DIR_MEDIA: [&'static str; 3] = ["/media", "/run/media", "/mnt"];
  pub const PATHS_FILE_NETWORK: [&'static str; 4] =
    ["/etc/host.conf", "/etc/hosts", "/etc/nsswitch.conf", "/etc/resolv.conf"];
  pub const PATHS_DEV_INPUT: [&'static str; 2] = ["/dev/input", "/dev/uinput"];
  pub const PATHS_DEV_USB: [&'static str; 2] = ["/dev/bus/usb", "/dev/usb"];
  /// The AppArmor-exempted bwrap copy installed via pkexec.
  pub const PATH_BIN_BWRAP_APPARMOR: &'static str = "/opt/flatimage/bwrap";
  pub const PATH_DIR_APPARMOR: &'static str = "/sys/kernel/security/apparmor";
  pub const PATH_FILE_SYSCTL_USERNS_CLONE: &'static str = "/proc/sys/kernel/unprivileged_userns_clone";
  pub const PATH_FILE_SYSCTL_MAX_USERNS: &'static str = "/proc/sys/user/max_user_namespaces";
  pub const PATH_FILE_SYSCTL_APPARMOR_USERNS: &'static str = "/proc/sys/kernel/apparmor_restrict_unprivileged_userns";

  /// `$XDG_RUNTIME_DIR`, falling back to `/run/user/{uid}`.
  pub fn path_dir_runtime_user() -> PathBuf {
    Env::get("XDG_RUNTIME_DIR")
      .map(PathBuf::from)
      .unwrap_or_else(|_| PathBuf::from(format!("/run/user/{}", nix::unistd::getuid())))
  }

  /// `{runtime_user}/pulse/native` — the PulseAudio socket.
  pub fn path_socket_pulse(path_dir_runtime_user: &Path) -> PathBuf {
    path_dir_runtime_user.join("pulse/native")
  }

  /// `{runtime_user}/pipewire-0` — the PipeWire socket.
  pub fn path_socket_pipewire(path_dir_runtime_user: &Path) -> PathBuf {
    path_dir_runtime_user.join("pipewire-0")
  }

  /// `{runtime_user}/{display}` — the Wayland socket named by
  /// `$WAYLAND_DISPLAY`.
  pub fn path_socket_wayland(path_dir_runtime_user: &Path, display: &str) -> PathBuf {
    path_dir_runtime_user.join(display)
  }

  /// `/dev/sr{i}` and its `/dev/sg{i}` SCSI-generic pair.
  pub fn path_dev_optical(index: u32) -> (PathBuf, PathBuf) {
    (PathBuf::from(format!("/dev/sr{index}")), PathBuf::from(format!("/dev/sg{index}")))
  }

  /// `/proc/{pid}` — the liveness probe for another instance.
  pub fn path_dir_proc(pid: i32) -> PathBuf {
    PathBuf::from(format!("/proc/{pid}"))
  }

  /// `/proc/{pid}/comm` — the process-name probe.
  pub fn path_file_proc_comm(pid: i32) -> PathBuf {
    Self::path_dir_proc(pid).join("comm")
  }
}

/// Guest-side destinations (bind targets inside the sandbox namespace).
pub struct Guest;

impl Guest {
  pub const PATH_DIR_ROOT: &'static str = "/";
  pub const PATH_DIR_TMP: &'static str = "/tmp";
  pub const PATH_DIR_SYS: &'static str = "/sys";
  pub const PATH_DIR_DEV: &'static str = "/dev";
  pub const PATH_DIR_PROC: &'static str = "/proc";
  pub const PATH_FILE_PASSWD: &'static str = "/etc/passwd";
  pub const PATH_FILE_GROUP: &'static str = "/etc/group";
  /// root's home inside the container.
  pub const PATH_DIR_HOME_ROOT: &'static str = "/root";
  pub const PATH_DIR_ALSA_DATA: &'static str = "/usr/share/alsa";
  pub const PATH_DIR_PIPEWIRE_DATA: &'static str = "/usr/share/pipewire";
  pub const PATH_DIR_SOF_TOPOLOGY: &'static str = "/usr/lib/firmware/intel/sof-tplg";
  /// Mount point for the captured per-arch GPU/audio libs.
  pub const PATH_DIR_FLATCAPSULE_LIBS: &'static str = "/usr/lib/flatcapsule";
  /// Mount point for the rewritten Vulkan ICD dir.
  pub const PATH_DIR_VULKAN_ICD: &'static str = "/etc/vulkan/icd.d";

  /// `{PATH_DIR_FLATCAPSULE_LIBS}/{tuple}` — one captured-libs mount per
  /// architecture.
  pub fn path_dir_flatcapsule_libs(tuple: &str) -> PathBuf {
    Path::new(Self::PATH_DIR_FLATCAPSULE_LIBS).join(tuple)
  }

  /// A root-relative manifest path made absolute in the guest.
  pub fn path_absolute(rel: &Path) -> PathBuf {
    Path::new(Self::PATH_DIR_ROOT).join(rel)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn host_endpoints_are_the_documented_system_paths() {
    assert_eq!(Host::PATH_DIR_DRI, "/dev/dri");
    assert_eq!(Host::PATH_SOCKET_DBUS_SYSTEM, "/run/dbus/system_bus_socket");
    assert_eq!(Host::PATH_BIN_BWRAP_APPARMOR, "/opt/flatimage/bwrap");
    assert_eq!(Host::PATHS_DIR_MEDIA, ["/media", "/run/media", "/mnt"]);
    assert_eq!(Host::path_dev_optical(2), (PathBuf::from("/dev/sr2"), PathBuf::from("/dev/sg2")));
    assert_eq!(Host::path_dir_proc(42), PathBuf::from("/proc/42"));
    assert_eq!(Host::path_socket_pulse(Path::new("/run/user/1000")), PathBuf::from("/run/user/1000/pulse/native"));
    assert_eq!(
      Host::path_socket_wayland(Path::new("/run/user/1000"), "wayland-1"),
      PathBuf::from("/run/user/1000/wayland-1")
    );
  }

  #[test]
  fn guest_destinations_pin_the_capsule_and_data_mounts() {
    assert_eq!(
      Guest::path_dir_flatcapsule_libs("x86_64-linux-gnu"),
      PathBuf::from("/usr/lib/flatcapsule/x86_64-linux-gnu")
    );
    assert_eq!(Guest::path_absolute(Path::new("etc/alsa/conf.d/99.conf")), PathBuf::from("/etc/alsa/conf.d/99.conf"));
    assert_eq!(Guest::PATH_DIR_SOF_TOPOLOGY, "/usr/lib/firmware/intel/sof-tplg");
  }
}
