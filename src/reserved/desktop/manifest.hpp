/**
 * @file manifest.hpp
 * @author Ruan Formigoni
 * @brief Manages the desktop manifest reserved space (JSON config)
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <string>
#include <filesystem>

#include "../../std/expected.hpp"
#include "../../macro.hpp"
#include "../reserved.hpp"

/**
 * @namespace ns_reserved::ns_desktop::ns_manifest
 * @brief Desktop manifest data storage in reserved space
 *
 * This namespace manages desktop integration configuration stored as a JSON string in
 * the binary's reserved space. It stores data for generating .desktop
 * files, including application name, categories, MIME types, and other XDG desktop entry
 * metadata used for system integration.
 */
namespace ns_reserved::ns_desktop::ns_manifest
{

namespace
{

namespace fs = std::filesystem;

}

/**
 * @brief Writes the manifest json string to the target binary
 *
 * @param path_file_binary Target binary to write the json string
 * @param json Json string to write to the target file as binary data
 * @return Value<void> Nothing on success, or the respective error message
 */
inline Value<void> write(fs::path const& path_file_binary, std::string_view const& json)
{
  uint64_t space_available = ns_reserved::FIM_RESERVED_OFFSET_DESKTOP_MANIFEST_END - ns_reserved::FIM_RESERVED_OFFSET_DESKTOP_MANIFEST_BEGIN;
  uint64_t space_required = json.size();
  Ensure(space_available > space_required, "E::Not enough space to fit json data");
  Pop(ns_reserved::write(path_file_binary
    , FIM_RESERVED_OFFSET_DESKTOP_MANIFEST_BEGIN
    , FIM_RESERVED_OFFSET_DESKTOP_MANIFEST_END
    , json.data()
    , json.size()
  ));
  return {};
}

/**
 * @brief Reads the manifest json string from the target binary
 *
 * @param path_file_binary Target binary to read the json string from
 * @return On success it returns the read data, or the respective error message
 */
inline Value<std::string> read(fs::path const& path_file_binary)
{
  uint64_t offset_begin = ns_reserved::FIM_RESERVED_OFFSET_DESKTOP_MANIFEST_BEGIN;
  uint64_t size = ns_reserved::FIM_RESERVED_OFFSET_DESKTOP_MANIFEST_END - offset_begin;
  auto buffer = std::make_unique<char[]>(size);
  Pop(ns_reserved::read(path_file_binary, offset_begin, buffer.get(), size));
  return buffer.get();
}

} // namespace ns_reserved::ns_desktop::ns_manifest

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
