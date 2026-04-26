/**
 * @file mimetype.hpp
 * @author Ruan Formigoni
 * @brief Manages the desktop mimetype (MIME XML body) reserved space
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
 * @namespace ns_reserved::ns_desktop::ns_mimetype
 * @brief Stored MIME type XML content (user override)
 *
 * Stores a user-provided MIME type XML body in the binary's reserved space. When
 * empty, integrate() falls back to generating the body from the manifest's name.
 * When non-empty, the stored content takes precedence.
 */
namespace ns_reserved::ns_desktop::ns_mimetype
{

namespace
{

namespace fs = std::filesystem;

}

/**
 * @brief Writes the MIME XML content to the target binary
 *
 * @param path_file_binary Target binary to write the content to
 * @param content Content to write
 * @return Value<void> Nothing on success, or the respective error message
 */
inline Value<void> write(fs::path const& path_file_binary, std::string_view const& content)
{
  uint64_t space_available = ns_reserved::FIM_RESERVED_OFFSET_DESKTOP_MIMETYPE_END - ns_reserved::FIM_RESERVED_OFFSET_DESKTOP_MIMETYPE_BEGIN;
  uint64_t space_required = content.size();
  Ensure(space_available > space_required, "E::Not enough space to fit mimetype content");
  Pop(ns_reserved::write(path_file_binary
    , FIM_RESERVED_OFFSET_DESKTOP_MIMETYPE_BEGIN
    , FIM_RESERVED_OFFSET_DESKTOP_MIMETYPE_END
    , content.data()
    , content.size()
  ));
  return {};
}

/**
 * @brief Reads the MIME XML content from the target binary
 *
 * @param path_file_binary Target binary to read from
 * @return On success it returns the stored content (empty string if slot is empty),
 *         or the respective error message
 */
inline Value<std::string> read(fs::path const& path_file_binary)
{
  uint64_t offset_begin = ns_reserved::FIM_RESERVED_OFFSET_DESKTOP_MIMETYPE_BEGIN;
  uint64_t size = ns_reserved::FIM_RESERVED_OFFSET_DESKTOP_MIMETYPE_END - offset_begin;
  auto buffer = std::make_unique<char[]>(size);
  Pop(ns_reserved::read(path_file_binary, offset_begin, buffer.get(), size));
  return buffer.get();
}

} // namespace ns_reserved::ns_desktop::ns_mimetype

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
