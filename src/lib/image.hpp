/**
 * @file image.hpp
 * @author Ruan Formigoni
 * @brief A library for operations on image files
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <filesystem>

#include "env.hpp"
#include "log.hpp"
#include "subprocess.hpp"

/**
 * @namespace ns_image
 * @brief Image processing utilities
 *
 * A thin wrapper around the bundled ImageMagick (`magick`) for the image operations
 * desktop integration needs. Decoding is delegated entirely to ImageMagick, which reads
 * raster inputs (PNG/JPEG) and rasterizes vector inputs (SVG) without this code linking
 * an image-decoding library of its own.
 */
namespace ns_image
{

namespace
{

namespace fs = std::filesystem;

} // namespace

/**
 * @brief Resizes an image to fit within width x height, preserving aspect ratio
 *
 * Delegates to the bundled ImageMagick: the image is fit within the WxH box (the longer
 * side becomes the limiting dimension), aspect ratio is preserved, and metadata is
 * stripped. The destination format is inferred from `path_file_dst`'s extension, so a
 * vector input (e.g. SVG) is rasterized into that format.
 *
 * @param path_file_src Path to the input image file (png/jpg/jpeg/svg)
 * @param path_file_dst Path to the output image file (format inferred from extension)
 * @param width Maximum width of the output image, in pixels
 * @param height Maximum height of the output image, in pixels
 * @return Value<void> Nothing on success, or the respective error
 */
inline Value<void> resize(fs::path const& path_file_src
  , fs::path const& path_file_dst
  , uint32_t width
  , uint32_t height)
{
  Ensure(Try(fs::is_regular_file(path_file_src))
    , "E::File '{}' does not exist or is not a regular file", path_file_src
  );
  fs::path path_bin_magick = Pop(ns_env::search_path("magick"));
  logger("D::Resizing '{}' to fit {}x{} -> '{}'", path_file_src, width, height, path_file_dst);
  auto child = ns_subprocess::Subprocess(path_bin_magick)
    .with_args(path_file_src)
    .with_args("-resize", std::format("{}x{}", width, height))
    .with_args("-strip")
    .with_args(path_file_dst)
    .spawn();
  Ensure(child, "E::Failed to spawn magick to resize '{}'", path_file_src);
  int code = child->wait().value_or(-1);
  Ensure(code == 0, "E::magick failed to resize '{}' (exit code {})", path_file_src, code);
  return {};
}

} // namespace ns_image

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
