/**
 * @file layers.hpp
 * @author Ruan Formigoni
 * @brief Manages filesystem layers in FlatImage
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <algorithm>
#include <filesystem>
#include <regex>
#include <unistd.h>
#include <iostream>
#include <format>

#include "../../lib/subprocess.hpp"
#include "../../lib/env.hpp"
#include "../../std/expected.hpp"
#include "../../filesystems/layers.hpp"
#include "../../config.hpp"

namespace
{

namespace fs = std::filesystem;

}

/**
 * @namespace ns_layers
 * @brief Filesystem layer management command implementation
 *
 * Implements the fim-layer command. Internal namespaces mirror the CLI hierarchy:
 *   ns_layers::ns_stack    — operations on the committed layer stack
 *   ns_layers::ns_overlay  — operations on the live runtime overlay
 */
namespace ns_layers
{

namespace ns_stack
{

/**
 * @brief Append an existing layer file to the binary's stack
 *
 * @param path_file_binary Target FlatImage binary
 * @param path_file_layer Source layer file to append
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> add(fs::path const& path_file_binary, fs::path const& path_file_layer)
{
  // Open binary file for writing
  std::ofstream file_binary(path_file_binary, std::ios::app | std::ios::binary);
  Ensure(file_binary.is_open(), "E::Failed to open output file '{}'", path_file_binary);
  std::ifstream file_layer(path_file_layer, std::ios::in | std::ios::binary);
  Ensure(file_layer.is_open(), "E::Failed to open input file '{}'", path_file_layer);
  // Get byte size
  uint64_t file_size = Try(fs::file_size(path_file_layer));
  // Write byte size
  file_binary.write(reinterpret_cast<char*>(&file_size), sizeof(file_size));
  char buff[8192];
  while( file_layer.read(buff, sizeof(buff)) or file_layer.gcount() > 0 )
  {
    file_binary.write(buff, file_layer.gcount());
    Ensure(file_binary, "E::Error writing data to file");
  }
  logger("D::Included novel layer from file '{}'", path_file_layer);
  return {};
}

/**
 * @brief Prints the current layer stack (fields index, offset, size, path) via the Printer
 */
inline void list(ns_filesystems::ns_layers::Layers const& layers)
{
  for(uint64_t index = 0; auto const& layer : layers.get_layers())
  {
    std::cout << std::format("{}:{}:{}:{}\n", index, layer.offset, layer.size, layer.path.string());
    ++index;
  }
}

} // namespace ns_stack


namespace ns_overlay
{

namespace
{

enum class CommitMode { BINARY, LAYER, FILE };

/**
 * @brief Compresses a directory into a DwarFS layer file via mkdwarfs
 *
 * @param path_dir_src Source directory
 * @param path_file_dst Destination layer file
 * @param path_file_list Temp file used to materialize the input list
 * @param compression_level Compression level (clamped 0-9)
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> create(fs::path const& path_dir_src
  , fs::path const& path_file_dst
  , fs::path const& path_file_list
  , uint64_t compression_level)
{
  // Find mkdwarfs binary
  auto path_file_mkdwarfs = Pop(ns_env::search_path("mkdwarfs"));
  // Compression level
  Ensure(compression_level <= 9, "E::Out-of-bounds compression level '{}'", compression_level);
  // Search for all viable files to compress
  logger("D::Gathering files to compress...");
  std::ofstream file_list(path_file_list, std::ios::out | std::ios::trunc);
  Ensure(file_list.is_open()
    , "E::Could not open list of files '{}' to compress", path_file_list
  );
  // Check if source directory exists and is a directory
  Ensure(Catch(fs::exists(path_dir_src)).value_or(false), "E::Source directory '{}' does not exist", path_dir_src);
  Ensure(Catch(fs::is_directory(path_dir_src)).value_or(false), "E::Source '{}' is not a directory", path_dir_src);
  // Gather files to compress
  for(auto&& entry = Try(fs::recursive_directory_iterator(path_dir_src))
    ; entry != fs::recursive_directory_iterator()
    ; ++entry)
  {
    // Get full file path to entry
    fs::path path_entry = entry->path();
    // Regular file or symlink
    if(entry->is_regular_file() or entry->is_symlink())
    {
      file_list
        << path_entry.lexically_relative(path_dir_src).string()
        << '\n';
    }
    // Is a directory
    else if(entry->is_directory())
    {
      // Ignore directory as it is not traverseable
      if(::access(path_entry.c_str(), R_OK | X_OK) != 0)
      {
        logger("W::Insufficient permissions to enter directory '{}'", path_entry);
        entry.disable_recursion_pending();
        continue;
      }
      // Add empty directory to the list
      if(Catch(fs::is_empty(path_entry)).value_or(false))
      {
        file_list
          << path_entry.lexically_relative(path_dir_src).string()
          << '\n';
      }
    }
    // Unsupported for compression
    else
    {
      logger("D::Ignoring file '{}'", path_entry);
    }
  }
  file_list.close();

  // Compress filesystem
  logger("D::Compression level: '{}'", compression_level);
  logger("D::Compress filesystem to '{}'", path_file_dst);
  Pop(ns_subprocess::Subprocess(path_file_mkdwarfs)
    .with_args("-f")
    .with_args("-i", path_dir_src, "-o", path_file_dst)
    .with_args("-l", compression_level)
    .with_args("--input-list", path_file_list)
    .spawn()->wait());
  return{};
}

/**
 * @brief Finds the next available layer-NNN.layer number in the managed layers directory
 */
[[nodiscard]] inline Value<uint64_t> find_next_layer_number(fs::path const& path_dir_layers)
{
  // Check if layers directory is accessible
  if (not Try(fs::exists(path_dir_layers)) or not Try(fs::is_directory(path_dir_layers)))
  {
    return Error("E::Layers directory is missing or not a directory");
  }
  // Get current layers
  std::regex regex_layer(R"(layer-[0-9]+\.layer)");
  auto vec = Try(fs::directory_iterator(path_dir_layers)
    | std::views::filter([](auto&& e){ return e.is_regular_file(); })
    | std::views::transform([](auto&& e){ return e.path().filename().string(); })
    | std::views::filter([&](auto&& e){ return std::regex_search(e, regex_layer); })
    | std::views::transform([](auto&& e){ return std::stoi(e.substr(6, e.substr(6).find('.'))); })
    | std::ranges::to<std::vector<int>>()
  );
  // Get max layer number
  int next = (vec.empty())? 0 : *std::ranges::max_element(vec) + 1;
  Ensure(next <= 999, "E::Maximum number of layers exceeded");
  return next;
}

/**
 * @brief Routes a freshly-produced layer file to a destination based on commit mode
 *
 * @param path_file_binary Target FlatImage binary (used by BINARY mode)
 * @param path_file_layer_tmp Source layer file (will be consumed)
 * @param mode Destination mode
 * @param path_dst Destination dir (LAYER) or file path (FILE); ignored for BINARY
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> commit_mode(
    fs::path const& path_file_binary
  , fs::path const& path_file_layer_tmp
  , CommitMode mode
  , std::optional<fs::path> const& path_dst = std::nullopt)
{
  switch(mode)
  {
    case CommitMode::BINARY:
    {
      // Include filesystem in the image
      Pop(ns_stack::add(path_file_binary, path_file_layer_tmp));
      // Remove layer file
      Ensure(Catch(fs::remove(path_file_layer_tmp)).value_or(false)
        , "E::Could not erase layer file '{}'", path_file_layer_tmp.string()
      );
      logger("D::Filesystem appended to binary without errors");
    }
    break;
    case CommitMode::LAYER:
    {
      Ensure(path_dst.has_value(), "E::Layer mode requires a destination directory");
      Ensure(Catch(fs::is_directory(path_dst.value())).value_or(false)
        , "E::Destination should be a directory"
      );
      // Find next available layer number, return on error
      uint64_t layer_num = Pop(find_next_layer_number(path_dst.value()));
      // Create layer path as layer-xxx.layer
      fs::path layer_path = path_dst.value() / std::format("layer-{:03d}.layer", layer_num);
      logger("D::Layer number: {}", layer_num);
      logger("D::Layer path: {}", layer_path);
      // Move layer file to layers directory, or return on error
      Try(fs::rename(path_file_layer_tmp, layer_path));
      logger("D::Layer saved to '{}'", layer_path.string());
    }
    break;
    case CommitMode::FILE:
    {
      // Return if no destination file was specified
      Ensure(path_dst.has_value(), "E::File mode requires a destination path");
      // Return if file exists or check fails
      Ensure(not Try(fs::exists(path_dst.value())), "E::Destination file already exists");
      // Move layer file to destination, or return on error
      Try(fs::rename(path_file_layer_tmp, path_dst.value()));
      logger("D::Layer saved to '{}'", path_dst.value().string());
    }
    break;
  }
  return {};
}

/**
 * @brief After a live-overlay commit, prune the source files referenced in the input list
 *
 * Reads the file list (each line a path relative to the overlay root), removes each file,
 * and removes the parent directory if it becomes empty. Best-effort: logs warnings on failure.
 */
inline void prune_overlay_source(fs::path const& path_dir_src, fs::path const& path_file_list)
{
  std::ifstream file_list(path_file_list);
  if (not file_list.is_open())
  {
    logger("W::Could not open file list for erasing files...");
    return;
  }
  std::string line;
  while(std::getline(file_list, line))
  {
    fs::path path_file_target = path_dir_src / line;
    fs::path path_dir_parent = path_file_target.parent_path();
    // Remove target file, permissive
    if(not Catch(fs::remove(path_file_target)).value_or(false))
    {
      logger("W::Could not remove file {}", path_file_target.string());
    }
    // Remove empty directory, permissive
    if(Catch(fs::is_empty(path_dir_parent)).value_or(false))
    {
      if(not Catch(fs::remove(path_dir_parent)).value_or(false))
      {
        logger("W::Could not remove directory {}", path_dir_parent.string());
      }
    }
  }
  logger("D::Finished erasing files");
}

} // anonymous namespace

/**
 * @brief Save a layer artifact from a source to a destination
 *
 * Source defaults to the live overlay (`fuse.path_dir_upper`). Destination defaults to the
 * FlatImage binary (appends to the in-binary stack). When `path_to` resolves to an existing
 * directory, an auto-numbered `layer-NNN.layer` is written inside it. When `path_to` is a
 * file path (existing file or non-existent), the layer is written there literally.
 *
 * When `path_from` is unset (the live-overlay case), the source files referenced by the
 * compressed layer are pruned from the overlay after a successful save.
 *
 * @param fim FlatImage configuration
 * @param fuse Filesystem controller config (provides path_dir_upper, compression_level)
 * @param path_from Optional explicit source directory (nullopt → live overlay)
 * @param path_to Optional explicit destination (nullopt → binary)
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> save(
    ns_config::FlatImage const& fim
  , ns_filesystems::ns_controller::Config const& fuse
  , std::optional<fs::path> const& path_from
  , std::optional<fs::path> const& path_to)
{
  // Resolve source
  fs::path path_dir_src = path_from.value_or(fuse.path_dir_upper);
  bool is_live_overlay = not path_from.has_value();

  // Resolve destination mode
  CommitMode mode;
  std::optional<fs::path> path_dst;
  if (not path_to.has_value())
  {
    mode = CommitMode::BINARY;
  }
  else if (Catch(fs::is_directory(*path_to)).value_or(false))
  {
    mode = CommitMode::LAYER;
    path_dst = *path_to;
  }
  else
  {
    mode = CommitMode::FILE;
    path_dst = *path_to;
  }

  // Compress source into a temp layer file
  fs::path path_file_layer_tmp = fim.path.dir.host_data_tmp / "layer.tmp";
  fs::path path_file_list_tmp = fim.path.dir.host_data_tmp / "compression.list";
  Pop(create(path_dir_src, path_file_layer_tmp, path_file_list_tmp, fuse.compression_level));

  // Route to destination
  Pop(commit_mode(fim.path.bin.self, path_file_layer_tmp, mode, path_dst));

  // For the live-overlay case, prune the source files now that they're committed
  if (is_live_overlay)
  {
    prune_overlay_source(path_dir_src, path_file_list_tmp);
  }

  return {};
}

} // namespace ns_overlay

} // namespace ns_layers

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
