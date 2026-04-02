/**
 * @file roots.hpp
 * @author Ruan Formigoni
 * @brief Root system discovery across upper directory and committed layers
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <set>
#include <sstream>
#include <filesystem>

#include "../std/expected.hpp"
#include "../std/filesystem.hpp"
#include "../lib/subprocess.hpp"
#include "../macro.hpp"
#include "layers.hpp"

namespace ns_filesystems::ns_roots
{

namespace
{

namespace fs = std::filesystem;

}

/// Parsed root name components (e.g., "debian-bookworm" → {name="debian", release="bookworm"})
struct Distribution
{
  std::string name;     // "debian", "alpine", "fedora", etc
  std::string release;  // "bookworm", "v3.21", "42", etc
};

/// Parses a root name into its distribution components
[[nodiscard]] inline Value<Distribution> distribution_parse(std::string const& name_root)
{
  auto pos = name_root.find('-');
  return_if(pos == std::string::npos,
    Error("C::Invalid root name '{}': expected format 'name-release'", name_root));
  return Distribution{
    .name = name_root.substr(0, pos),
    .release = name_root.substr(pos + 1),
  };
}

/**
 * @brief Discovers all root system names from the upper directory and committed layers
 *
 * Combines two sources:
 * 1. Subdirectories in the upper dir (host_data/roots/)
 * 2. Top-level directories in committed DwarFS layers (via dwarfsck --image-size)
 *
 * @param path_dir_roots Path to the upper roots directory
 * @param layers Reference to the Layers object containing committed layer info
 * @param path_bin_dwarfsck Path to the dwarfsck binary
 * @return Set of root directory names found across all sources
 */
[[nodiscard]] inline Value<std::set<std::string>> list(
    fs::path const& path_dir_roots
  , ns_filesystems::ns_layers::Layers const& layers
  , fs::path const& path_bin_dwarfsck)
{
  std::set<std::string> names_root;

  // Collect roots from upper dir (host_data/roots/)
  if(Try(fs::exists(path_dir_roots)))
  {
    for(auto const& entry : fs::directory_iterator(path_dir_roots))
    {
      if(entry.is_directory() and not entry.is_symlink())
      {
        names_root.insert(entry.path().filename().string());
      }
    }
  }

  // Collect roots from committed layers via dwarfsck (no mounting needed)
  for(auto const& [path, offset, size] : layers.get_layers())
  {
    std::ostringstream output;
    std::ostringstream errors;
    auto child = ns_subprocess::Subprocess(path_bin_dwarfsck)
      .with_args("-i", path, "-l", "-O", std::to_string(offset), "--image-size", std::to_string(size))
      .with_stdio(ns_subprocess::Stream::Pipe)
      .with_streams(std::cin, output, errors)
      .spawn();
    int code = child->wait().value_or(1);
    continue_if(code != 0, "W::dwarfsck failed for layer at offset {} in '{}': {}", offset, path, errors.str());
    std::istringstream stream(output.str());
    std::string line;
    while(std::getline(stream, line))
    {
      continue_if(line.empty());
      auto pos = line.find('/');
      names_root.insert(pos != std::string::npos ? line.substr(0, pos) : line);
    }
  }

  return names_root;
}

} // namespace ns_filesystems::ns_roots

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
