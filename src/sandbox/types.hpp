/**
 * @file types.hpp
 * @author Ruan Formigoni
 * @brief Sandbox shared types
 *
 * Contains shared data structures used by sandbox backends and the config
 * module: user identity (Id, User), overlay configuration, log paths,
 * and bwrap work directory cleanup.
 *
 * This file has minimal dependencies (only std + expected/macro) to avoid
 * circular includes with config.hpp.
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <cstring>
#include <filesystem>
#include <fstream>
#include <format>
#include <sys/stat.h>
#include <unistd.h>

#include "../std/expected.hpp"
#include "../lib/log.hpp"
#include "../macro.hpp"

/**
 * @namespace ns_sandbox
 * @brief Sandbox backend abstraction layer
 */
namespace ns_sandbox
{

namespace
{

namespace fs = std::filesystem;

}

/**
 * @brief A pair of uid and gid mode_t values
 */
struct Id
{
  mode_t uid;
  mode_t gid;
};

/**
 * @brief Overlay filesystem configuration
 */
struct Overlay
{
  std::vector<fs::path> vec_path_dir_layer;
  fs::path path_dir_upper;
  fs::path path_dir_work;
};

/**
 * @brief Log files used by sandbox backends
 */
struct Logs
{
  fs::path const path_file_apparmor;
  fs::path const path_file_capsule;
  Logs(fs::path const& path_dir_log)
    : path_file_apparmor(path_dir_log / "apparmor.log")
    , path_file_capsule(path_dir_log / "capsule.log")
  {
    fs::create_directories(path_file_apparmor.parent_path());
  }
};

/**
 * @brief The representation of a user in the sandbox
 */
struct User
{
  struct Data
  {
    Id id;
    std::string const name;
    std::filesystem::path const path_dir_home;
    std::filesystem::path const path_file_shell;
    std::filesystem::path const path_file_bashrc;
    std::filesystem::path const path_file_passwd;
    /**
    * @brief Generates the passwd file entry
    *
    * @return std::string The passwd file entry
    */
    inline operator std::string()
    {
      return std::format("{}:x:{}:{}:{}:{}:{}", name, id.uid, id.gid, name, path_dir_home.string(), path_file_shell.string());
    }
  } data;

  /**
   * @brief Construct a new User object with the provided user data
   *
   * @param data The user data for the container environment
   */
  User(Data const& data)
    : data(data)
  {}

  /**
   * @brief Writes the passwd entry to the provided file path
   *
   * @return Value<void> Nothing on success, or the respective error
   */
  [[nodiscard]] Value<void> write_passwd(fs::path const& path_file_passwd)
  {
    std::ofstream file_passwd{path_file_passwd};
    Ensure(file_passwd.is_open(), "E::Failed to open passwd file at {}", path_file_passwd);
    file_passwd << std::string{data} << '\n';
    return {};
  }

  /**
  * @brief Writes the bashrc file
  *
  * @return Value<void> Nothing on success, or the respective error
  */
  [[nodiscard]] Value<void> write_bashrc(fs::path const& path_file_bashrc, std::string_view ps1)
  {
    // Open new bashrc file
    std::ofstream file_bashrc{path_file_bashrc};
    Ensure(file_bashrc.is_open(), "E::Failed to open bashrc file at {}", path_file_bashrc);
    // Write custom ps1 or default value
    if(ps1.empty())
    {
      file_bashrc << R"(export PS1="[${FIM_ROOT_ACTIVE:-flatimage}] \W > ")";
    }
    else
    {
      file_bashrc << "export PS1=" << '"' << ps1 << '"';
    }
    return {};
  }
};

/**
 * @brief Cleans up the bwrap work directory
 *
 * Bwrap leaves behind a 'root' owned empty directory.
 * It is possible to remove without root since it is empty after bwrap is finished.
 * Might take some attempts.
 *
 * @param path_dir_work Path to the bwrap work directory to clean
 * @return Value<void> Nothing on success, or the respective error
 * @note Even if it fails, this won't affect the next program execution since the directory is empty
 */
inline Value<void> bwrap_clean(fs::path const& path_dir_work)
{
  // Check if directory exists
  if(not Try(fs::exists(path_dir_work), "E::Could not check bwrap work directory"))
  {
    return {};
  }
  // Try to change permissions
  if(::chmod(path_dir_work.c_str(), 0755) < 0)
  {
    logger("D::Error to modify permissions '{}': '{}'", path_dir_work, strerror(errno));
  }
  // True if the file was deleted
  // False if it did not exist
  // Exception if it cannot be removed: cannot remove all: Read-only file system'
  // Thus, the check is if it throws or not
  Try(fs::remove_all(path_dir_work), "E::Failed to remove bwrap work directory");
  // Success
  return {};
}

} // namespace ns_sandbox

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
