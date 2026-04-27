/**
 * @file sandbox.hpp
 * @author Ruan Formigoni
 * @brief Abstract sandbox backend for containerized execution
 *
 * Defines the abstract Sandbox class that provides shared infrastructure
 * for sandboxed execution. Concrete backends (Bwrap, chroot, systemd-nspawn)
 * inherit from this and override run(), using the protected helper methods
 * for common operations like filesystem mounting, permission application, etc.
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <filesystem>
#include <optional>
#include <ranges>
#include <regex>
#include <unistd.h>

#include "../config.hpp"
#include "../db/bind.hpp"
#include "../db/env.hpp"
#include "../db/portal/daemon.hpp"
#include "../db/portal/dispatcher.hpp"
#include "../filesystems/controller.hpp"
#include "../filesystems/utils.hpp"
#include "../lib/env.hpp"
#include "../lib/linux.hpp"
#include "../lib/log.hpp"
#include "../macro.hpp"
#include "../portal/portal.hpp"
#include "../reserved/permissions.hpp"
#include "../reserved/unshare.hpp"
#include "../std/expected.hpp"
#include "../parser/cmd/bind.hpp"
#include "../parser/cmd/desktop.hpp"

/**
 * @namespace ns_sandbox
 * @brief Sandbox backend abstraction layer
 *
 * Provides an abstract interface for sandbox backends. The base Sandbox class
 * offers protected helper methods for shared infrastructure (filesystem mounting,
 * root resolution, permission dispatch, portal IPC). Concrete backends override
 * run() and compose these helpers as needed.
 */
namespace ns_sandbox
{

namespace
{

namespace fs = std::filesystem;

} // namespace

namespace ns_dispatcher = ns_db::ns_portal::ns_dispatcher;
namespace ns_daemon = ns_db::ns_portal::ns_daemon;

/**
 * @brief Configuration for sandbox creation
 */
struct Config
{
  ns_config::FlatImage& fim;
  ns_filesystems::ns_controller::Config& fuse;
  std::optional<mode_t> uid_override;
  std::optional<mode_t> gid_override;
};

/**
 * @brief Abstract sandbox backend
 *
 * Provides shared infrastructure as protected helper methods. Concrete backends
 * override run() and call these helpers to compose their execution flow.
 */
class Sandbox
{
  protected:
    /**
     * @name Abstract primitives
     * @brief Backend-specific operations that each sandbox implementation must provide
     * @{
     */
    virtual void bind_path_ro(fs::path const& src, fs::path const& dst) = 0;
    virtual void bind_path_rw(fs::path const& src, fs::path const& dst) = 0;
    virtual void bind_device(fs::path const& src, fs::path const& dst) = 0;
    virtual void set_env(std::string const& key, std::string const& value) = 0;
    virtual void set_uid_gid(mode_t uid, mode_t gid) = 0;
    virtual bool supports_overlay() const = 0;
    /** @} */

    /**
     * @name Permission methods
     * @brief Default implementations use abstract primitives. Backends may override
     *        to customize behavior (e.g., Bwrap skips bind_home when running as root).
     * @{
     */
    virtual void bind_home();
    virtual void bind_media();
    virtual void bind_audio();
    virtual void bind_wayland();
    virtual void bind_xorg();
    virtual void bind_dbus_user();
    virtual void bind_dbus_system();
    virtual void bind_udev();
    virtual void bind_input();
    virtual void bind_usb();
    virtual void bind_network();
    virtual void bind_shm();
    virtual void bind_optical();
    virtual void bind_dev();
    virtual void bind_gpu(fs::path const& path_dir_root_guest, fs::path const& path_dir_root_host);
    /** @} */

    /**
     * @brief Symlinks NVIDIA drivers from host to guest root
     *
     * @param path_dir_root_guest Path to the root directory of the sandbox
     * @param path_dir_root_host Path to the root directory of the host system (from the guest)
     */
    void symlink_nvidia(fs::path const& path_dir_root_guest, fs::path const& path_dir_root_host);

    /**
     * @name Unshare methods
     * @brief Namespace isolation. Default: warn + no-op. Backends override to implement.
     * @{
     */
    virtual void unshare_user();
    virtual void unshare_ipc();
    virtual void unshare_pid();
    virtual void unshare_net();
    virtual void unshare_uts();
    virtual void unshare_cgroup();
    /** @} */

    /**
     * @name Backend stages
     * @brief Backends must implement these to provide backend-specific behavior.
     *        Called by start() after shared infrastructure is configured.
     * @{
     */

    /**
     * @brief Backend-specific preparation (overlay, system bindings, portal config, etc.)
     *
     * @param path_dir_root Resolved container root path
     * @param layers_mounted List of mounted DwarFS layer paths
     * @return Value<void> Nothing on success, or the respective error
     */
    virtual Value<void> setup(fs::path const& path_dir_root
      , std::vector<fs::path> const& layers_mounted) = 0;

    /**
     * @brief Backend-specific sandbox execution
     *
     * @param program Program to execute inside the sandbox
     * @param args Arguments for the program
     * @param path_dir_root Resolved container root path
     * @return Value<int> Exit code on success, or the respective error
     */
    virtual Value<int> run(fs::path const& program
      , std::vector<std::string> const& args
      , fs::path const& path_dir_root) = 0;
    /** @} */

    /**
     * @name Shared helper methods
     * @brief Common operations available to all backends
     * @{
     */

    /**
     * @brief Dispatches permissions to the virtual bind_* methods
     *
     * @param permissions Permission bitfield from the binary's reserved space
     * @param path_dir_root Resolved container root path (needed for GPU symlinks)
     */
    void apply_permissions(ns_reserved::ns_permissions::Permissions const& permissions
      , fs::path const& path_dir_root);

    /**
     * @brief Applies environment variables via the virtual set_env method
     *
     * @param environment Vector of KEY=VALUE strings
     */
    void apply_environment(std::vector<std::string> const& environment);

    /**
     * @brief Applies custom bind mounts from the binary's reserved space
     *
     * @return Value<void> Nothing on success, or the respective error
     */
    [[nodiscard]] Value<void> apply_bindings();

    /**
     * @brief Dispatches unshare options to the virtual unshare_* methods
     *
     * @param unshares Unshare options from the binary's reserved space
     */
    void apply_unshares(ns_reserved::ns_unshare::Unshares const& unshares);

    /**
     * @brief Serializes portal daemon configuration into environment variables
     *
     * Sets FIM_DISPATCHER_CFG, FIM_DAEMON_CFG, and FIM_DAEMON_LOG via set_env().
     *
     * @return Value<void> Nothing on success, or the respective error
     */
    [[nodiscard]] Value<void> setup_portal();

    /**
     * @brief Resolves the container root path based on overlay type, layer state, and casefold
     *
     * Priority:
     * 1. With casefold (non-BUILTIN overlay): use CIOPFS mount point
     * 2. With mounted layers (no casefold): use overlay merge mount point
     * 3. No layers, no casefold: use upper directory directly
     *
     * @param layers_mounted Currently mounted DwarFS layer paths
     * @return Value<fs::path> Resolved root path, or error if root is empty
     */
    [[nodiscard]] Value<fs::path> resolve_root(std::vector<fs::path> const& layers_mounted);
    /** @} */

  public:
    Config m_config;

    /**
     * @brief Constructs a Sandbox with the given configuration
     *
     * @param config Sandbox configuration (FlatImage config, fuse config, uid/gid overrides)
     */
    Sandbox(Config config);
    virtual ~Sandbox() = default;
    Sandbox(Sandbox const&) = delete;
    Sandbox(Sandbox&&) = delete;
    Sandbox& operator=(Sandbox const&) = delete;
    Sandbox& operator=(Sandbox&&) = delete;

    /**
     * @brief Main entry point — shared lifecycle
     *
     * Handles the common sandbox lifecycle:
     * 1. Desktop integration
     * 2. FUSE/fusermount check
     * 3. Mount filesystems
     * 4. Resolve root path
     * 5. Configure user identity
     * 6. Apply environment, permissions, bindings, unshares
     * 7. Start portal daemon
     * 8. Call setup() for backend-specific preparation
     * 9. Call run() for backend-specific execution
     *
     * @param program Program to execute inside the sandbox
     * @param args Arguments for the program
     * @return Value<int> Exit code on success, or the respective error
     */
    [[nodiscard]] Value<int> start(fs::path const& program
      , std::vector<std::string> const& args);
};

// ── Constructor ───────────────────────────────────────────────────────

inline Sandbox::Sandbox(Config config)
  : m_config(std::move(config))
{}

// ── Permission method implementations ─────────────────────────────────

/**
 * @brief Binds the host $HOME directory to the guest
 */
inline void Sandbox::bind_home()
{
  logger("D::PERM(HOME)");
  auto home = ns_env::get_expected("HOME");
  return_if(not home,, "E::HOME environment variable is unset");
  bind_path_rw(*home, *home);
}

/**
 * @brief Binds the host media directories (/media, /run/media, /mnt) to the guest
 */
inline void Sandbox::bind_media()
{
  logger("D::PERM(MEDIA)");
  bind_path_rw("/media", "/media");
  bind_path_rw("/run/media", "/run/media");
  bind_path_rw("/mnt", "/mnt");
}

/**
 * @brief Binds audio sockets and devices (PulseAudio, PipeWire, ALSA)
 */
inline void Sandbox::bind_audio()
{
  logger("D::PERM(AUDIO)");
  auto xdg = ns_env::get_expected<"W">("XDG_RUNTIME_DIR")
    .value_or(std::format("/run/user/{}", getuid()));
  fs::path path_socket_pulse = fs::path{xdg} / "pulse/native";
  bind_path_rw(path_socket_pulse, path_socket_pulse);
  set_env("PULSE_SERVER", "unix:" + path_socket_pulse.string());
  fs::path path_socket_pipewire = fs::path{xdg} / "pipewire-0";
  bind_path_rw(path_socket_pipewire, path_socket_pipewire);
  bind_device("/dev/dsp", "/dev/dsp");
  bind_path_rw("/dev/snd", "/dev/snd");
  bind_path_rw("/proc/asound", "/proc/asound");
}

/**
 * @brief Binds the Wayland socket from the host to the guest
 *
 * Requires the WAYLAND_DISPLAY environment variable set.
 */
inline void Sandbox::bind_wayland()
{
  logger("D::PERM(WAYLAND)");
  auto wayland_display = ns_env::get_expected("WAYLAND_DISPLAY");
  return_if(not wayland_display,, "E::WAYLAND_DISPLAY is undefined");
  auto xdg = ns_env::get_expected<"W">("XDG_RUNTIME_DIR")
    .value_or(std::format("/run/user/{}", getuid()));
  fs::path path_socket_wayland = fs::path{xdg} / *wayland_display;
  bind_path_rw(path_socket_wayland, path_socket_wayland);
  set_env("WAYLAND_DISPLAY", *wayland_display);
}

/**
 * @brief Binds the X11 socket and authority from the host to the guest
 *
 * Requires the DISPLAY and XAUTHORITY environment variables set.
 */
inline void Sandbox::bind_xorg()
{
  logger("D::PERM(XORG)");
  auto display = ns_env::get_expected("DISPLAY");
  return_if(not display,, "E::DISPLAY is undefined");
  auto xauthority = ns_env::get_expected("XAUTHORITY");
  return_if(not xauthority,, "E::XAUTHORITY is undefined");
  bind_path_ro(*xauthority, *xauthority);
  set_env("XAUTHORITY", *xauthority);
  set_env("DISPLAY", *display);
}

/**
 * @brief Binds the D-Bus user session bus from the host to the guest
 *
 * Requires the DBUS_SESSION_BUS_ADDRESS environment variable set.
 */
inline void Sandbox::bind_dbus_user()
{
  logger("D::PERM(DBUS_USER)");
  auto dbus_addr = ns_env::get_expected("DBUS_SESSION_BUS_ADDRESS");
  return_if(not dbus_addr,, "E::DBUS_SESSION_BUS_ADDRESS is undefined");
  std::string path = *dbus_addr;
  if(auto pos = path.find('/'); pos != std::string::npos) { path.erase(0, pos); }
  if(auto pos = path.find(','); pos != std::string::npos) { path.erase(pos); }
  set_env("DBUS_SESSION_BUS_ADDRESS", *dbus_addr);
  bind_path_rw(path, path);
}

/**
 * @brief Binds the D-Bus system bus socket from the host to the guest
 */
inline void Sandbox::bind_dbus_system()
{
  logger("D::PERM(DBUS_SYSTEM)");
  bind_path_rw("/run/dbus/system_bus_socket", "/run/dbus/system_bus_socket");
}

/**
 * @brief Binds the udev directory from the host to the guest
 */
inline void Sandbox::bind_udev()
{
  logger("D::PERM(UDEV)");
  bind_path_rw("/run/udev", "/run/udev");
}

/**
 * @brief Binds input devices (/dev/input, /dev/uinput) from the host to the guest
 */
inline void Sandbox::bind_input()
{
  logger("D::PERM(INPUT)");
  bind_device("/dev/input", "/dev/input");
  bind_device("/dev/uinput", "/dev/uinput");
}

/**
 * @brief Binds USB devices (/dev/bus/usb, /dev/usb) from the host to the guest
 */
inline void Sandbox::bind_usb()
{
  logger("D::PERM(USB)");
  bind_device("/dev/bus/usb", "/dev/bus/usb");
  bind_device("/dev/usb", "/dev/usb");
}

/**
 * @brief Binds network configuration files from the host to the guest
 *
 * Binds /etc/host.conf, /etc/hosts, /etc/nsswitch.conf, /etc/resolv.conf
 */
inline void Sandbox::bind_network()
{
  logger("D::PERM(NETWORK)");
  bind_path_ro("/etc/host.conf", "/etc/host.conf");
  bind_path_ro("/etc/hosts", "/etc/hosts");
  bind_path_ro("/etc/nsswitch.conf", "/etc/nsswitch.conf");
  bind_path_ro("/etc/resolv.conf", "/etc/resolv.conf");
}

/**
 * @brief Binds POSIX shared memory (/dev/shm) from the host to the guest
 */
inline void Sandbox::bind_shm()
{
  logger("D::PERM(SHM)");
  bind_device("/dev/shm", "/dev/shm");
}

/**
 * @brief Binds optical devices (CD/DVD drives, /dev/sr*, /dev/sg*) from the host to the guest
 */
inline void Sandbox::bind_optical()
{
  logger("D::PERM(OPTICAL)");
  for(int i : std::views::iota(0, 256))
  {
    auto sr = std::format("/dev/sr{}", i);
    auto sg = std::format("/dev/sg{}", i);
    bool sr_exists = fs::exists(sr);
    bool sg_exists = fs::exists(sg);
    if(not sr_exists and not sg_exists) { break; }
    if(sr_exists) { bind_device(sr, sr); }
    if(sg_exists) { bind_device(sg, sg); }
  }
}

/**
 * @brief Binds the entire /dev directory from the host to the guest
 */
inline void Sandbox::bind_dev()
{
  logger("D::PERM(DEV)");
  bind_device("/dev", "/dev");
}

/**
 * @brief Binds GPU devices and symlinks NVIDIA drivers from the host to the guest
 *
 * @param path_dir_root_guest Path to the root directory of the sandbox
 * @param path_dir_root_host Path to the root directory of the host system (from the guest)
 */
inline void Sandbox::bind_gpu(fs::path const& path_dir_root_guest, fs::path const& path_dir_root_host)
{
  logger("D::PERM(GPU)");
  bind_device("/dev/dri", "/dev/dri");
  symlink_nvidia(path_dir_root_guest, path_dir_root_host);
}

/**
 * @brief Symlinks NVIDIA drivers from host filesystem into the guest root
 *
 * Searches standard library and binary paths for NVIDIA/CUDA files and creates
 * symlinks inside the guest root pointing to the host's files via the runtime host mount.
 *
 * @param path_dir_root_guest Path to the root directory of the sandbox
 * @param path_dir_root_host Path to the root directory of the host system (from the guest)
 */
inline void Sandbox::symlink_nvidia(fs::path const& path_dir_root_guest, fs::path const& path_dir_root_host)
{
  std::regex regex_exclude("gst|icudata|egl-wayland", std::regex_constants::extended);

  auto f_find_and_bind = [&]<typename... Args>(fs::path const& path_dir_search, Args&&... args) -> void
  {
    std::vector<std::string_view> keywords{std::forward<Args>(args)...};
    return_if(not fs::exists(path_dir_search),, "E::Search path does not exist: '{}'", path_dir_search);
    auto f_process_entry = [&](fs::path const& path_file_entry) -> void
    {
      return_if(std::regex_search(path_file_entry.c_str(), regex_exclude),);
      return_if(fs::is_directory(path_file_entry),);
      return_if(not std::ranges::any_of(keywords, [&](auto&& f){ return path_file_entry.filename().string().contains(f); }),);
      auto path_file_entry_realpath = fs::canonical(path_file_entry);
      fs::path path_link_target = path_dir_root_host / path_file_entry_realpath.relative_path();
      fs::path path_link_name = path_dir_root_guest / path_file_entry.relative_path();
      return_if(fs::exists(path_link_name) and not fs::is_symlink(path_link_name),);
      fs::create_directories(path_link_name.parent_path());
      fs::remove(path_link_name);
      fs::create_symlink(path_link_target.c_str(), path_link_name.c_str());
      logger("D::PERM(NVIDIA): {} -> {}", path_link_name, path_link_target);
    };
    for(auto&& path_file_entry : fs::directory_iterator(path_dir_search) | std::views::transform([](auto&& e){ return e.path(); }))
    {
      Catch(f_process_entry(path_file_entry)).template discard();
    }
  };

  f_find_and_bind("/usr/lib", "nvidia", "cuda", "nvcuvid", "nvoptix");
  f_find_and_bind("/usr/lib/x86_64-linux-gnu", "nvidia", "cuda", "nvcuvid", "nvoptix");
  f_find_and_bind("/usr/lib/i386-linux-gnu", "nvidia", "cuda", "nvcuvid", "nvoptix");
  f_find_and_bind("/usr/bin", "nvidia");
  f_find_and_bind("/usr/share", "nvidia");
  f_find_and_bind("/usr/share/vulkan/icd.d", "nvidia");
  f_find_and_bind("/usr/lib32", "nvidia", "cuda");

  for(auto&& entry : fs::directory_iterator("/dev")
    | std::views::transform([](auto&& e){ return e.path(); })
    | std::views::filter([](auto&& e){ return e.filename().string().contains("nvidia"); }))
  {
    bind_device(entry, entry);
  }
}

// ── Unshare method implementations ────────────────────────────────────

inline void Sandbox::unshare_user()   { logger("W::Unshare USER not supported by this backend"); }
inline void Sandbox::unshare_ipc()    { logger("W::Unshare IPC not supported by this backend"); }
inline void Sandbox::unshare_pid()    { logger("W::Unshare PID not supported by this backend"); }
inline void Sandbox::unshare_net()    { logger("W::Unshare NET not supported by this backend"); }
inline void Sandbox::unshare_uts()    { logger("W::Unshare UTS not supported by this backend"); }
inline void Sandbox::unshare_cgroup() { logger("W::Unshare CGROUP not supported by this backend"); }

// ── Helper method implementations ────────────────────────────────────

/**
 * @brief Resolves the container root path based on overlay type, layer state, and casefold
 *
 * @param layers_mounted Currently mounted DwarFS layer paths
 * @return Value<fs::path> Resolved root path, or error if root is empty
 */
[[nodiscard]] inline Value<fs::path> Sandbox::resolve_root(std::vector<fs::path> const& layers_mounted)
{
  auto& fim = m_config.fim;
  auto& fuse = m_config.fuse;
  fs::path path_dir_root;

  // Casefold with FUSE overlay: CIOPFS provides the case-insensitive view
  if(fim.flags.is_casefold and fuse.overlay_type != ns_reserved::ns_overlay::OverlayType::BUILTIN)
  {
    path_dir_root = fuse.path_dir_ciopfs / fim.name_root_active;
  }
  // BUILTIN overlay: no FUSE overlay is mounted at mount/, sandbox handles overlays
  // natively via --overlay in setup(). Use upper directory as the root path —
  // if the root also exists in committed layers, Bwrap::setup() will set m_overlay
  // and override this with --overlay args instead of --bind.
  else if(fuse.overlay_type == ns_reserved::ns_overlay::OverlayType::BUILTIN)
  {
    path_dir_root = fuse.path_dir_upper / fim.name_root_active;
  }
  // Layers mounted with FUSE overlay: merge point contains all roots
  else if(not layers_mounted.empty())
  {
    path_dir_root = fuse.path_dir_mount / fim.name_root_active;
  }
  // No layers: use upper directory (roots/) directly
  else
  {
    path_dir_root = fuse.path_dir_upper / fim.name_root_active;
  }

  logger("D::Sandbox root: {}", path_dir_root);

  // Verify root has content when no layers can provide it
  if(layers_mounted.empty())
  {
    Ensure(Try(fs::exists(path_dir_root / "usr")) or Try(fs::exists(path_dir_root / "bin"))
      , "C::Root '{}' is empty. Re-initialize with: fim-root init --from <distro:release> install <packages>", fim.name_root_active
    );
  }

  return path_dir_root;
}

// ── Shared lifecycle ──────────────────────────────────────────────────

/**
 * @brief Main sandbox entry point — shared lifecycle
 *
 * Handles the common sandbox lifecycle: desktop integration, FUSE check,
 * filesystem mounting, root resolution, user identity, environment, permissions,
 * bindings, unshares, portal, then delegates to setup() and run().
 *
 * @param program Program to execute inside the sandbox
 * @param args Arguments for the program
 * @return Value<int> Exit code on success, or the respective error
 */
[[nodiscard]] inline Value<int> Sandbox::start(fs::path const& program
  , std::vector<std::string> const& args)
{
  auto& fim = m_config.fim;
  auto& fuse = m_config.fuse;

  // Desktop integration
  ns_desktop::integrate(fim).discard("W::Could not perform desktop integration");

  // Check FUSE
  ns_linux::module_check("fuse").discard("W::'fuse' module might not be loaded");
  Pop(ns_env::search_path("fusermount3"), "C::Could not find 'fusermount3'");

  // Wait for data dir
  Pop(ns_filesystems::ns_utils::wait_busy(fim.path.dir.host_data, std::chrono::seconds(60)));

  if(fim.flags.is_casefold and fuse.overlay_type == ns_reserved::ns_overlay::OverlayType::BUILTIN)
  {
    logger("W::casefold cannot be used with builtin overlay, falling back to unionfs");
    fuse.overlay_type = ns_reserved::ns_overlay::OverlayType::UNIONFS;
  }

  // Mount filesystems
  [[maybe_unused]] auto filesystem_controller =
    Pop(ns_filesystems::ns_controller::Controller::create(fim.logs.filesystems, fuse));

  // Resolve root path
  auto layers_mounted = ns_filesystems::ns_utils::get_layers_mounted(fuse.path_dir_layers);
  fs::path path_dir_root = Pop(resolve_root(layers_mounted));

  // Configure user
  auto user = Pop(fim.configure_user(m_config.uid_override, m_config.gid_override));
  logger("D::User: {}", std::string{user.data});
  set_uid_gid(user.data.id.uid, user.data.id.gid);
  set_env("USER", std::string{user.data.name});
  set_env("HOME", user.data.path_dir_home.string());
  set_env("SHELL", user.data.path_file_shell.string());
  ns_env::set("BASHRC_FILE", user.data.path_file_bashrc.c_str(), ns_env::Replace::Y);

  // Apply environment from binary
  auto environment = ns_db::ns_env::get(fim.path.bin.self).or_default();
  apply_environment(environment);

  // Backend-specific setup (system bindings, portal config, overlay)
  Pop(setup(path_dir_root, layers_mounted));

  // Apply permissions (layers on top of system bindings)
  ns_reserved::ns_permissions::Permissions permissions(fim.path.bin.self);
  apply_permissions(permissions, path_dir_root);

  // Apply custom bindings
  Pop(apply_bindings());

  // Apply unshares
  ns_reserved::ns_unshare::Unshares unshares(fim.path.bin.self);
  apply_unshares(unshares);

  // Host filesystem read-only access
  bind_path_ro("/", fim.path.dir.runtime_host);

  // Start heartbeat heartbeats for both host and guest portal daemons
  [[maybe_unused]] auto heartbeat_host = Pop(ns_portal::heartbeat_start(fim.config.daemon.host.get_path_fifo_heartbeat()));
  [[maybe_unused]] auto heartbeat_guest = Pop(ns_portal::heartbeat_start(fim.config.daemon.guest.get_path_fifo_heartbeat()));

  // Start host portal daemon
  [[maybe_unused]] auto portal = ns_portal::spawn(fim.config.daemon.host
    , fim.logs.daemon_host
  ).forward("E::Could not start portal daemon");

  // Backend-specific execution
  return run(program, args, path_dir_root);
}

/**
 * @brief Serializes portal daemon configuration into environment variables
 *
 * Sets FIM_DISPATCHER_CFG, FIM_DAEMON_CFG, and FIM_DAEMON_LOG via set_env().
 *
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> Sandbox::setup_portal()
{
  auto& fim = m_config.fim;
  ns_dispatcher::Dispatcher dispatcher(fim.pid
    , ns_daemon::Mode::HOST
    , fim.path.dir.app
    , fim.logs.dispatcher.path_dir_log
  );
  set_env("FIM_DISPATCHER_CFG", Pop(ns_dispatcher::serialize(dispatcher)));
  set_env("FIM_DAEMON_CFG", Pop(ns_daemon::serialize(fim.config.daemon.guest)));
  set_env("FIM_DAEMON_LOG", Pop(ns_daemon::ns_log::serialize(fim.logs.daemon_guest)));
  return {};
}

// ── Helper method implementations ────────────────────────────────────

/**
 * @brief Dispatches permissions to the virtual bind_* methods
 *
 * @param permissions Permission bitfield from the binary's reserved space
 * @param path_dir_root Resolved container root path (needed for GPU symlinks)
 */
inline void Sandbox::apply_permissions(ns_reserved::ns_permissions::Permissions const& permissions
  , fs::path const& path_dir_root)
{
  using P = ns_reserved::ns_permissions::Permission;
  if(permissions.contains(P::HOME))        { bind_home(); }
  if(permissions.contains(P::MEDIA))       { bind_media(); }
  if(permissions.contains(P::AUDIO))       { bind_audio(); }
  if(permissions.contains(P::WAYLAND))     { bind_wayland(); }
  if(permissions.contains(P::XORG))        { bind_xorg(); }
  if(permissions.contains(P::DBUS_USER))   { bind_dbus_user(); }
  if(permissions.contains(P::DBUS_SYSTEM)) { bind_dbus_system(); }
  if(permissions.contains(P::UDEV))        { bind_udev(); }
  if(permissions.contains(P::INPUT))       { bind_input(); }
  if(permissions.contains(P::USB))         { bind_usb(); }
  if(permissions.contains(P::NETWORK))     { bind_network(); }
  if(permissions.contains(P::SHM))         { bind_shm(); }
  if(permissions.contains(P::OPTICAL))     { bind_optical(); }
  if(permissions.contains(P::DEV))         { bind_dev(); }
  if(permissions.contains(P::GPU))         { bind_gpu(path_dir_root, m_config.fim.path.dir.runtime_host); }
}

/**
 * @brief Applies environment variables via the virtual set_env method
 *
 * @param environment Vector of KEY=VALUE strings
 */
inline void Sandbox::apply_environment(std::vector<std::string> const& environment)
{
  for(auto const& var : environment)
  {
    logger("I::ENV: {}", var);
    auto pos = var.find('=');
    if(pos != std::string::npos)
    {
      set_env(var.substr(0, pos), var.substr(pos + 1));
    }
  }
}

/**
 * @brief Applies custom bind mounts from the binary's reserved space
 *
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> Sandbox::apply_bindings()
{
  auto binds = Pop(ns_cmd::ns_bind::db_read(m_config.fim.path.bin.self), "E::Failed to configure bindings");
  for(auto const& bind : binds.get())
  {
    std::string src = ns_env::expand(bind.path_src).value_or(std::string{bind.path_src});
    std::string dst = ns_env::expand(bind.path_dst).value_or(std::string{bind.path_dst});
    switch(bind.type)
    {
      case ns_db::ns_bind::Type::RO:  bind_path_ro(src, dst); break;
      case ns_db::ns_bind::Type::RW:  bind_path_rw(src, dst); break;
      case ns_db::ns_bind::Type::DEV: bind_device(src, dst); break;
      case ns_db::ns_bind::Type::NONE: break;
    }
  }
  return {};
}

/**
 * @brief Dispatches unshare options to the virtual unshare_* methods
 *
 * @param unshares Unshare options from the binary's reserved space
 */
inline void Sandbox::apply_unshares(ns_reserved::ns_unshare::Unshares const& unshares)
{
  using U = ns_reserved::ns_unshare::Unshare;
  if(unshares.contains(U::USER))   { unshare_user(); }
  if(unshares.contains(U::IPC))    { unshare_ipc(); }
  if(unshares.contains(U::PID))    { unshare_pid(); }
  if(unshares.contains(U::NET))    { unshare_net(); }
  if(unshares.contains(U::UTS))    { unshare_uts(); }
  if(unshares.contains(U::CGROUP)) { unshare_cgroup(); }
}


} // namespace ns_sandbox

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
