/**
 * @file fuse.hpp
 * @author Ruan Formigoni
 * @brief A library for operations on fuse filesystems
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <cstring>
#include <filesystem>
#include <expected>
#include <sys/vfs.h>
#include <sys/mount.h>
#include <thread>

#include "subprocess.hpp"
#include "env.hpp"
#include "../std/expected.hpp"

// Other codes available here:
// https://man7.org/linux/man-pages/man2/statfs.2.html
#define FUSE_SUPER_MAGIC 0x65735546

/**
 * @namespace ns_fuse
 * @brief FUSE filesystem operation utilities
 *
 * Provides utilities for FUSE filesystem management including mount/unmount operations,
 * mount point validation, and filesystem state checking. Handles both lazy and force
 * unmounting with automatic cleanup and error handling for FUSE-based filesystems.
 */
namespace ns_fuse
{

namespace
{

namespace fs = std::filesystem;

} // namespace

/**
 * @brief Checks if a directory is a fuse filesystem mount point
 *
 * @param path_dir_mount Path to the directory to check
 * @return Value<bool> A boolean with the result, or the respective internal error
 */
inline Value<bool> is_fuse(fs::path const& path_dir_mount)
{
  struct statfs buf;

  if ( statfs(path_dir_mount.c_str(), &buf) < 0 )
  {
    return Error("E::{}", strerror(errno));
  }

  return buf.f_type == FUSE_SUPER_MAGIC;
}

/**
 * @brief Waits for the given directory to become a FUSE mount
 *
 * @param path_dir_filesystem Path to the directory to wait for
 * @param child Reference to the FUSE child process — returns error immediately if it exits
 * @return Value<void> Nothing on success, or error on timeout/child death/failure
 */
[[nodiscard]] inline Value<void> wait_fuse(fs::path const& path_dir_filesystem, ns_subprocess::Child& child)
{
  using namespace std::chrono_literals;
  auto time_beg = std::chrono::system_clock::now();
  while ( true )
  {
    // Check if the FUSE process died before mounting
    auto code = Pop(child.try_wait());
    return_if(code >= 0
      , Error("E::FUSE process exited with code {} before mount appeared at '{}'", code, path_dir_filesystem.string())
    );
    auto expected_is_fuse = ns_fuse::is_fuse(path_dir_filesystem);
    return_if(not expected_is_fuse, Error("E::Could not check if filesystem is fuse: {}", expected_is_fuse.error()));
    break_if(*expected_is_fuse, "D::Filesystem '{}' is fuse", path_dir_filesystem.string());
    auto time_cur = std::chrono::system_clock::now();
    auto elapsed = std::chrono::duration_cast<std::chrono::seconds>(time_cur - time_beg);
    return_if(elapsed.count() > 60, Error("E::Reached timeout waiting for FUSE mount '{}'", path_dir_filesystem.string()));
  } // while
  return {};
} // function: wait_fuse


/**
 * @brief Un-mounts the given fuse mount point
 *
 * @param path_dir_mount Path to the mount point to un-mount
 * @return Value<void> Nothing on success, or the respective error
 */
inline Value<int> unmount(fs::path const& path_dir_mount)
{
  using namespace std::chrono_literals;

  // Find fusermount
  auto path_file_fusermount = Pop(ns_env::search_path("fusermount"));

  // Un-mount filesystem
  using enum ns_subprocess::Stream;
  auto child = ns_subprocess::Subprocess(path_file_fusermount)
    .with_args("-zu", path_dir_mount)
    .spawn();

  // Check if process was started
  return_if(not child, Error("E::Could not spawn fusermount"));

  // Retrieve return code
  int code = Pop(child->wait());

  // Check for successful un-mount
  if(code == 0)
  {
    logger("D::Un-mounted filesystem '{}'", path_dir_mount.string());
  }
  else
  {
    logger("D::Failed to un-mount filesystem '{}'", path_dir_mount.string());
  }

  // Filesystem could be busy for a bit after un-mount
  while(Pop(ns_fuse::is_fuse(path_dir_mount)))
  {
    std::this_thread::sleep_for(100ms);
  }

  return code;
} // function: unmount

} // namespace ns_fuse

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
