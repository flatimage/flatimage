/**
 * @file controller.hpp
 * @author Ruan Formigoni
 * @brief Manages filesystems used by flatimage
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <cstdint>
#include <filesystem>
#include <memory>
#include <fcntl.h>

#include "../std/expected.hpp"
#include "../reserved/overlay.hpp"
#include "filesystem.hpp"
#include "overlayfs.hpp"
#include "unionfs.hpp"
#include "dwarfs.hpp"
#include "ciopfs.hpp"
#include "utils.hpp"
#include "layers.hpp"

/**
 * @namespace ns_filesystems
 * @brief FlatImage filesystem layer implementations
 *
 * Contains all filesystem-related components including the orchestration controller, specific
 * filesystem implementations (DwarFS, UnionFS, OverlayFS, CIOPFS), base filesystem interface,
 * and utility functions.
 */

/**
 * @namespace ns_filesystems::ns_controller
 * @brief Filesystem stack orchestration and management
 *
 * Orchestrates the entire FlatImage filesystem layer, managing DwarFS base layers, overlay
 * filesystems (UnionFS/OverlayFS/BWRAP), optional CIOPFS case-folding layer, and janitor
 * cleanup processes. Coordinates mounting, layering, and unmounting of all filesystem
 * components to create the final merged root directory.
 */
namespace ns_filesystems::ns_controller
{

struct Logs
{
  fs::path const path_file_dwarfs;
  fs::path const path_file_ciopfs;
  fs::path const path_file_overlayfs;
  fs::path const path_file_unionfs;
  fs::path const path_file_janitor;
};

struct Config
{
  // Filesystem configuration
  bool const is_casefold;
  uint32_t const compression_level;
  ns_reserved::ns_overlay::OverlayType overlay_type;
  // Main mount point
  fs::path const path_dir_mount;
  // Dedicated mount point for the read-only capsule-scan merge (BUILTIN only).
  // Kept separate from path_dir_mount
  fs::path const path_dir_capsule;
  // Overlayfs / Unionfs
  fs::path const path_dir_work;
  fs::path const path_dir_upper;
  fs::path const path_dir_layers;
  // Ciopfs
  fs::path const path_dir_ciopfs;
  fs::path const path_bin_janitor;
  fs::path const path_bin_self;
  // Extra layers to mount
  ns_layers::Layers const layers;
  // A host-readable merged rootfs is required even when the BUILTIN overlay would
  // otherwise assemble the merge only inside bwrap (e.g. for the capsule scanner,
  // which runs as a host subprocess before bwrap).
  bool const require_host_merge;
};

class Controller
{
  private:
    Logs const m_logs;
    fs::path m_path_dir_mount;
    fs::path m_path_dir_work;
    std::vector<fs::path> m_vec_path_dir_mountpoints;
    std::vector<std::unique_ptr<ns_dwarfs::Dwarfs>> m_dwarfs;
    std::vector<std::unique_ptr<ns_filesystem::Filesystem>> m_filesystems;
    std::unique_ptr<ns_subprocess::Child> m_child_janitor;
    ns_layers::Layers const m_layers;

    Controller(Logs const& logs, Config const& config)
      : m_logs(logs)
      , m_path_dir_mount(config.path_dir_mount)
      , m_path_dir_work(config.path_dir_work)
      , m_vec_path_dir_mountpoints()
      , m_dwarfs()
      , m_filesystems()
      , m_child_janitor(nullptr)
      , m_layers(config.layers)
    {}

    [[nodiscard]] Value<void> mount_dwarfs(fs::path const& path_dir_mount);
    [[nodiscard]] Value<void> mount_ciopfs(fs::path const& path_dir_lower, fs::path const& path_dir_upper);
    [[nodiscard]] Value<void> mount_unionfs(std::vector<fs::path> const& vec_path_dir_layer
      , fs::path const& path_dir_data
      , fs::path const& path_dir_mount
      , bool read_only = false
    );
    [[nodiscard]] Value<void> mount_overlayfs(std::vector<fs::path> const& vec_path_dir_layer
      , fs::path const& path_dir_data
      , fs::path const& path_dir_mount
      , fs::path const& path_dir_workdir
    );
    [[nodiscard]] Value<void> spawn_janitor(fs::path const& path_bin_janitor, fs::path const& path_file_log);

  public:
    [[nodiscard]] static Value<Controller> create(Logs const& logs, Config const& config);
    ~Controller();
    Controller(Controller const&) = delete;
    Controller(Controller&&) = default;
    Controller& operator=(Controller const&) = delete;
    Controller& operator=(Controller&&) = default;
};

/**
 * @brief Creates and initializes a Controller with all filesystem mounts
 *
 * @param logs Log file paths for all filesystem subsystems
 * @param config Filesystem configuration
 * @return Value<Controller> Initialized controller or error if any mount fails
 */
[[nodiscard]] inline Value<Controller> Controller::create(Logs const& logs, Config const& config)
{
  Controller ctrl(logs, config);

  // Mount compressed layers
  Pop(ctrl.mount_dwarfs(config.path_dir_layers));
  // Only mount overlay if there are layers to overlay on top of
  auto layers_mounted = ::ns_filesystems::ns_utils::get_layers_mounted(config.path_dir_layers);
  if(not layers_mounted.empty())
  {
    if ( config.overlay_type == ns_reserved::ns_overlay::OverlayType::UNIONFS )
    {
      logger("D::Overlay type: UNIONFS_FUSE");
      Pop(ctrl.mount_unionfs(layers_mounted, config.path_dir_upper, config.path_dir_mount));
    }
    else if ( config.overlay_type == ns_reserved::ns_overlay::OverlayType::OVERLAYFS )
    {
      logger("D::Overlay type: FUSE_OVERLAYFS");
      Pop(ctrl.mount_overlayfs(layers_mounted, config.path_dir_upper, config.path_dir_mount, config.path_dir_work));
    }
    else
    {
      logger("D::Overlay type: BUILTIN");
      // BUILTIN assembles the overlay inside bwrap's mount namespace, so
      // nothing is merged on the host. A host-side reader (the capsule scanner
      // runs before bwrap) needs a real merged view, so mount a READ-ONLY union
      // at path_dir_mount when requested.
      if(config.require_host_merge)
      {
        logger("D::Mounting read-only host merge at '{}'", config.path_dir_capsule);
        Pop(ctrl.mount_unionfs(layers_mounted, config.path_dir_upper, config.path_dir_capsule, true));
      }
    }
  }
  else
  {
    logger("D::No layers mounted, using upper directory directly");
  }
  // Put casefold over overlay or upper dir
  if (config.is_casefold)
  {
    Ensure(config.overlay_type != ns_reserved::ns_overlay::OverlayType::BUILTIN
      , "E::casefold is incompatible with builtin overlay");
    // When no layers, mount CIOPFS on upper dir directly
    auto const& casefold_source = layers_mounted.empty() ? config.path_dir_upper : config.path_dir_mount;
    Pop(ctrl.mount_ciopfs(casefold_source, config.path_dir_ciopfs));
    logger("D::casefold is enabled");
  }
  else
  {
    logger("D::casefold is disabled");
  }
  // Spawn janitor, make it permissive since flatimage works without it
  ctrl.spawn_janitor(config.path_bin_janitor, logs.path_file_janitor).discard("E::Could not spawn janitor");

  return ctrl;
}

/**
 * @brief Destroy the Controller:: Controller object and
 * stops the janitor if it is running.
 */
inline Controller::~Controller()
{
  // Check if janitor is running
  return_if(not m_child_janitor,,"E::Janitor is not running");
  // Stop janitor loop
  m_child_janitor->kill(SIGTERM);
}

/**
 * @brief Spawns the janitor.
 * In case the parent process fails to clean the mountpoints, this child does it
 *
 * @param path_bin_janitor Path to the janitor executable binary
 * @param path_file_log Path to the log file for janitor output
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> Controller::spawn_janitor(fs::path const& path_bin_janitor
  , fs::path const& path_file_log)
{
  // Spawn
  m_child_janitor = ns_subprocess::Subprocess(path_bin_janitor)
    .with_args(getpid(), path_file_log, this->m_vec_path_dir_mountpoints)
    .with_log_file(path_file_log)
    .spawn();
  // Check if janitor is running
  Ensure(m_child_janitor, "E::Failed to start janitor");
  // Check if child is running
  if(auto pid = m_child_janitor->get_pid(); pid and *pid > 0)
  {
    logger("D::Spawned janitor with PID '{}'", *pid);
  }
  else
  {
    return Error("E::Failed to fork janitor");
  }
  return {};
}

/**
 * @brief Mounts all dwarfs filesystems from the layers collection
 *
 * Iterates through the pre-populated layers (from m_layers) and mounts each one.
 * Layers should be populated before Controller construction using Layers::push_binary()
 * for embedded filesystems and Layers::push() for external layer files.
 *
 * @param path_dir_mount Path to the directory to mount the filesystems
 * @return Value<void> Nothing on success, or error if any mount fails
 */
[[nodiscard]] inline Value<void> Controller::mount_dwarfs(fs::path const& path_dir_mount)
{
  // Filesystem index
  uint64_t index_fs{};

  // Mount all filesystems (both embedded and external)
  for (auto const& [path_file_layer, offset, size] : m_layers.get_layers())
  {
    logger("D::Mounting layer from '{}' with offset '{}'", path_file_layer.filename(), offset);
    // Check if filesystem is of type 'DWARFS'
    continue_if(not ns_dwarfs::is_dwarfs(path_file_layer, offset)
      , "E::Invalid dwarfs filesystem appended on the image"
    );
    // Create mountpoint
    fs::path path_dir_mount_index = path_dir_mount / std::to_string(index_fs);
    Try(fs::create_directories(path_dir_mount_index));
    // Mount filesystem via factory
    auto dwarfs = Pop(ns_dwarfs::Dwarfs::create(getpid()
      , path_dir_mount_index
      , path_file_layer
      , m_logs.path_file_dwarfs
      , offset
      , size
    ));
    this->m_dwarfs.emplace_back(std::move(dwarfs));
    // Include current mountpoint in the mountpoints vector
    m_vec_path_dir_mountpoints.push_back(path_dir_mount_index);
    // Go to next filesystem if exists
    index_fs += 1;
  } // for

  return {};
}

/**
 * @brief Mounts an unionfs filesystem
 *
 * @param vec_path_dir_layer Vector with the directories to be overlayed (bottom-up)
 * @param path_dir_data Directory to store file changes
 * @param path_dir_mount Path to the mountpoint of the unionfs filesystem
 * @param read_only Mount every branch read-only (a host-readable view that never writes the upper)
 * @return Value<void> Nothing on success, or error if mount fails
 */
[[nodiscard]] inline Value<void> Controller::mount_unionfs(std::vector<fs::path> const& vec_path_dir_layer
  , fs::path const& path_dir_data
  , fs::path const& path_dir_mount
  , bool read_only)
{
  auto fs = Pop(ns_unionfs::UnionFs::create(getpid()
    , path_dir_mount
    , path_dir_data
    , m_logs.path_file_unionfs
    , vec_path_dir_layer
    , read_only
  ));
  m_filesystems.emplace_back(std::move(fs));
  m_vec_path_dir_mountpoints.push_back(path_dir_mount);
  return {};
}

/**
 * @brief Mounts a fuse-overlayfs filesystem
 *
 * @param vec_path_dir_layer Vector with the directories to be overlayed (bottom-up)
 * @param path_dir_data Directory to store file changes
 * @param path_dir_mount Path to the mountpoint of the unionfs filesystem
 * @param path_dir_workdir Work directory of fuse-overlayfs
 * @return Value<void> Nothing on success, or error if mount fails
 */
[[nodiscard]] inline Value<void> Controller::mount_overlayfs(std::vector<fs::path> const& vec_path_dir_layer
  , fs::path const& path_dir_data
  , fs::path const& path_dir_mount
  , fs::path const& path_dir_workdir)
{
  auto fs = Pop(ns_overlayfs::Overlayfs::create(getpid()
    , path_dir_mount
    , path_dir_data
    , path_dir_workdir
    , m_logs.path_file_overlayfs
    , vec_path_dir_layer
  ));
  m_filesystems.emplace_back(std::move(fs));
  m_vec_path_dir_mountpoints.push_back(path_dir_mount);
  return {};
}

/**
 * @brief Mounts a fuse-ciopfs filesystem, which is used for case-insensitivity in file paths
 *
 * @param path_dir_lower Directory where the files are stored in
 * @param path_dir_upper Mount point of the fuse-ciopfs filesystem
 * @return Value<void> Nothing on success, or error if mount fails
 */
[[nodiscard]] inline Value<void> Controller::mount_ciopfs(fs::path const& path_dir_lower, fs::path const& path_dir_upper)
{
  auto fs = Pop(ns_ciopfs::Ciopfs::create(getpid()
    , path_dir_lower
    , path_dir_upper
    , m_logs.path_file_ciopfs
  ));
  m_filesystems.emplace_back(std::move(fs));
  m_vec_path_dir_mountpoints.push_back(path_dir_upper);
  return {};
}

} // namespace ns_filesystems::ns_controller

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
