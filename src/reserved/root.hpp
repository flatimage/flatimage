/**
 * @file root.hpp
 * @author Ruan Formigoni
 * @brief Manages the active root selection reserved space
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <string>
#include <filesystem>

#include "../std/expected.hpp"
#include "../macro.hpp"
#include "reserved.hpp"

/**
 * @namespace ns_reserved::ns_root
 * @brief Active root selection storage in reserved space
 *
 * This namespace manages the active root system name stored in the binary's
 * reserved space. The name identifies which root directory under
 * FIM_DIR_DATA/roots/ should be used as the filesystem root for the container.
 * Examples: "debian-bookworm", "arch-current", "alpine-v3.21", "fedora-42".
 */
namespace ns_reserved::ns_root
{

namespace
{

namespace fs = std::filesystem;

}

/**
 * @brief Writes the active root name to the flatimage binary
 *
 * @param path_file_binary Target binary to write the root name
 * @param name Root name string (e.g., "debian-bookworm")
 * @return Value<void> Nothing on success, or the respective error message
 */
inline Value<void> write(fs::path const& path_file_binary, std::string_view const& name)
{
  uint64_t space_available = ns_reserved::FIM_RESERVED_OFFSET_ROOT_END - ns_reserved::FIM_RESERVED_OFFSET_ROOT_BEGIN;
  uint64_t space_required = name.size();
  return_if(space_available <= space_required, Error("E::Not enough space to fit root name"));
  Pop(ns_reserved::write(path_file_binary
    , FIM_RESERVED_OFFSET_ROOT_BEGIN
    , FIM_RESERVED_OFFSET_ROOT_END
    , name.data()
    , name.size()
  ));
  return {};
}

/**
 * @brief Reads the active root name from the flatimage binary
 *
 * @param path_file_binary Target binary to read the root name from
 * @return On success it returns the root name, or the respective error message
 */
inline Value<std::string> read(fs::path const& path_file_binary)
{
  uint64_t offset_begin = ns_reserved::FIM_RESERVED_OFFSET_ROOT_BEGIN;
  uint64_t size = ns_reserved::FIM_RESERVED_OFFSET_ROOT_END - offset_begin;
  auto buffer = std::make_unique<char[]>(size);
  Pop(ns_reserved::read(path_file_binary, offset_begin, buffer.get(), size));
  return buffer.get();
}

} // namespace ns_reserved::ns_root

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
