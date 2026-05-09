/**
 * @file capsule.hpp
 * @author Ruan Formigoni
 * @brief Defines the data model for flatcapsule's manifest.json
 *
 * @copyright Copyright (c) 2026 Ruan Formigoni
 */

#pragma once

#include <filesystem>
#include <fstream>
#include <optional>
#include <sstream>
#include <string>
#include <vector>

#include "../std/expected.hpp"
#include "db.hpp"

/**
 * @namespace ns_db::ns_capsule
 * @brief Read-only data model for flatcapsule's per-launch manifest
 *
 * Mirrors the schema defined in `flatcapsule/src/manifest.rs`. flatcapsule
 * is the producer; flatimage is read-only on this side, so only
 * `deserialize` is exposed (no serialize counterpart). The launcher consumes
 * the parsed `Manifest` to inject `--ro-bind` and `--setenv` arguments into
 * the bwrap argv at sandbox launch.
 */
namespace ns_db::ns_capsule
{

namespace
{

namespace fs = std::filesystem;

}

/**
 * @brief Per-architecture record of the flatcapsule manifest
 *
 * Mirrors `ArchManifest` in flatcapsule/src/manifest.rs. All path fields are
 * in the form they appear in the manifest: `path_dir_lib` is relative to the
 * cache dir; `path_file_pt_interp`, `paths_file_pt_interp_aliases`, and
 * `path_file_pt_interp_canonical` are absolute paths in the rootfs's
 * namespace; `path_file_ld_linux_override` is an absolute host path.
 * `path_file_pt_interp_canonical` is the symlink-resolved real-file
 * destination — bind `path_file_ld_linux_override` over it and ignore the
 * raw `path_file_pt_interp`/`paths_file_pt_interp_aliases`. Matched-pair
 * invariant with the override: `Some` iff `path_file_ld_linux_override` is
 * `Some`.
 */
struct ArchManifest
{
  /// Multiarch tuple identifying this architecture (`x86_64-linux-gnu`,
  /// `i386-linux-gnu`, …); doubles as the per-arch lib subdirectory name.
  std::string tuple;
  /// Relative path under the cache dir to this architecture's captured-libs
  /// directory; the launcher binds it in and prepends it to the loader's
  /// search list.
  std::string path_dir_lib;
  /// The host's dynamic-loader path on the host (outer) namespace, present
  /// iff the host's libc was captured; `nullopt` leaves the rootfs's own
  /// loader in place.
  std::optional<std::string> path_file_ld_linux_override;
  /// Canonical path the kernel reads from this arch's binaries' ELF
  /// interpreter field; the launcher binds `path_file_ld_linux_override`
  /// over it when the override is set.
  std::string path_file_pt_interp;
  /// Distro-specific alternative paths pointing at the same loader; the
  /// launcher binds the override over each that exists in the rootfs.
  std::vector<std::string> paths_file_pt_interp_aliases;
  /// `path_file_pt_interp` and its aliases resolved through the rootfs's
  /// symlinks to a single real-file destination
  std::optional<std::string> path_file_pt_interp_canonical;
  /// Sandbox-side `spa-0.2/` paths the launcher binds the captured
  /// SPA plugin tree at, in priority order.
  std::vector<std::string> paths_dir_spa_plugin_aliases;
  /// Sandbox-side `alsa-lib/` paths the launcher binds the captured
  /// ALSA bridge plugin tree at, in priority order.
  std::vector<std::string> paths_dir_alsa_plugin_aliases;
};

/**
 * @brief Top-level flatcapsule manifest
 *
 * Mirrors `Manifest` in flatcapsule/src/manifest.rs. `path_dir_vulkan_icd`
 * is relative to the cache dir; an empty string means flatcapsule did not
 * rewrite the host's ICDs. The `path_dir_alsa_*` and `audio_server` fields
 * are present iff `flatcapsule generate` was invoked with `--kind` covering
 * audio (i.e. `audio` or `all`)
 */
struct Manifest
{
  /// One entry per captured architecture, in writer-emitted order;
  /// single-element on a single-arch rootfs, multi-element on multilib
  std::vector<ArchManifest> archs;
  /// Relative path under the cache dir to the rewritten Vulkan ICD
  /// directory
  std::string path_dir_vulkan_icd;
  /// Relative path under the output dir to the alsa.conf.d redirect
  /// file (`etc/alsa/conf.d/99-pipewire-default.conf` on a PipeWire
  /// host, or `etc/alsa/conf.d/50-pulseaudio.conf` on a PulseAudio
  /// host)
  std::optional<std::string> path_file_alsa_config;
  /// Relative subdirectory under each holding the captured ALSA bridge plugins
  /// (`libasound_module_pcm_pipewire.so` and friends).
  std::optional<std::string> path_dir_alsa_plugin;
  /// Relative subdirectory holding the captured PipeWire SPA support plugins
  /// (`libspa-support.so`, `libspa-dbus.so`, `libspa-journal.so`)
  std::optional<std::string> path_dir_spa_plugin;
  /// Relative path under the cache dir to the mirrored ALSA data tree
  /// (typically `"share/alsa"`), holding the host's UCM configs as a
  /// tree of symlinks pointing back at the host through the launcher's
  /// host-bind prefix.
  std::optional<std::string> path_dir_alsa_data;
  /// Relative path under the cache dir to the mirrored PipeWire client
  /// config tree (typically `"share/pipewire"`), holding `client.conf`,
  /// `client-rt.conf`, `jack.conf`, `pulse.conf`, etc. as a tree of
  /// symlinks pointing back at the host's `/usr/share/pipewire/`.
  std::optional<std::string> path_dir_pipewire_data;
  /// Relative path under the cache dir to the mirrored SOF firmware
  /// topology directory (typically `"lib/firmware/intel/sof-tplg"`),
  /// used by Intel laptops with on-die DSPs.
  std::optional<std::string> path_dir_alsa_topology;
  /// Sound server kebab-case label as detected by flatcapsule:
  /// `"pipewire"`, `"pulseaudio"`, or `"alsa-only"`.
  std::optional<std::string> audio_server;
};

/**
 * @brief Deserializes a JSON string into a `Manifest`
 *
 * @param str_raw_json The json string which to deserialize
 * @return The `Manifest` on success, or the respective error
 */
[[nodiscard]] inline Value<Manifest> deserialize(std::string_view str_raw_json) noexcept
{
  Ensure(not str_raw_json.empty(), "W::Empty json data");
  auto db = Pop(ns_db::from_string(str_raw_json));
  Manifest manifest;
  manifest.path_dir_vulkan_icd = db("path_dir_vulkan_icd").template value<std::string>().or_default();
  for(auto&& [_, entry] : db("archs").items())
  {
    ArchManifest arch;
    arch.tuple                        = Pop(entry("tuple").template value<std::string>(), "E::Manifest entry missing 'tuple'");
    arch.path_dir_lib                 = Pop(entry("path_dir_lib").template value<std::string>(), "E::Manifest entry missing 'path_dir_lib'");
    arch.path_file_pt_interp          = Pop(entry("path_file_pt_interp").template value<std::string>(), "E::Manifest entry missing 'path_file_pt_interp'");
    arch.paths_file_pt_interp_aliases = entry("paths_file_pt_interp_aliases").template value<std::vector<std::string>>().or_default();
    arch.paths_dir_spa_plugin_aliases = entry("paths_dir_spa_plugin_aliases").template value<std::vector<std::string>>().or_default();
    arch.paths_dir_alsa_plugin_aliases = entry("paths_dir_alsa_plugin_aliases").template value<std::vector<std::string>>().or_default();
    if(auto v = entry("path_file_ld_linux_override").template value<std::string>(); v.has_value() and not v.value().empty())
    {
      arch.path_file_ld_linux_override = std::move(v.value());
    }
    if(auto v = entry("path_file_pt_interp_canonical").template value<std::string>();
       v.has_value() and not v.value().empty())
    {
      arch.path_file_pt_interp_canonical = std::move(v.value());
    }
    manifest.archs.push_back(std::move(arch));
  }
  // Audio fields. Each is optional on the wire — flatcapsule emits them
  // with serde's `skip_serializing_if = "Option::is_none"`, so a
  // `--kind=gpu` run produces a manifest without these keys at all. We
  // populate the C++ optional only when the JSON has the key AND its
  // value is a non-empty string, matching the launcher's downstream
  // `has_value()` check.
  if(auto v = db("path_file_alsa_config").template value<std::string>(); v.has_value() and not v.value().empty())
  {
    manifest.path_file_alsa_config = std::move(v.value());
  }
  if(auto v = db("path_dir_alsa_plugin").template value<std::string>(); v.has_value() and not v.value().empty())
  {
    manifest.path_dir_alsa_plugin = std::move(v.value());
  }
  if(auto v = db("path_dir_spa_plugin").template value<std::string>(); v.has_value() and not v.value().empty())
  {
    manifest.path_dir_spa_plugin = std::move(v.value());
  }
  if(auto v = db("path_dir_alsa_data").template value<std::string>(); v.has_value() and not v.value().empty())
  {
    manifest.path_dir_alsa_data = std::move(v.value());
  }
  if(auto v = db("path_dir_pipewire_data").template value<std::string>(); v.has_value() and not v.value().empty())
  {
    manifest.path_dir_pipewire_data = std::move(v.value());
  }
  if(auto v = db("path_dir_alsa_topology").template value<std::string>(); v.has_value() and not v.value().empty())
  {
    manifest.path_dir_alsa_topology = std::move(v.value());
  }
  if(auto v = db("audio_server").template value<std::string>(); v.has_value() and not v.value().empty())
  {
    manifest.audio_server = std::move(v.value());
  }
  return manifest;
}

/**
 * @brief Deserializes an input string stream into a `Manifest`
 *
 * @param stream_raw_json The json input stream which to deserialize
 * @return The `Manifest` on success, or the respective error
 */
[[nodiscard]] inline Value<Manifest> deserialize(std::ifstream& stream_raw_json) noexcept
{
  std::stringstream ss;
  ss << stream_raw_json.rdbuf();
  return deserialize(ss.str());
}

} // namespace ns_db::ns_capsule

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
