/**
 * @file bwrap.hpp
 * @author Ruan Formigoni
 * @brief Bubblewrap sandbox backend
 *
 * Implements the Sandbox interface using bubblewrap for unprivileged
 * containerization via Linux namespaces.
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <charconv>
#include <fcntl.h>
#include <fstream>
#include <sys/syscall.h>

#include "sandbox.hpp"
#include "../std/vector.hpp"

/**
 * @namespace ns_sandbox::ns_bwrap
 * @brief Bubblewrap sandbox backend implementation
 */
namespace ns_sandbox::ns_bwrap
{

namespace
{

namespace fs = std::filesystem;

} // namespace

/**
 * @brief Bubblewrap sandbox backend
 *
 * Implements the Sandbox interface using bubblewrap for unprivileged
 * containerization via Linux namespaces. Handles bwrap CLI argument building,
 * AppArmor integration, native overlay configuration, error pipe for syscall
 * reporting, and SYS_mount fallback.
 */
class Bwrap : public Sandbox
{
  private:
    ns_sandbox::Logs m_logs;                       ///< Bwrap log paths (apparmor)
    std::vector<std::string> m_args;               ///< Accumulated bwrap CLI arguments
    std::vector<std::string> m_env;                ///< Environment variables for the sandboxed process
    std::optional<ns_sandbox::Overlay> m_overlay;  ///< Native overlay configuration (if active)
    bool m_is_root = false;                        ///< Whether running as UID 0

    /**
     * @brief Tests bwrap and sets up AppArmor integration if needed
     *
     * @param path_file_bwrap_src Path to the bubblewrap binary
     * @return Value<fs::path> The path of the bubblewrap binary greenlit for execution
     */
    [[nodiscard]] Value<fs::path> test_and_setup(fs::path const& path_file_bwrap_src);

    /**
     * @brief Configures bwrap native overlay filesystem arguments
     *
     * @param overlay The overlay configuration (layers, upper dir, work dir)
     */
    void overlay_args(ns_sandbox::Overlay const& overlay);

  protected:
    /** @name Abstract primitive overrides
     * @brief Implement sandbox primitives using bwrap CLI arguments
     * @{ */
    void bind_path_ro(fs::path const& src, fs::path const& dst) override;
    void bind_path_rw(fs::path const& src, fs::path const& dst) override;
    void bind_device(fs::path const& src, fs::path const& dst) override;
    void set_env(std::string const& key, std::string const& value) override;
    void set_uid_gid(mode_t uid, mode_t gid) override;
    bool supports_overlay() const override;
    /** @} */

    /** @name Unshare overrides
     * @brief Implement namespace isolation using bwrap --unshare-* flags
     * @{ */
    void unshare_user() override;
    void unshare_ipc() override;
    void unshare_pid() override;
    void unshare_net() override;
    void unshare_uts() override;
    void unshare_cgroup() override;
    /** @} */

    /**
     * @brief Skips home binding when running as root (root's home is /root inside container)
     */
    void bind_home() override;

    /**
     * @brief Backend-specific preparation
     *
     * Configures system bindings (/dev, /proc, /tmp, /sys, /etc/group, /etc/passwd),
     * XDG_RUNTIME_DIR, portal daemon environment variables, and native overlay for multi-root.
     *
     * @param path_dir_root Resolved container root path
     * @param layers_mounted List of mounted DwarFS layer paths
     * @return Value<void> Nothing on success, or the respective error
     */
    Value<void> setup(fs::path const& path_dir_root
      , std::vector<fs::path> const& layers_mounted) override;

    /**
     * @brief Launches the bubblewrap sandbox
     *
     * Finds bwrap/bash binaries, sets up AppArmor, creates error pipe, configures
     * overlay or root bind, spawns the bwrap process, reads syscall errors, and
     * handles SYS_mount fallback by retrying the entire lifecycle with unionfs.
     *
     * @param program Program to execute inside the sandbox
     * @param args Arguments for the program
     * @param path_dir_root Resolved container root path
     * @return Value<int> Exit code on success, or the respective error
     */
    Value<int> run(fs::path const& program
      , std::vector<std::string> const& args
      , fs::path const& path_dir_root) override;

  public:
    /**
     * @brief Constructs a Bwrap sandbox backend
     *
     * @param config Sandbox configuration (FlatImage config, fuse config, uid/gid overrides)
     * @param logs Bwrap log paths (apparmor)
     */
    Bwrap(Config config, ns_sandbox::Logs logs);

    /**
     * @brief Destroys the Bwrap sandbox and cleans up work directory
     */
    ~Bwrap();
};

// ── Constructor / Destructor ──────────────────────────────────────────

inline Bwrap::Bwrap(Config config, ns_sandbox::Logs logs)
  : Sandbox(std::move(config))
  , m_logs(std::move(logs))
{}

inline Bwrap::~Bwrap()
{
  if(not m_overlay) { return; }
  ns_sandbox::bwrap_clean(m_overlay->path_dir_work / "work")
    .discard("E::Could not clean bwrap directory");
}

// ── Abstract primitive overrides ──────────────────────────────────────

inline void Bwrap::bind_path_ro(fs::path const& src, fs::path const& dst)
{
  ns_vector::push_back(m_args, "--ro-bind-try", src, dst);
}

inline void Bwrap::bind_path_rw(fs::path const& src, fs::path const& dst)
{
  ns_vector::push_back(m_args, "--bind-try", src, dst);
}

inline void Bwrap::bind_device(fs::path const& src, fs::path const& dst)
{
  ns_vector::push_back(m_args, "--dev-bind-try", src, dst);
}

inline void Bwrap::set_env(std::string const& key, std::string const& value)
{
  ns_vector::push_back(m_args, "--setenv", key, value);
}

inline void Bwrap::set_uid_gid(mode_t uid, mode_t gid)
{
  ns_vector::push_back(m_args, "--uid", std::to_string(uid), "--gid", std::to_string(gid));
  m_is_root = (uid == 0);
}

inline bool Bwrap::supports_overlay() const { return true; }

// ── Unshare overrides ─────────────────────────────────────────────────

inline void Bwrap::unshare_user()
{
  logger("D::UNSHARE(USER)");
  ns_vector::push_back(m_args, "--unshare-user-try");
}

inline void Bwrap::unshare_ipc()
{
  logger("D::UNSHARE(IPC)");
  ns_vector::push_back(m_args, "--unshare-ipc");
}

inline void Bwrap::unshare_pid()
{
  logger("D::UNSHARE(PID)");
  ns_vector::push_back(m_args, "--unshare-pid");
}

inline void Bwrap::unshare_net()
{
  logger("D::UNSHARE(NET)");
  ns_vector::push_back(m_args, "--unshare-net");
}

inline void Bwrap::unshare_uts()
{
  logger("D::UNSHARE(UTS)");
  ns_vector::push_back(m_args, "--unshare-uts");
}

inline void Bwrap::unshare_cgroup()
{
  logger("D::UNSHARE(CGROUP)");
  ns_vector::push_back(m_args, "--unshare-cgroup-try");
}

// ── Permission overrides ──────────────────────────────────────────────

inline void Bwrap::bind_home()
{
  if(m_is_root) { return; }
  Sandbox::bind_home();
}

// ── Bwrap-specific methods ────────────────────────────────────────────

// ── Implementation ────────────────────────────────────────────────────

/**
 * @brief Configures bwrap overlay filesystem args
 */
inline void Bwrap::overlay_args(ns_sandbox::Overlay const& overlay)
{
  std::vector<std::string> args;
  for(fs::path const& path_dir_layer : overlay.vec_path_dir_layer)
  {
    logger("I::Overlay layer '{}'", path_dir_layer);
    ns_vector::push_back(args, "--overlay-src", path_dir_layer);
  }
  ns_vector::push_back(args, "--overlay", overlay.path_dir_upper, overlay.path_dir_work, "/");
  m_args.insert(m_args.begin(), args.begin(), args.end());
}

/**
 * @brief Reads an integer value from a procfs/sysfs file
 *
 * @param path Path to the file (e.g. /proc/sys/kernel/unprivileged_userns_clone)
 * @return The integer value, or nullopt if the file doesn't exist or can't be parsed
 */
inline std::optional<int> sysctl_read(fs::path const& path)
{
  std::ifstream file(path);
  if(not file.is_open()) { return std::nullopt; }
  int value;
  if(file >> value) { return value; }
  return std::nullopt;
}

/**
 * @brief Tests bwrap and sets up AppArmor integration if needed
 *
 * Tries the embedded bwrap, then /opt/flatimage/bwrap. If both fail,
 * diagnoses WHY before attempting the AppArmor workaround:
 * - Checks kernel sysctls that disable user namespaces entirely
 * - Only attempts AppArmor fix when AppArmor is confirmed or suspected
 * - Returns a clear error message when the issue is not fixable by AppArmor
 */
inline Value<fs::path> Bwrap::test_and_setup(fs::path const& path_file_bwrap_src)
{
  using enum ns_subprocess::Stream;

  // Try embedded bwrap
  auto ret = ns_subprocess::Subprocess(path_file_bwrap_src)
    .with_args("--bind", "/", "/", "bash", "-c", "echo")
    .with_stdio(Pipe)
    .spawn()->wait();
  return_if(ret and *ret == 0, path_file_bwrap_src);

  // Try previously installed AppArmor-exempted bwrap
  fs::path path_file_bwrap_opt = "/opt/flatimage/bwrap";
  ret = ns_subprocess::Subprocess(path_file_bwrap_opt)
    .with_args("--bind", "/", "/", "bash", "-c", "echo")
    .with_stdio(Pipe)
    .spawn()->wait();
  return_if(ret and *ret == 0, path_file_bwrap_opt);

  // Bwrap failed — diagnose why before attempting AppArmor workaround

  // Check if user namespaces are disabled by sysctl (Debian/Ubuntu)
  if(auto val = sysctl_read("/proc/sys/kernel/unprivileged_userns_clone"); val and *val == 0)
  {
    return Error("C::User namespaces are disabled (kernel.unprivileged_userns_clone=0)");
  }

  // Check if max user namespaces is zero (hardened kernels)
  if(auto val = sysctl_read("/proc/sys/user/max_user_namespaces"); val and *val == 0)
  {
    return Error("C::User namespaces are disabled (user.max_user_namespaces=0)");
  }

  // Check if AppArmor is restricting unprivileged user namespaces (Ubuntu 24.04+)
  bool apparmor_suspected = false;
  if(auto val = sysctl_read("/proc/sys/kernel/apparmor_restrict_unprivileged_userns"); val and *val == 1)
  {
    logger("I::AppArmor is restricting unprivileged user namespaces, attempting fix...");
    apparmor_suspected = true;
  }
  // Or AppArmor is loaded (might be restricting through other policy)
  else if(Try(fs::exists("/sys/kernel/security/apparmor")))
  {
    logger("I::AppArmor is loaded, attempting fix...");
    apparmor_suspected = true;
  }

  // AppArmor confirmed or suspected — attempt the fix
  if(apparmor_suspected)
  {
    fs::path path_file_pkexec = Pop(ns_env::search_path("pkexec"));
    fs::path path_file_bwrap_apparmor = Pop(ns_env::search_path("fim_bwrap_apparmor"));
    Pop(ns_subprocess::Subprocess(path_file_pkexec)
      .with_args(path_file_bwrap_apparmor, m_logs.path_file_apparmor, path_file_bwrap_src)
      .spawn()->wait());
    return path_file_bwrap_opt;
  }

  // Unknown cause — give a clear error instead of a misleading pkexec prompt
  return Error("C::Bubblewrap failed to create a user namespace. Possible causes: running inside Docker/LXC without namespace privileges, kernel compiled without CONFIG_USER_NS, or a security module blocking namespace creation");
}

/**
 * @brief Backend-specific setup — overlay, system bindings, portal config
 */
inline Value<void> Bwrap::setup([[maybe_unused]] fs::path const& path_dir_root
  , std::vector<fs::path> const& layers_mounted)
{
  auto& fim = m_config.fim;
  auto& fuse = m_config.fuse;

  // TERM
  m_env.push_back("TERM=xterm");

  // System bindings
  ns_vector::push_back(m_args
    , "--dev", "/dev"
    , "--proc", "/proc"
    , "--bind", "/tmp", "/tmp"
    , "--bind", "/sys", "/sys"
    , "--bind-try", "/etc/group", "/etc/group"
  );
  // Configure passwd file, make it as a rw binding, because some package managers
  // might try to update it.
  ns_vector::push_back(m_args, "--bind-try", fim.path.file.passwd, "/etc/passwd");

  // XDG_RUNTIME_DIR
  auto xdg = ns_env::get_expected<"W">("XDG_RUNTIME_DIR")
    .value_or(std::format("/run/user/{}", getuid()));
  logger("I::XDG_RUNTIME_DIR: {}", xdg);
  ns_vector::push_back(m_args, "--setenv", "XDG_RUNTIME_DIR", xdg);

  // Portal daemon configuration
  Pop(setup_portal());
  Ensure(Try(fs::exists(fim.path.bin.portal_daemon)), "E::Missing portal daemon binary");

  // Check for concurrent instances using BUILTIN overlay — the kernel overlay
  // doesn't support concurrent writes to the same upper directory. Detect by
  // checking if any work/{PID}/ directories belong to live processes.
  if(fuse.overlay_type == ns_reserved::ns_overlay::OverlayType::BUILTIN
    and Try(fs::exists(fuse.path_dir_work.parent_path())))
  {
    std::string our_pid = std::to_string(getpid());
    for(auto const& entry : fs::directory_iterator(fuse.path_dir_work.parent_path()))
    {
      continue_if(not entry.is_directory());
      std::string dir_name = entry.path().filename().string();
      continue_if(dir_name == our_pid);
      // Check if the PID that owns this work dir is still alive
      int pid = 0;
      auto [ptr, ec] = std::from_chars(dir_name.data(), dir_name.data() + dir_name.size(), pid);
      continue_if(ec != std::errc{} or pid <= 0);
      if(::kill(pid, 0) == 0)
      {
        return Error("C::Another FlatImage instance (PID {}) is running with builtin overlay. Use FIM_OVERLAY=unionfs for concurrent instances", pid);
      }
    }
  }

  // Overlay for multi-root
  if(fuse.overlay_type == ns_reserved::ns_overlay::OverlayType::BUILTIN and not layers_mounted.empty())
  {
    std::vector<fs::path> layers_root;
    for(auto const& layer : layers_mounted)
    {
      fs::path path_dir_root_in_layer = layer / fim.name_root_active;
      continue_if(not Try(fs::exists(path_dir_root_in_layer)), "D::Layer '{}' does not contain root '{}'", layer, fim.name_root_active);
      layers_root.push_back(path_dir_root_in_layer);
    }
    Ensure(not layers_root.empty() or Try(fs::exists(fuse.path_dir_upper / fim.name_root_active)),
      "C::Root '{}' not found in any layer or upper directory", fim.name_root_active);
    if(not layers_root.empty())
    {
      m_overlay = ns_sandbox::Overlay
      {
          .vec_path_dir_layer = std::move(layers_root)
        , .path_dir_upper = fuse.path_dir_upper / fim.name_root_active
        , .path_dir_work = fuse.path_dir_work
      };
    }
  }

  return {};
}

/**
 * @brief Backend-specific execution — launch bwrap process
 */
[[nodiscard]] inline Value<int> Bwrap::run(fs::path const& program
  , std::vector<std::string> const& args
  , fs::path const& path_dir_root)
{
  auto& fim = m_config.fim;

  fs::path path_file_bash = Pop(ns_env::search_path("bash"));
  fs::path path_file_bwrap = Pop(ns_env::search_path("bwrap"));
  path_file_bwrap = Pop(test_and_setup(path_file_bwrap));

  // Error pipe
  int pipe_error[2];
  Ensure(pipe(pipe_error) != -1, "E::Could not open bwrap error pipe: {}", strerror(errno));
  if(fcntl(pipe_error[0], F_SETFL, fcntl(pipe_error[0], F_GETFL, 0) | O_NONBLOCK) < 0)
  {
    return Error("E::Could not configure bwrap pipe to be non-blocking");
  }

  // Overlay or root bind
  if(m_overlay)
  {
    overlay_args(m_overlay.value());
  }
  else
  {
    ns_vector::push_front(m_args, "--bind", path_dir_root, "/");
  }

  // Launch bwrap
  auto code = ns_subprocess::Subprocess(path_file_bash)
    .with_args("-c", std::format(R"("{}" "$@")", path_file_bwrap.string()), "--")
    .with_args("--error-fd", std::to_string(pipe_error[1]))
    .with_args(m_args)
    .with_args(path_file_bash, "-c", std::format(R"(&>/dev/null nohup "{}" & disown; "{}" "$@")", fim.path.bin.portal_daemon.string(), program.string()), "--")
    .with_args(args)
    .with_env(m_env)
    .spawn()->wait().value_or(125);

  int syscall_nr = -1;
  int errno_nr = -1;
  log_if(read(pipe_error[0], &syscall_nr, sizeof(syscall_nr)) < 0, "D::Could not read syscall error, success?");
  log_if(read(pipe_error[0], &errno_nr, sizeof(errno_nr)) < 0, "D::Could not read errno number, success?");
  close(pipe_error[0]);
  close(pipe_error[1]);

  log_if(errno_nr > 0, "E::Bwrap failed syscall '{}' with errno '{}'", syscall_nr, errno_nr);

  // SYS_mount fallback — retry entire lifecycle with unionfs
  if(m_config.fuse.overlay_type == ns_reserved::ns_overlay::OverlayType::BUILTIN and syscall_nr == SYS_mount)
  {
    logger("E::Bwrap failed SYS_mount, retrying with fuse-unionfs...");
    m_config.fuse.overlay_type = ns_reserved::ns_overlay::OverlayType::UNIONFS;
    m_args.clear();
    m_env.clear();
    m_overlay = std::nullopt;
    return start(program, args);
  }

  return code;
}

} // namespace ns_sandbox::ns_bwrap

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
