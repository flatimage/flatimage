/**
 * @file root.hpp
 * @author Ruan Formigoni
 * @brief Root-name derivation from fim-root builder args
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
#include "../flags.hpp"

/**
 * @namespace ns_cmd::ns_root
 * @brief fim-root command helpers
 *
 * Provides the name-derivation helper used by `fim-root builder install` to
 * derive the managed root directory name from the user's `--from` flag or its
 * `FLATROOT_ARG_FROM` environment fallback.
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
 * @return Derived root name, or empty string if --from is unavailable
 *         (flatroot will emit its own "--from is required" error later;
 *         we do not duplicate it).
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

} // namespace ns_cmd::ns_root

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
