/**
 * @file root.hpp
 * @author Ruan Formigoni
 * @brief Root-name derivation and builder-view configuration for fim-root builder
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <algorithm>
#include <ranges>
#include <string>
#include <vector>

#include "../../std/expected.hpp"
#include "../../lib/env.hpp"
#include "../../macro.hpp"
#include "../../filesystems/controller.hpp"
#include "../../reserved/overlay.hpp"
#include "../flags.hpp"

/**
 * @namespace ns_cmd::ns_root
 * @brief fim-root command helpers
 *
 * Provides the name-derivation helper used by `fim-root builder install` to
 * derive the managed root directory name from the user's `--from` flag or its
 * `FLATROOT_ARG_FROM` environment fallback, and the filesystem-configuration
 * derivation for the builder's merged view of the committed layers.
 */
namespace ns_cmd::ns_root
{

/**
 * @brief Derives a filesystem-safe root name from the --from flag.
 *
 * Scans the builder args for `--from` (as `--from V` or `--from=V`) and, if
 * absent, falls back to the `FLATROOT_ARG_FROM` environment variable.
 * Transforms `:` and `@` to `-` so `debian:bookworm@2024-06-15` becomes
 * `debian-bookworm-2024-06-15` — a legal directory name and the same
 * transformation the user's docs already rely on.
 *
 * @param args The builder args (everything after `fim-root builder`).
 * @return Derived root name, or empty string if --from is unavailable —
 *         legitimate for non-install verbs (search/query/remote/release);
 *         the executor refuses an install without a derivable name.
 */
[[nodiscard]] inline Value<std::string> name_derive(
    std::vector<std::string> const& args)
{
  auto raw = ns_parser::ns_flags::args_find_value(args, "--from");
  if(not raw)
  {
    auto env = ns_env::get_expected<"D">("FLATROOT_ARG_FROM");
    if(env) { raw = *env; }
  }
  if(not raw) { return std::string{}; }
  std::string name = *raw;
  std::ranges::replace(name, ':', '-');
  std::ranges::replace(name, '@', '-');
  return name;
}

/**
 * @brief Derives the builder's merged-view filesystem configuration from the session's
 *
 * The builder runs flatroot as a host subprocess, so the merge must exist on the host:
 * a BUILTIN overlay (assembled inside bwrap's mount namespace, invisible from the host)
 * maps to unionfs for the duration of the install — the same fallback the casefold and
 * bwrap SYS_mount-retry paths use — while explicit FUSE choices (UNIONFS / OVERLAYFS)
 * are kept so the builder writes through the same overlay implementation the application
 * later reads through. Casefold is forced off — CIOPFS is a runtime presentation layer,
 * and the resolver must see the real, case-sensitive tree. No capsule scan happens on
 * the builder path, so the read-only host merge is disabled.
 *
 * @param fuse The session filesystem configuration (config.hpp owns its construction)
 * @return The configuration the builder's Controller mounts with
 */
[[nodiscard]] inline ns_filesystems::ns_controller::Config config_derive_builder(
  ns_filesystems::ns_controller::Config const& fuse)
{
  using ns_reserved::ns_overlay::OverlayType;
  OverlayType const overlay_type = (fuse.overlay_type == OverlayType::BUILTIN)
    ? OverlayType(OverlayType::UNIONFS)
    : fuse.overlay_type;
  return ns_filesystems::ns_controller::Config
  {
    .is_casefold = false,
    .compression_level = fuse.compression_level,
    .overlay_type = overlay_type,
    .path_dir_mount = fuse.path_dir_mount,
    .path_dir_capsule = fuse.path_dir_capsule,
    .path_dir_work = fuse.path_dir_work,
    .path_dir_upper = fuse.path_dir_upper,
    .path_dir_layers = fuse.path_dir_layers,
    .path_dir_ciopfs = fuse.path_dir_ciopfs,
    .path_bin_janitor = fuse.path_bin_janitor,
    .path_bin_self = fuse.path_bin_self,
    .layers = fuse.layers,
    .require_host_merge = false,
  };
}

} // namespace ns_cmd::ns_root

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
