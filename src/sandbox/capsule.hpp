/**
 * @file capsule.hpp
 * @author Ruan Formigoni
 * @brief Resolves the flatcapsule manifest at sandbox-launch time
 *
 * @copyright Copyright (c) 2026 Ruan Formigoni
 *
 * Wraps invocation of the embedded flatcapsule binary and parsing of its
 * `manifest.json` output. The data model lives in `db/capsule.hpp`; this
 * module owns only the launch-side concerns: spawn flatcapsule subprocess,
 * read+deserialize the manifest. Every sandbox launch reruns flatcapsule
 * (no on-disk caching) so the manifest always reflects the host's current
 * state — driver upgrades, sound-server changes, and host package updates
 * never produce stale binds. The launcher consumes the parsed
 * `ns_db::ns_capsule::Manifest` to inject `--ro-bind` and `--setenv`
 * arguments into the bwrap argv so that the host's GPU userspace stack
 * (libGL/libvulkan/ld-linux closure) and audio userspace stack
 * (libpulse/libasound/libpipewire/libjack closure plus the ALSA bridge
 * plugins, alsa.conf.d redirect, and UCM/topology mirrors) are mapped over
 * the rootfs's at sandbox launch time.
 */

#pragma once

#include <filesystem>
#include <fstream>

#include "../db/capsule.hpp"
#include "../lib/log.hpp"
#include "../lib/subprocess.hpp"
#include "../macro.hpp"
#include "../std/expected.hpp"

/**
 * @namespace ns_sandbox::ns_capsule
 * @brief Launch-time resolution of flatcapsule's manifest
 */
namespace ns_sandbox::ns_capsule
{

namespace
{

namespace fs = std::filesystem;

}

/**
 * @brief Runs flatcapsule against the rootfs and host, then deserialises
 *        the manifest it produced.
 *
 * @param path_bin_flatcapsule Absolute path to the extracted flatcapsule binary
 * @param path_dir_out Output dir for this rootfs (e.g. host_data/flatcapsule/<root>)
 * @param path_dir_rootfs Resolved sandbox rootfs (the dir bwrap will mount as /)
 * @param path_dir_host_prefix Sandbox-side path the launcher binds host root at
 *   (typically `fim.path.dir.runtime_host`). Captured-libs symlink targets are
 *   emitted with this prefix; the launcher must already bind host at it.
 * @param path_file_log Log file that flatcapsule's stdout/stderr is redirected
 *   into, so its diagnostics never leak onto the launched application's stdout.
 * @return Value<ns_db::ns_capsule::Manifest> Parsed manifest, or error
 */
[[nodiscard]] inline Value<ns_db::ns_capsule::Manifest> resolve_manifest(fs::path const& path_bin_flatcapsule
  , fs::path const& path_dir_out
  , fs::path const& path_dir_rootfs
  , fs::path const& path_dir_host_prefix
  , fs::path const& path_file_log) noexcept
{
  Try(fs::create_directories(path_dir_out));
  logger("I::CAPSULE: generating manifest at '{}'", path_dir_out);
  int code = Pop(ns_subprocess::Subprocess(path_bin_flatcapsule)
    .with_args("generate"
      , path_dir_rootfs.string()
      , path_dir_out.string()
      , "--host",        "/"
      , "--host-prefix", path_dir_host_prefix.string())
    .with_stdio(ns_subprocess::Stream::Pipe)
    .with_log_file(path_file_log)
    .spawn()->wait()
    , "E::flatcapsule generate failed to spawn");
  Ensure(code == 0, "E::flatcapsule generate exited with code {}", code);
  fs::path path_file_manifest = path_dir_out / "manifest.json";
  Ensure(Try(fs::exists(path_file_manifest)), "E::flatcapsule generate did not produce '{}'", path_file_manifest);
  std::ifstream stream(path_file_manifest, std::ios::in);
  Ensure(stream.is_open(), "E::Failed to open '{}'", path_file_manifest);
  return ns_db::ns_capsule::deserialize(stream);
}

} // namespace ns_sandbox::ns_capsule

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
