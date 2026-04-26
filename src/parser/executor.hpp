/**
 * @file executor.hpp
 * @author Ruan Formigoni
 * @brief Executes parsed FlatImage commands
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <cstdlib>
#include <filesystem>
#include <format>
#include <iterator>
#include <optional>
#include <set>
#include <string>
#include <expected>
#include <print>

#include "../filesystems/roots.hpp"
#include "../db/env.hpp"
#include "../db/remote.hpp"
#include "../db/boot.hpp"
#include "../macro.hpp"
#include "../reserved/options.hpp"
#include "../reserved/boot.hpp"
#include "../reserved/root.hpp"
#include "../config.hpp"
#include "../lib/subprocess.hpp"
#include "../sandbox/bwrap.hpp"
#include "interface.hpp"
#include "parser.hpp"
#include "cmd/layers.hpp"
#include "cmd/desktop.hpp"
#include "cmd/bind.hpp"
#include "cmd/recipe.hpp"
#include "cmd/root.hpp"
#include "cmd/unshare.hpp"

namespace ns_parser
{

namespace
{

namespace fs = std::filesystem;

} // namespace

namespace ns_dispatcher = ns_db::ns_portal::ns_dispatcher;
namespace ns_daemon = ns_db::ns_portal::ns_daemon;

using namespace ns_parser::ns_interface;

/**
 * @brief Executes a parsed FlatImage command
 *
 * @param config FlatImage configuration object
 * @param argc Argument counter
 * @param argv Argument vector
 * @return Value<int> The exit code on success or the respective error
 */
[[nodiscard]] inline Value<int> execute_command(ns_config::FlatImage& fim, int argc, char** argv)
{
  auto& fuse = fim.config.fuse;

  // Parse args
  CmdType variant_cmd = Pop(ns_parser::parse(argc, argv), "C::Could not parse arguments");

  // Check if a root system is configured (required for commands that enter the container)
  if(std::get_if<ns_parser::CmdExec>(&variant_cmd)
    or std::get_if<ns_parser::CmdNone>(&variant_cmd)
    or std::get_if<ns_parser::CmdInstance>(&variant_cmd))
  {
    std::string name_root = ns_reserved::ns_root::read(fim.path.bin.self).value_or("");
    if(name_root.empty())
    {
      std::println(stderr, "No root system configured.");
      std::println(stderr, "Initialize one with:");
      std::println(stderr, "  fim-root builder --from debian:bookworm install bash");
      std::println(stderr, "  fim-root builder --from alpine:v3.21 install busybox");
      std::println(stderr, "  fim-root builder --from fedora:42 install bash");
      std::println(stderr, "");
      std::println(stderr, "List all supported distributions with: fim-root builder remote list");
      std::println(stderr, "");
      std::println(stderr, "Then manage roots with:");
      std::println(stderr, "  fim-root system list");
      std::println(stderr, "  fim-root system set <name>");
      return EXIT_FAILURE;
    }
  }

  // Create sandbox backend
  auto sandbox = ns_sandbox::ns_bwrap::Bwrap(
    ns_sandbox::Config{
      .fim = fim,
      .fuse = fuse,
    },
    fim.logs.sandbox
  );

  // fim-root: `builder` delegates to flatroot with FlatImage-specific env
  // injection; `system` manages installed roots in-process.
  // Runs outside the sandbox — handled before sandbox entry.
  if ( auto cmd = std::get_if<ns_parser::CmdRoot>(&variant_cmd) )
  {
    fs::path path_dir_roots = fim.path.dir.host_data_roots;
    return_if(not Try(fs::exists(fim.path.bin.flatroot))
      , Error("C::Package resolver binary not found at {}", fim.path.bin.flatroot)
    );

    if(auto cmd_builder = std::get_if<CmdRoot::Builder>(&(cmd->sub_cmd)))
    {
      // --output/-o would bypass FlatImage's multi-root management; detected
      // before spawn so no network / disk is wasted on a mis-typed command.
      return_if(
        ns_parser::ns_flags::args_contain(cmd_builder->args, "--output", "-o")
        , Error("C::--output/-o is not supported on fim-root builder. "
                "Install targets land under the FlatImage data directory only. "
                "Use the package resolver directly if you need a custom output path.")
      );

      std::string name = Pop(ns_cmd::ns_root::name_derive(cmd_builder->args));

      // Set FLATROOT_ARG_INSTALL_OUTPUT only when the verb is `install` —
      // other verbs (search/query/remote/release) don't write to the roots dir.
      std::optional<fs::path> install_output;
      if(std::ranges::find(cmd_builder->args, "install") != cmd_builder->args.end())
      {
        Try(fs::create_directories(path_dir_roots));
        install_output = name.empty() ? path_dir_roots : path_dir_roots / name;
      }

      // Subprocess is non-movable/non-copyable, so we construct on the stack
      // and configure via reference — chaining onto a rvalue that we then
      // bind to `auto` would fail.
      std::string env_path = std::format("{}:{}", fim.path.dir.app_bin.string()
        , ns_env::get_expected("PATH").value_or("/usr/bin:/bin")
      );
      ns_subprocess::Subprocess proc(fim.path.bin.flatroot);
      std::ignore = proc.with_args(cmd_builder->args);
      std::ignore = proc.with_var("PATH", env_path);
      std::ignore = proc.with_var("FLATROOT_CACHE_HOME", fim.path.dir.host_data_flatroot_cache.string());
      if(install_output)
      {
        std::ignore = proc.with_var("FLATROOT_ARG_INSTALL_OUTPUT", install_output->string());
      }
      int code = Pop(proc.spawn()->wait());
      return_if(code != 0, Error("C::Package resolver exited with code {}", code));

      // Auto-select: if no root is active and we derived a name on an install,
      // set it.
      if(install_output and not name.empty())
      {
        std::string current = ns_reserved::ns_root::read(fim.path.bin.self).value_or("");
        if(current.empty())
        {
          Pop(ns_reserved::ns_root::write(fim.path.bin.self, name));
          logger("I::Set default root to '{}'", name);
        }
      }
      return code;
    }
    else if(std::get_if<CmdRoot::SystemList>(&(cmd->sub_cmd)))
    {
      std::string name_root_active = ns_reserved::ns_root::read(fim.path.bin.self).value_or("");
      auto names_root = Pop(ns_filesystems::ns_roots::list(path_dir_roots, fuse.layers, fim.path.bin.dwarfsck));
      if(names_root.empty())
      {
        std::println("No roots found.");
        return EXIT_SUCCESS;
      }
      for(auto const& name : names_root)
      {
        if(name == name_root_active) { std::println("{} (active)", name); }
        else { std::println("{}", name); }
      }
      return EXIT_SUCCESS;
    }
    else if(auto cmd_set = std::get_if<CmdRoot::SystemSet>(&(cmd->sub_cmd)))
    {
      auto names_root = Pop(ns_filesystems::ns_roots::list(path_dir_roots, fuse.layers, fim.path.bin.dwarfsck));
      Ensure(names_root.contains(cmd_set->name), "C::Root '{}' does not exist", cmd_set->name);
      Pop(ns_reserved::ns_root::write(fim.path.bin.self, cmd_set->name));
      std::println("Active root set to '{}'", cmd_set->name);
      return EXIT_SUCCESS;
    }
    else // CmdRoot::SystemShow
    {
      std::string name = ns_reserved::ns_root::read(fim.path.bin.self).value_or("");
      std::println("{}", name.empty() ? "(none)" : name);
      return EXIT_SUCCESS;
    }
  }
  // Execute a command as a regular user
  else if ( auto cmd = std::get_if<ns_parser::CmdExec>(&variant_cmd) )
  {
    if(cmd->uid) { sandbox.m_config.uid_override = cmd->uid; }
    if(cmd->gid) { sandbox.m_config.gid_override = cmd->gid; }
    return sandbox.start(cmd->program, cmd->args);
  } // if
  // Configure permissions
  else if ( auto cmd = std::get_if<ns_parser::CmdPerms>(&variant_cmd) )
  {
    // Retrieve permissions
    ns_reserved::ns_permissions::Permissions permissions(fim.path.bin.self);
    // Determine permission operation
    if(auto cmd_add = std::get_if<CmdPerms::Add>(&(cmd->sub_cmd)))
    {
      Pop(permissions.add(cmd_add->permissions), "E::Failed to add permissions");
    }
    else if(std::get_if<CmdPerms::Clear>(&(cmd->sub_cmd)))
    {
      Pop(permissions.set_all(false), "E::Failed to clear permissions");
    }
    else if(auto cmd_del = std::get_if<CmdPerms::Del>(&(cmd->sub_cmd)))
    {
      Pop(permissions.del(cmd_del->permissions), "E::Failed to delete permissions");
    }
    else if(std::get_if<CmdPerms::List>(&(cmd->sub_cmd)))
    {
      std::ranges::copy(Pop(permissions.to_strings(), "E::Failed to stringfy permissions")
        , std::ostream_iterator<std::string>(std::cout, "\n")
      );
    }
    else if(auto cmd_set = std::get_if<CmdPerms::Set>(&(cmd->sub_cmd)))
    {
      Pop(permissions.set(cmd_set->permissions), "E::Failed to set permissions");
    }
    else
    {
      return Error("C::Invalid permissions sub-command");
    }
  }
  // Configure environment
  else if ( auto cmd = std::get_if<ns_parser::CmdEnv>(&variant_cmd) )
  {
    if(auto cmd_add = std::get_if<CmdEnv::Add>(&(cmd->sub_cmd)))
    {
      Pop(ns_db::ns_env::add(fim.path.bin.self, cmd_add->variables), "E::Failed to add variables");
    }
    else if(std::get_if<CmdEnv::Clear>(&(cmd->sub_cmd)))
    {
      Pop(ns_db::ns_env::set(fim.path.bin.self, std::vector<std::string>()), "E::Failed to clear variables");
    }
    else if(auto cmd_del = std::get_if<CmdEnv::Del>(&(cmd->sub_cmd)))
    {
      Pop(ns_db::ns_env::del(fim.path.bin.self, cmd_del->variables), "E::Failed to delete variables");
    }
    else if(std::get_if<CmdEnv::List>(&(cmd->sub_cmd)))
    {
      std::ranges::copy(Pop(ns_db::ns_env::get(fim.path.bin.self), "E::Failed to list variables")
        , std::ostream_iterator<std::string>(std::cout, "\n")
      );
    }
    else if(auto cmd_set = std::get_if<CmdEnv::Set>(&(cmd->sub_cmd)))
    {
      Pop(ns_db::ns_env::set(fim.path.bin.self, cmd_set->variables), "E::Failed to set variables");
    }
    else
    {
      return Error("C::Invalid environment sub-command");
    }
  }
  // Configure desktop integration
  else if (auto cmd = std::get_if<CmdDesktop>(&variant_cmd))
  {
    if (auto manifest = std::get_if<CmdDesktop::Manifest>(&(cmd->sub_cmd)))
    {
      if (auto sub = std::get_if<CmdDesktop::Manifest::Set>(&(manifest->sub_cmd)))
      {
        Pop(ns_desktop::manifest_set(fim, sub->path_file_json), "E::Failed to set manifest");
      }
      else if (std::get_if<CmdDesktop::Manifest::Show>(&(manifest->sub_cmd)))
      {
        std::print("{}", Pop(ns_desktop::manifest_show(fim), "E::Failed to read manifest"));
      }
      else if (std::get_if<CmdDesktop::Manifest::Clear>(&(manifest->sub_cmd)))
      {
        Pop(ns_desktop::manifest_clear(fim), "E::Failed to clear manifest");
      }
      else { return Error("C::Invalid manifest sub-command"); }
    }
    else if (auto integrations = std::get_if<CmdDesktop::Integrations>(&(cmd->sub_cmd)))
    {
      if (auto sub = std::get_if<CmdDesktop::Integrations::Set>(&(integrations->sub_cmd)))
      {
        Pop(ns_desktop::integrations_set(fim, sub->items), "E::Failed to set integrations");
      }
      else if (std::get_if<CmdDesktop::Integrations::Show>(&(integrations->sub_cmd)))
      {
        auto items = Pop(ns_desktop::integrations_show(fim), "E::Failed to read integrations");
        for (auto const& item : items)
        {
          std::println("{}", std::string{item});
        }
      }
      else if (std::get_if<CmdDesktop::Integrations::Clear>(&(integrations->sub_cmd)))
      {
        Pop(ns_desktop::integrations_clear(fim), "E::Failed to clear integrations");
      }
      else { return Error("C::Invalid integrations sub-command"); }
    }
    else if (auto entry = std::get_if<CmdDesktop::Entry>(&(cmd->sub_cmd)))
    {
      if (auto sub = std::get_if<CmdDesktop::Entry::Set>(&(entry->sub_cmd)))
      {
        Pop(ns_desktop::entry_set(fim, sub->path_file_desktop), "E::Failed to set entry");
      }
      else if (std::get_if<CmdDesktop::Entry::Show>(&(entry->sub_cmd)))
      {
        std::print("{}", Pop(ns_desktop::entry_show(fim), "E::Failed to read entry"));
      }
      else if (std::get_if<CmdDesktop::Entry::Clear>(&(entry->sub_cmd)))
      {
        Pop(ns_desktop::entry_clear(fim), "E::Failed to clear entry");
      }
      else { return Error("C::Invalid entry sub-command"); }
    }
    else if (auto mimetype = std::get_if<CmdDesktop::Mimetype>(&(cmd->sub_cmd)))
    {
      if (auto sub = std::get_if<CmdDesktop::Mimetype::Set>(&(mimetype->sub_cmd)))
      {
        Pop(ns_desktop::mimetype_set(fim, sub->path_file_xml), "E::Failed to set mimetype");
      }
      else if (std::get_if<CmdDesktop::Mimetype::Show>(&(mimetype->sub_cmd)))
      {
        std::print("{}", Pop(ns_desktop::mimetype_show(fim), "E::Failed to read mimetype"));
      }
      else if (std::get_if<CmdDesktop::Mimetype::Clear>(&(mimetype->sub_cmd)))
      {
        Pop(ns_desktop::mimetype_clear(fim), "E::Failed to clear mimetype");
      }
      else { return Error("C::Invalid mimetype sub-command"); }
    }
    else if (auto icon = std::get_if<CmdDesktop::Icon>(&(cmd->sub_cmd)))
    {
      if (auto sub = std::get_if<CmdDesktop::Icon::Set>(&(icon->sub_cmd)))
      {
        Pop(ns_desktop::icon_set(fim, sub->path_file_icon), "E::Failed to set icon");
      }
      else if (std::get_if<CmdDesktop::Icon::Show>(&(icon->sub_cmd)))
      {
        Pop(ns_desktop::icon_show(fim), "E::Failed to read icon");
      }
      else if (std::get_if<CmdDesktop::Icon::Clear>(&(icon->sub_cmd)))
      {
        Pop(ns_desktop::icon_clear(fim), "E::Failed to clear icon");
      }
      else { return Error("C::Invalid icon sub-command"); }
    }
    else
    {
      return Error("C::Invalid desktop sub-command");
    }
  }
  // Manager layers
  else if ( auto cmd = std::get_if<ns_parser::CmdLayer>(&variant_cmd) )
  {
    if(auto cmd_add = std::get_if<CmdLayer::Add>(&(cmd->sub_cmd)))
    {
      Pop(ns_layers::add(fim.path.bin.self, cmd_add->path_file_src), "E::Failed to add layer");
    }
    else if(auto cmd_commit = std::get_if<CmdLayer::Commit>(&(cmd->sub_cmd)))
    {
      // Determine commit mode and optional file path
      ns_layers::CommitMode mode;
      std::optional<fs::path> path_file_dst;
      if(std::get_if<CmdLayer::Commit::Binary>(&(cmd_commit->sub_cmd)))
      {
        mode = ns_layers::CommitMode::BINARY;
      }
      else if(std::get_if<CmdLayer::Commit::Layer>(&(cmd_commit->sub_cmd)))
      {
        mode = ns_layers::CommitMode::LAYER;
        path_file_dst = fim.path.dir.host_data_layers;
      }
      else if(auto cmd_file = std::get_if<CmdLayer::Commit::File>(&(cmd_commit->sub_cmd)))
      {
        mode = ns_layers::CommitMode::FILE;
        path_file_dst = cmd_file->path_file_dst;
      }
      else
      {
        return Error("E::Invalid commit sub-command");
      }
      // Call commit with the mode
      Pop(ns_layers::commit(fim.path.bin.self
        , fuse.path_dir_upper
        , fim.path.dir.host_data_tmp / "layer.tmp"
        , fim.path.dir.host_data_tmp / "compression.list"
        , fuse.compression_level
        , mode
        , path_file_dst
      ), "E::Failed to commit layer");
    }
    else if(auto cmd_create = std::get_if<CmdLayer::Create>(&(cmd->sub_cmd)))
    {
      Pop(ns_layers::create(cmd_create->path_dir_src
        , cmd_create->path_file_target
        , fim.path.dir.host_data_tmp / "compression.list"
        , fuse.compression_level
      ), "E::Failed to create layer");
      logger("I::Filesystem created without errors");
    }
    else if(std::get_if<CmdLayer::List>(&(cmd->sub_cmd)))
    {
      ns_layers::list(fuse.layers);
    }
    else
    {
      return Error("C::Invalid layer operation");
    }
  }
  // Bind a device or file to the flatimage
  else if ( auto cmd = std::get_if<ns_parser::CmdBind>(&variant_cmd) )
  {
    if(auto cmd_add = std::get_if<CmdBind::Add>(&(cmd->sub_cmd)))
    {
      for(auto const& b : cmd_add->bindings)
      {
        Pop(ns_cmd::ns_bind::add(fim.path.bin.self, b.type, b.path_src, b.path_dst)
          , "E::Failed to add binding");
      }
    }
    else if(std::get_if<CmdBind::Clear>(&(cmd->sub_cmd)))
    {
      Pop(ns_cmd::ns_bind::clear(fim.path.bin.self), "E::Failed to clear bindings");
    }
    else if(auto cmd_del = std::get_if<CmdBind::Del>(&(cmd->sub_cmd)))
    {
      Pop(ns_cmd::ns_bind::del(fim.path.bin.self, cmd_del->index), "E::Failed to delete binding");
    }
    else if(std::get_if<CmdBind::List>(&(cmd->sub_cmd)))
    {
      Pop(ns_cmd::ns_bind::list(fim.path.bin.self), "E::Failed to list bindings");
    }
    else if(auto cmd_set = std::get_if<CmdBind::Set>(&(cmd->sub_cmd)))
    {
      Pop(ns_cmd::ns_bind::clear(fim.path.bin.self), "E::Failed to clear bindings");
      for(auto const& b : cmd_set->bindings)
      {
        Pop(ns_cmd::ns_bind::add(fim.path.bin.self, b.type, b.path_src, b.path_dst)
          , "E::Failed to add binding");
      }
    }
    else
    {
      return Error("C::Invalid bind operation");
    }
  }
  // Configure runtime options (boolean flags: casefold, notify)
  else if ( auto cmd = std::get_if<ns_parser::CmdOptions>(&variant_cmd) )
  {
    using Options = ns_reserved::ns_options::Options;
    Options options(fim.path.bin.self);
    if ( auto cmd_set = std::get_if<CmdOptions::Set>(&(cmd->sub_cmd)) )
    {
      Pop(options.set(cmd_set->options), "E::Failed to set options");
    }
    else if ( auto cmd_add = std::get_if<CmdOptions::Add>(&(cmd->sub_cmd)) )
    {
      Pop(options.add(cmd_add->options), "E::Failed to add options");
    }
    else if ( auto cmd_del = std::get_if<CmdOptions::Del>(&(cmd->sub_cmd)) )
    {
      Pop(options.del(cmd_del->options), "E::Failed to delete options");
    }
    else if ( std::get_if<CmdOptions::List>(&(cmd->sub_cmd)) )
    {
      auto list = Pop(options.to_strings(), "E::Failed to list options");
      std::ranges::for_each(list, [](auto&& e){ std::println("{}", e); });
    }
    else if ( std::get_if<CmdOptions::Clear>(&(cmd->sub_cmd)) )
    {
      Pop(options.set_all(false), "E::Failed to clear options");
    }
    else
    {
      return Error("C::Invalid options sub-command");
    }
  } // else if
  // Update default command on database
  else if ( auto cmd = std::get_if<ns_parser::CmdBoot>(&variant_cmd) )
  {
    if(std::get_if<CmdBoot::Clear>(&(cmd->sub_cmd)))
    {
      // Create empty boot configuration
      ns_db::ns_boot::Boot boot;
      // Write empty boot configuration
      Pop(ns_reserved::ns_boot::write(fim.path.bin.self, Pop(ns_db::ns_boot::serialize(boot), "E::Failed to serialize boot configuration")), "E::Failed to clear boot configuration");
    }
    else if(auto cmd_set = std::get_if<CmdBoot::Set>(&(cmd->sub_cmd)))
    {
      // Create boot configuration
      ns_db::ns_boot::Boot boot;
      // Set values
      boot.set_program(cmd_set->program);
      boot.set_args(cmd_set->args);
      // Write boot configuration
      Pop(ns_reserved::ns_boot::write(fim.path.bin.self, Pop(ns_db::ns_boot::serialize(boot), "E::Failed to serialize boot configuration")), "E::Failed to set boot configuration");
    }
    else if(std::get_if<CmdBoot::Show>(&(cmd->sub_cmd)))
    {
      // Read json data
      std::string data = Pop(ns_reserved::ns_boot::read(fim.path.bin.self), "E::Failed to read boot configuration");
      // Deserialize boot configuration
      ns_db::ns_boot::Boot boot = ns_db::ns_boot::deserialize(data).or_default();
      // If no program was set, default to bash
      if (boot.get_program().empty())
      {
        boot.set_program("bash");
      }
      // Serialize and print
      std::cout << Pop(ns_db::ns_boot::serialize(boot), "E::Failed to serialize boot configuration") << '\n';
    }
    else
    {
      return Error("C::Invalid boot sub-command");
    }
  }
  // Configure remote URL
  else if ( auto cmd = std::get_if<ns_parser::CmdRemote>(&variant_cmd) )
  {
    if(std::get_if<CmdRemote::Clear>(&(cmd->sub_cmd)))
    {
      Pop(ns_db::ns_remote::clear(fim.path.bin.self), "E::Failed to clear remote URL");
    }
    else if(auto cmd_set = std::get_if<CmdRemote::Set>(&(cmd->sub_cmd)))
    {
      Pop(ns_db::ns_remote::set(fim.path.bin.self, cmd_set->url), "E::Failed to set remote URL");
    }
    else if(std::get_if<CmdRemote::Show>(&(cmd->sub_cmd)))
    {
      std::println("{}", Pop(ns_db::ns_remote::get(fim.path.bin.self), "E::Failed to get remote URL"));
    }
    else
    {
      return Error("C::Invalid remote sub-command");
    }
  }
  // Fetch and install recipes
  else if ( auto cmd = std::get_if<ns_parser::CmdRecipe>(&variant_cmd) )
  {
    if(std::get_if<CmdRecipe::Fetch>(&(cmd->sub_cmd)))
    {
      Pop(ns_recipe::fetch(
          Pop(ns_db::ns_remote::get(fim.path.bin.self), "E::No remote URL configured. Use 'fim-remote set <url>'")
        , fim.path.dir.app_sbin / "wget"
        , fim.path.dir.app_sbin / "tar"
        , fim.path.dir.host_data
      ), "E::Failed to fetch recipes");
    }
    else if(auto cmd_info = std::get_if<CmdRecipe::Info>(&(cmd->sub_cmd)))
    {
      Ensure(not fim.name_root_active.empty(), "C::No root system configured. Use 'fim-root init' first.");
      auto dist = Pop(ns_filesystems::ns_roots::distribution_parse(fim.name_root_active));
      for(auto const& recipe : cmd_info->recipes)
      {
        Pop(ns_recipe::info(dist, fim.path.dir.host_data, recipe), "E::Failed to get recipe info");
      }
    }
    else if(auto cmd_install = std::get_if<CmdRecipe::Install>(&(cmd->sub_cmd)))
    {
      Ensure(not fim.name_root_active.empty(), "C::No root system configured for recipe install");
      auto dist = Pop(ns_filesystems::ns_roots::distribution_parse(fim.name_root_active));
      // Auto-fetch if recipes not cached
      fs::path path_dir_recipes = fim.path.dir.host_data / "recipes";
      if(not Try(fs::exists(path_dir_recipes / dist.name / dist.release)))
      {
        Pop(ns_recipe::fetch(
            Pop(ns_db::ns_remote::get(fim.path.bin.self), "E::No remote URL configured. Use 'fim-remote set <url>'")
          , fim.path.dir.app_sbin / "wget"
          , fim.path.dir.app_sbin / "tar"
          , fim.path.dir.host_data
        ), "E::Failed to auto-fetch recipes");
      }
      // Install packages from recipes via flatroot
      return ns_recipe::install(fim, dist, fim.path.dir.host_data, cmd_install->recipes);
    }
    else
    {
      return Error("C::Invalid recipe sub-command");
    }
  }
  else if ( auto cmd = std::get_if<ns_parser::CmdInstance>(&variant_cmd) )
  {
    using ns_filesystems::ns_utils::Instance;
    // Get instances
    auto instances = ns_filesystems::ns_utils::get_instances(fim.path.dir.app / "instance");
    // Process the exec command
    if(auto cmd_exec = std::get_if<CmdInstance::Exec>(&(cmd->sub_cmd)))
    {
      Ensure(instances.size() > 0, "C::No instances are running");
      Ensure(cmd_exec->id >= 0 and static_cast<size_t>(cmd_exec->id) < instances.size()
        , "C::Instance index out of bounds"
      );
      // Get instance
      Instance instance = instances.at(cmd_exec->id);
      // Build the dispatcher object pointing it to the fifo of the guest daemon
      ns_dispatcher::Dispatcher dispatcher(instance.pid
        , ns_daemon::Mode::GUEST
        , fim.path.dir.app
        , fim.logs.dispatcher
      );
      // Run the portal program with the guest dispatcher configuration
      return Pop(ns_subprocess::Subprocess(fim.path.dir.app_bin / "fim_portal")
        .with_var("FIM_DISPATCHER_CFG", Pop(ns_dispatcher::serialize(dispatcher)))
        .with_args(cmd_exec->args)
        .spawn()->wait());
    }
    else if(std::get_if<CmdInstance::List>(&(cmd->sub_cmd)))
    {
      for(uint32_t i = 0; Instance const& instance : instances)
      {
        std::println("{}:{}", i++, instance.path.filename().string());
      }
    }
    else
    {
      return Error("C::Invalid instance operation");
    }
  }
  else if ( auto cmd = std::get_if<ns_parser::CmdOverlay>(&variant_cmd) )
  {
    if(std::get_if<CmdOverlay::Clear>(&(cmd->sub_cmd)))
    {
      Pop(ns_reserved::ns_overlay::write(fim.path.bin.self, ns_reserved::ns_overlay::OverlayType::BUILTIN)
        , "E::Failed to clear overlay type");
    }
    else if(auto cmd_set = std::get_if<CmdOverlay::Set>(&(cmd->sub_cmd)))
    {
      Pop(ns_reserved::ns_overlay::write(fim.path.bin.self, cmd_set->overlay), "E::Failed to set overlay type");
    }
    else if(std::get_if<CmdOverlay::Show>(&(cmd->sub_cmd)))
    {
      std::println("{}", std::string{fuse.overlay_type});
    }
    else
    {
      return Error("C::Invalid operation for fim-overlay");
    }
  }
  else if ( auto cmd = std::get_if<ns_parser::CmdUnshare>(&variant_cmd) )
  {
    if(auto cmd_set = std::get_if<CmdUnshare::Set>(&(cmd->sub_cmd)))
    {
      Pop(ns_cmd::ns_unshare::set(fim.path.bin.self, cmd_set->unshares), "E::Failed to set unshare options");
    }
    else if(auto cmd_add = std::get_if<CmdUnshare::Add>(&(cmd->sub_cmd)))
    {
      Pop(ns_cmd::ns_unshare::add(fim.path.bin.self, cmd_add->unshares), "E::Failed to add unshare options");
    }
    else if(auto cmd_del = std::get_if<CmdUnshare::Del>(&(cmd->sub_cmd)))
    {
      Pop(ns_cmd::ns_unshare::del(fim.path.bin.self, cmd_del->unshares), "E::Failed to delete unshare options");
    }
    else if(std::get_if<CmdUnshare::Clear>(&(cmd->sub_cmd)))
    {
      Pop(ns_cmd::ns_unshare::clear(fim.path.bin.self), "E::Failed to clear unshare options");
    }
    else if(std::get_if<CmdUnshare::List>(&(cmd->sub_cmd)))
    {
      Pop(ns_cmd::ns_unshare::list(fim.path.bin.self), "E::Failed to list unshare options");
    }
    else
    {
      return Error("C::Invalid operation for fim-unshare");
    }
  }
  else if ( auto cmd = std::get_if<ns_parser::CmdVersion>(&variant_cmd) )
  {
    if(auto cmd_short = std::get_if<CmdVersion::Short>(&(cmd->sub_cmd)))
    {
      std::println("{}", cmd_short->dump());
    }
    else if(auto cmd_full = std::get_if<CmdVersion::Full>(&(cmd->sub_cmd)))
    {
      std::println("{}", Pop(cmd_full->dump(), "E::Failed to dump full version info"));
    }
    else if(auto cmd_deps = std::get_if<CmdVersion::Deps>(&(cmd->sub_cmd)))
    {
      std::println("{}", Pop(cmd_deps->dump(), "E::Failed to dump dependencies info"));
    }
    else
    {
      return Error("C::Invalid operation for fim-version");
    }
  }
  // Update default command on database
  else if ( std::get_if<ns_parser::CmdNone>(&variant_cmd) )
  {
    std::string data = Pop(ns_reserved::ns_boot::read(fim.path.bin.self), "E::Failed to read boot configuration");
    // De-serialize boot command
    auto boot = ns_db::ns_boot::deserialize(data).value_or(ns_db::ns_boot::Boot());
    // Retrive default program
    fs::path program = boot.get_program().empty() ?
        "bash"
      : ns_env::expand(boot.get_program()).value_or(boot.get_program());
    // Retrive default arguments
    std::vector<std::string> args = boot.get_args();
    // Append arguments from argv
    std::copy(argv+1, argv+argc, std::back_inserter(args));
    // Run sandbox
    return sandbox.start(program, args);
  } // else if
  else if ( std::get_if<ns_parser::CmdExit>(&variant_cmd) )
  {
    return EXIT_SUCCESS;
  }
  else
  {
    return Error("C::Unknown command");
  }

  return EXIT_SUCCESS;
}

} // namespace ns_parser

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
