/**
 * @file recipe.hpp
 * @author Ruan Formigoni
 * @brief Manages recipes in FlatImage
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <filesystem>
#include <fstream>
#include <string>

#include "../../lib/subprocess.hpp"
#include "../../lib/log.hpp"
#include "../../std/expected.hpp"
#include "../../std/filesystem.hpp"
#include "../../db/recipe.hpp"
#include "../../config.hpp"
#include "desktop.hpp"

namespace
{

namespace fs = std::filesystem;

/**
 * @brief Constructs the path to a recipe file in the local cache
 *
 * @param path_dir_download Directory where recipes are cached
 * @param distro Distribution name (e.g., "debian")
 * @param release Release name (e.g., "bookworm")
 * @param recipe Name of the recipe
 * @return fs::path Path to the recipe JSON file
 */
inline fs::path get_path_recipe(
    fs::path const& path_dir_download
  , std::string const& distro
  , std::string const& release
  , std::string const& recipe
)
{
  return path_dir_download / "recipes" / distro / release / std::format("{}.json", recipe);
}

} // namespace

/**
 * @namespace ns_recipe
 * @brief Package recipe command implementation
 *
 * Implements the fim-recipe command for installing distribution-specific package recipes.
 * Handles recipe downloading from remote repositories as archive tarballs, dependency resolution,
 * package installation via flatroot, and recipe caching.
 * Supports pre-configured software bundles like audio, GPU drivers, and desktop environments.
 */
namespace ns_recipe
{

/**
 * @brief Loads a recipe from local cache
 *
 * @param distro Distribution name (e.g., "debian")
 * @param release Release name (e.g., "bookworm")
 * @param path_dir_download Directory where recipes are cached
 * @param recipe Name of the recipe to load
 * @return Value<ns_db::ns_recipe::Recipe> Recipe object with contents on success, or the respective error
 */
[[nodiscard]] inline Value<ns_db::ns_recipe::Recipe> load_recipe(
    std::string const& distro
  , std::string const& release
  , fs::path const& path_dir_download
  , std::string const& recipe
)
{
  // Construct path to local recipe file
  fs::path path_file_recipe = get_path_recipe(path_dir_download, distro, release, recipe);
  // Check if recipe file exists locally
  return_if(not Try(fs::exists(path_file_recipe)),
    Error("E::Recipe '{}' not found locally. Run 'fim-recipe fetch' first.", recipe));
  // Read the local JSON file
  std::ifstream file(path_file_recipe);
  return_if(not file.is_open(),
    Error("E::Could not open recipe file '{}'", path_file_recipe.string()));
  // Read json contents
  std::string json_contents((std::istreambuf_iterator<char>(file)), std::istreambuf_iterator<char>());
  // Check if contents are empty
  return_if(json_contents.empty(), Error("E::Empty json file"));
  // Parse JSON and return
  return Pop(ns_db::ns_recipe::deserialize(json_contents), "E::Could not parse json file");
}

/**
 * @brief Fetches all recipes from the remote repository as a tarball
 *
 * Downloads the archive tarball from the configured remote URL, extracts it
 * into the local recipes cache directory, replacing any existing cache.
 *
 * @param url_remote Remote URL pointing to the archive tarball
 * @param path_bin_wget Path to wget binary
 * @param path_bin_tar Path to tar binary
 * @param path_dir_download Directory where recipes are cached
 * @return Value<void> Nothing on success, or error on failure
 */
[[nodiscard]] inline Value<void> fetch(
    std::string const& url_remote
  , fs::path const& path_bin_wget
  , fs::path const& path_bin_tar
  , fs::path const& path_dir_download
)
{
  // Download tarball to temp file
  fs::path path_file_tarball = Try(fs::temp_directory_path()) / "recipes.tar.gz";
  logger("I::Downloading recipes from '{}'", url_remote);
  int code_wget = Pop(ns_subprocess::Subprocess(path_bin_wget)
    .with_args("-q", "-O", path_file_tarball, url_remote)
    .spawn()->wait());
  return_if(code_wget != 0, Error("E::Failed to download recipes tarball (wget exited with code {})", code_wget));
  // Remove existing recipes dir
  fs::path path_dir_recipes = path_dir_download / "recipes";
  if(Try(fs::exists(path_dir_recipes)))
  {
    Try(fs::remove_all(path_dir_recipes));
  }
  // Extract tarball — strip the top-level directory
  Pop(ns_fs::create_directories(path_dir_recipes));
  logger("I::Extracting recipes to '{}'", path_dir_recipes.string());
  int code_tar = Pop(ns_subprocess::Subprocess(path_bin_tar)
    .with_args("-xzf", path_file_tarball, "-C", path_dir_recipes, "--strip-components=1")
    .spawn()->wait());
  return_if(code_tar != 0, Error("E::Failed to extract recipes tarball (tar exited with code {})", code_tar));
  // Clean up tarball
  Try(fs::remove(path_file_tarball));
  logger("I::Recipes fetched successfully");
  return {};
}

/**
 * @brief Displays information about a locally cached recipe
 *
 * @param distro Distribution name (e.g., "debian")
 * @param release Release name (e.g., "bookworm")
 * @param path_dir_download Directory where recipes are cached
 * @param recipe Name of the recipe to inspect
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> info(
    std::string const& distro
  , std::string const& release
  , fs::path const& path_dir_download
  , std::string const& recipe
)
{
  // Load recipe
  ns_db::ns_recipe::Recipe recipe_obj = Pop(load_recipe(distro, release, path_dir_download, recipe));
  // Display recipe information
  fs::path path_file_recipe = get_path_recipe(path_dir_download, distro, release, recipe);
  std::println("Recipe: {}", recipe);
  std::println("Location: {}", path_file_recipe.string());
  // Description
  std::println("Description: {}", recipe_obj.get_description());
  // Packages
  auto const& packages = recipe_obj.get_packages();
  std::println("Package count: {}", packages.size());
  std::println("Packages:");
  for (auto const& pkg : packages)
  {
    std::println("  - {}", pkg);
  }
  // Dependencies
  auto const& dependencies = recipe_obj.get_dependencies();
  if (not dependencies.empty())
  {
    std::println("Dependencies: {}", dependencies.size());
    for (auto const& dep : dependencies)
    {
      std::println("  - {}", dep);
    }
  }
  else
  {
    std::println("Dependencies: 0");
  }
  return {};
}

/**
 * @brief Installs packages from recipes using flatroot
 *
 * Collects packages from all specified recipes and their dependencies,
 * then delegates installation to flatroot which handles the distro-specific
 * package manager internally.
 *
 * @param fim FlatImage configuration object
 * @param distro Distribution name (e.g., "debian")
 * @param release Release name (e.g., "bookworm")
 * @param path_dir_download Directory where recipes are cached
 * @param recipes Vector of recipe names to install packages from
 * @return Value<int> Exit code on success, or the respective error
 */
[[nodiscard]] inline Value<int> install(
    ns_config::FlatImage const& fim
  , std::string const& distro
  , std::string const& release
  , fs::path const& path_dir_download
  , std::vector<std::string> const& recipes
)
{
  // Get packages from recipes and find desktop integration data
  std::vector<std::string> packages;
  Value<ns_db::ns_desktop::Desktop> desktop = std::unexpected("No desktop integration found");
  for(auto const& recipe : recipes)
  {
    // Load recipe
    ns_db::ns_recipe::Recipe recipe_obj = Pop(load_recipe(distro, release, path_dir_download, recipe), "E::Could not load json recipe");
    // Extract and collect packages
    auto const& recipe_packages = recipe_obj.get_packages();
    std::ranges::copy(recipe_packages, std::back_inserter(packages));
    // Resolve dependencies locally (all recipes already cached from fetch)
    for(auto const& dep : recipe_obj.get_dependencies())
    {
      ns_db::ns_recipe::Recipe dep_obj = Pop(load_recipe(distro, release, path_dir_download, dep), "E::Could not load dependency recipe");
      std::ranges::copy(dep_obj.get_packages(), std::back_inserter(packages));
    }
    // Check for desktop integration data (use last one found)
    if(recipe_obj.get_desktop())
    {
      desktop = recipe_obj.get_desktop();
      logger("I::Found desktop integration in recipe '{}'", recipe);
    }
  }
  // Install via flatroot
  fs::path path_dir_root = fim.path.dir.host_data_roots / fim.name_root_active;
  std::string arg_from = std::format("{}:{}", distro, release);
  logger("I::Installing {} packages via flatroot (from: {})", packages.size(), arg_from);

  // Set PATH to include FlatImage's extracted binaries
  std::string env_path = std::format("{}:{}", fim.path.dir.app_bin.string(),
    ns_env::get_expected("PATH").value_or("/usr/bin:/bin"));

  // Set flatroot cache dir
  fs::path path_dir_cache = fim.path.dir.host_data_flatroot_cache;

  auto child = ns_subprocess::Subprocess(fim.path.bin.flatroot)
    .with_args("--from", arg_from, "install")
    .with_args(packages)
    .with_var("PATH", env_path)
    .with_var("FLATROOT_CACHE_HOME", path_dir_cache.string())
    .with_var("FLATROOT_ARG_INSTALL_OUTPUT", path_dir_root.string())
    .spawn();
  int code = Pop(child->wait(), "E::flatroot install failed");
  return_if(code != 0, Error("C::flatroot exited with code {}", code));
  // Setup desktop integration if found
  if(desktop)
  {
    logger("I::Setting up desktop integration from recipe");
    // Serialize desktop object to JSON and write to temporary file
    std::string desktop_json = Pop(ns_db::ns_desktop::serialize(Pop(desktop)));
    fs::path path_file_desktop_json = Try(fs::temp_directory_path()) / "recipe_desktop.json";
    std::ofstream file_desktop(path_file_desktop_json, std::ios::out | std::ios::trunc);
    return_if(not file_desktop.is_open(), Error("E::Could not create temporary desktop JSON file"));
    file_desktop << desktop_json;
    file_desktop.close();
    // Setup desktop integration using the temporary JSON file
    if(auto ret = ns_desktop::setup(fim, path_file_desktop_json); not ret)
    {
      logger("W::Failed to setup desktop integration: {}", ret.error());
    }
    else
    {
      logger("I::Desktop integration setup successful");
    }
    // Clean up temporary file
    Try(fs::remove(path_file_desktop_json));
  }
  return code;
}

} // namespace ns_recipe

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
