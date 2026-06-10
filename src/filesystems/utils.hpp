/**
 * @file utils.hpp
 * @brief Filesystem utilities for managing instances and layers.
 *
 * This file provides utility functions and data structures for interacting with
 * FlatImage filesystem components.
 */

#pragma once

#include <string>
#include <optional>
#include <filesystem>
#include <fstream>
#include <ranges>
#include <chrono>
#include <thread>
#include <charconv>
#include <system_error>
#include <signal.h>
#include <unistd.h>

#include "../std/expected.hpp"
#include "../lib/env.hpp"
#include "../macro.hpp"

/**
 * @namespace ns_filesystems::ns_utils
 * @brief Filesystem utility functions
 *
 * Provides utility functions for filesystem management including busy-state detection by
 * scanning the per-data-dir work/<pid> registry, layer enumeration, and instance cleanup
 * operations. Supports filesystem state queries and validation for safe mount/unmount operations.
 */
namespace ns_filesystems::ns_utils
{

namespace
{

namespace fs = std::filesystem;

}

/**
 * @brief Reads /proc/<pid>/comm (the process command name), or "" if it cannot be read.
 *
 * @param pid Process id to inspect
 * @return The comm string (no trailing newline), or an empty string when the pid is gone/unreadable
 */
inline std::string proc_comm(int pid)
{
  std::ifstream file("/proc/" + std::to_string(pid) + "/comm");
  std::string comm;
  std::getline(file, comm);
  return comm;
}

/**
 * @brief Blocks until no other live FlatImage instance is registered in path_dir_work, or times out.
 *
 * FlatImage allows only one instance per data directory, regardless of overlay backend: concurrent
 * writers to the shared writable root corrupt it (the kernel/fuse overlay cannot share an upper).
 * Each instance registers itself by creating a <pid> subdir of the work directory at startup.
 *
 * A <pid> subdir counts as busy only when that pid is both alive AND a FlatImage main process —
 * its /proc/<pid>/comm matches ours (we are the launcher running this check). This makes a leaked
 * subdir harmless without having to remove it (removal may be impossible due to permissions): a
 * crashed instance's pid is dead, and a pid recycled by some unrelated/helper process (e.g. a
 * lingering portal daemon) has a different comm, so neither blocks. The check therefore fails only
 * when a genuine instance does not stop within the timeout window.
 *
 * @param path_dir_work The work directory holding one <pid> subdir per live instance.
 * @param timeout Maximum time to wait before giving up (accepts any chrono duration type).
 * @return Value<void> Success once no other live instance remains, or an error on timeout.
 */
[[nodiscard]] inline Value<void> wait_busy(fs::path const& path_dir_work, std::chrono::nanoseconds timeout)
{
  using namespace std::chrono;

  std::string const our_pid = std::to_string(getpid());
  // We are the FlatImage launcher; a genuine other instance shares this comm (e.g. "fim_boot").
  std::string const our_comm = proc_comm(getpid());

  // Returns the pid of a live instance other than ourselves, or 0 when none is registered.
  auto pid_busy = [&]() -> int
  {
    std::error_code ec;
    // Non-throwing overload: on error (missing/unreadable dir) this is the end iterator.
    for(auto const& entry : fs::directory_iterator(path_dir_work, ec))
    {
      // Stray file, or our own registration (also the builtin->unionfs retry, same pid)
      continue_if(not entry.is_directory());
      std::string const dir_name = entry.path().filename().string();
      continue_if(dir_name == our_pid);
      // Parse the pid; a non-numeric entry is not an instance registration
      int pid = 0;
      auto const [ptr, err] = std::from_chars(dir_name.data(), dir_name.data() + dir_name.size(), pid);
      continue_if(err != std::errc{} or pid <= 0);
      // A crashed instance's leftover dir is ignored — only a live pid can be busy
      continue_if(::kill(pid, 0) != 0);
      // A leaked dir whose pid was recycled by some other process is ignored — only a live pid
      // that is itself a FlatImage launcher (same comm as us) counts as a real running instance
      continue_if(proc_comm(pid) != our_comm);
      return pid;
    }
    return 0;
  };

  auto const start_time = steady_clock::now();
  constexpr auto poll_interval = milliseconds(100);

  while(true)
  {
     // No other live instance — free to proceed
    return_if(pid_busy() == 0, {}; )

    if(auto const elapsed = steady_clock::now() - start_time; elapsed >= timeout)
    {
      auto const timeout_ms = duration_cast<milliseconds>(timeout).count();
      return Error("C::Another instance is running on {} (timeout after {}ms)", path_dir_work, timeout_ms);
    }

    std::this_thread::sleep_for(poll_interval);
  }
}

/**
 * @brief Waits for other live instances on this data directory, bounded by FIM_INSTANCE_TIMEOUT
 *
 * Reads FIM_INSTANCE_TIMEOUT (seconds, default 60, 0 = fail immediately) and delegates to
 * wait_busy. Shared by the sandbox launch and the builder's merged view — both mount an
 * overlay whose upper directory must not be modified out-of-band by a concurrent process.
 *
 * @param path_dir_work The per-data-dir work/<pid> registry directory
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> wait_busy_env(fs::path const& path_dir_work)
{
  uint64_t const timeout = Catch(std::stoull(ns_env::get_expected<"D">("FIM_INSTANCE_TIMEOUT").value_or("60"))).value_or(60);
  return wait_busy(path_dir_work, std::chrono::seconds(timeout));
}

/**
 * @brief Represents an instance
 */
struct Instance
{
  pid_t pid;  ///< PID of the running instance
  fs::path path; ///< Path to FIM_DIR_INSTANCE
};

/**
 * @brief Get the running FlatImage instances
 *
 * Enumerates all active FlatImage instances by scanning the instance directory.
 * Each subdirectory in path_dir_instances is expected to be named after a process
 * ID (PID).
 *
 * @param path_dir_instances Path to FIM_DIR_INSTANCE of a FlatImage application
 * @return std::vector<Instance> A vector of Instance{pid,path} structures for all
 *         active instances, sorted by PID
 */
[[nodiscard]] inline std::vector<Instance> get_instances(fs::path const& path_dir_instances)
{
  // List instances
  auto f_pid = [&](auto&& e) { return Catch(std::stoi(e.path().filename().string())).value_or(0); };
  // Get instances
  auto instances = fs::directory_iterator(path_dir_instances)
    | std::views::transform([&](auto&& e){ return Instance(f_pid(e), e.path()); })
    | std::views::filter([&](auto&& e){ return e.pid > 0; })
    | std::views::filter([&](auto&& e){ return fs::exists(fs::path{"/proc"} / std::to_string(e.pid)); })
    | std::views::filter([&](auto&& e){ return e.pid != getpid(); })
    | std::ranges::to<std::vector<Instance>>();
  // Sort by pid (filename is a directory named as the pid of that instance)
  std::ranges::sort(instances, {}, [](auto&& e){ return e.pid; });
  return instances;
}

/**
 * @brief Get the running instance bound to a specific data directory, if any.
 *
 * get_instances() is per binary — it lists every live instance of this image across all data
 * dirs. The concurrency busy-check (wait_busy) keeps one <pid> subdir per live instance under the
 * data dir's work registry, so an instance belongs to *this* data dir iff its pid also appears in
 * path_dir_work. The busy-check guarantees at most one such live instance per data dir.
 *
 * @param path_dir_instances Per-binary instance directory (parent of each FIM_DIR_INSTANCE)
 * @param path_dir_work Per-data-dir work registry (host_data/work)
 * @return The instance bound to this data dir, or std::nullopt when none is running
 */
[[nodiscard]] inline std::optional<Instance> get_instance_current(fs::path const& path_dir_instances
  , fs::path const& path_dir_work)
{
  auto instances = get_instances(path_dir_instances);
  auto it = std::ranges::find_if(instances, [&](Instance const& instance)
  {
    return fs::exists(path_dir_work / std::to_string(instance.pid));
  });
  return (it != instances.end())? std::make_optional(*it) : std::nullopt;
}

/**
 * @brief Get a path for each layer directory
 *
 * Each entry in path_dir_layers is expected to be a directory representing a
 * filesystem layer.  The function filters and collects only valid directories,
 * excluding any files or invalid entries.
 *
 * @param path_dir_layers Path to the layer directory
 * @return std::vector<fs::path> A vector of filesystem paths for all mounted
 * layers, sorted in ascending order
 */
[[nodiscard]] inline std::vector<fs::path> get_layers_mounted(fs::path const& path_dir_layers)
{
  std::vector<fs::path> vec_path_dir_layer = fs::directory_iterator(path_dir_layers)
    | std::views::filter([](auto&& e){ return fs::is_directory(e.path()); })
    | std::views::transform([](auto&& e){ return e.path(); })
    | std::ranges::to<std::vector<fs::path>>();
  std::ranges::sort(vec_path_dir_layer);
  return vec_path_dir_layer;
}



} // namespace ns_filesystems::ns_utils