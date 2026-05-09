/**
 * @file help.hpp
 * @author Ruan Formigoni
 * @brief Help strings for FlatImage commands
 * 
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <string>
#include <vector>
#include <algorithm>

/**
 * @namespace ns_cmd
 * @brief FlatImage command implementations
 *
 * Contains implementations for all FlatImage commands (fim-bind, fim-help, fim-desktop, etc.).
 * Each command is organized in its own nested namespace providing specific functionality for
 * bind mounts, help text, desktop integration, filesystem layers, and package recipes.
 */

/**
 * @namespace ns_cmd::ns_help
 * @brief Help system and command documentation
 *
 * Provides comprehensive help text for all FlatImage commands including usage patterns,
 * option descriptions, and examples. Generates formatted help output for individual commands
 * (fim-exec, fim-perms, etc.) and general FlatImage usage information.
 */
namespace ns_cmd::ns_help
{

class HelpEntry
{
  private:
    std::string m_msg;
    std::string m_name;
  public:
    HelpEntry(std::string const& name)
      : m_msg("Flatimage - Portable Linux Applications\n")
      , m_name(name)
    {};
  HelpEntry& with_usage(std::string_view usage)
  {
    m_msg.append("Usage: ").append(usage).append("\n");
    return *this;
  }
  HelpEntry& with_example(std::string_view example)
  {
    m_msg.append("Example: ").append(example).append("\n");
    return *this;
  }
  HelpEntry& with_note(std::string_view note)
  {
    m_msg.append("Note: ").append(note).append("\n");
    return *this;
  }
  HelpEntry& with_description(std::string_view description)
  {
    m_msg.append(m_name).append(" : ").append(description).append("\n");
    return *this;
  }
  HelpEntry& with_args(std::vector<std::pair<std::string,std::string>> args)
  {
    std::ranges::for_each(args, [&](auto&& e)
    {
      m_msg += std::string{"  <"} + e.first + "> : " + e.second + '\n';
    });
    return *this;
  }
  std::string get()
  {
    return m_msg;
  }
};

inline std::string help_usage()
{
  return HelpEntry{"fim-help"}
    .with_description("See usage details for specified command")
    .with_usage("fim-help <cmd>")
    .with_args({
      { "cmd", "Name of the command to display help details" },
    })
    .with_note("Available commands: fim-{bind,boot,capsule,desktop,env,exec,instance,layer,options,overlay,perms,recipe,remote,root,unshare,version}")
    .with_example(R"(fim-help bind)")
    .get();
}

inline std::string bind_usage()
{
  return HelpEntry{"fim-bind"}
    .with_description("Bind paths from the host to inside the container")
    .with_usage("fim-bind <add> <src>:<dst>:<mode>...")
    .with_args({
      { "add", "Add one or more bindings" },
      { "src:dst:mode", "Host path : container path : ro|rw|dev" },
    })
    .with_usage("fim-bind <set> <src>:<dst>:<mode>...")
    .with_args({
      { "set", "Replace all bindings with one or more new ones" },
      { "src:dst:mode", "Host path : container path : ro|rw|dev" },
    })
    .with_usage("fim-bind <del> <index>")
    .with_args({
      { "del", "Deletes a binding with the specified index" },
      { "index" , "Index of the binding to erase" },
    })
    .with_usage("fim-bind <list>")
    .with_args({
      { "list", "Lists current bindings"}
    })
    .with_usage("fim-bind <clear>")
    .with_args({
      { "clear", "Removes all bindings"}
    })
    .with_note("Source / destination paths containing literal ':' are not supported")
    .get();
}

inline std::string boot_usage()
{
  return HelpEntry{"fim-boot"}
    .with_description("Configure the default startup command")
    .with_usage("fim-boot <set> <command> [args...]")
    .with_args({
      { "set", "Execute <command> with optional [args] when FlatImage is launched" },
      { "command" , "Startup command" },
      { "args..." , "Arguments for the startup command" },
    })
    .with_example(R"(fim-boot set echo test)")
    .with_usage("fim-boot <show|clear>")
    .with_args({
      { "show" , "Displays the current startup command" },
      { "clear" , "Clears the set startup command" },
    })
    .get();
}

inline std::string options_usage()
{
  return HelpEntry{"fim-options"}
    .with_description("Toggle runtime options (casefold filesystem, startup notification)")
    .with_note("Options: casefold, notify, all")
    .with_usage("fim-options <add|del|set> <options...>")
    .with_args({
      { "add", "Enable one or more options" },
      { "del", "Disable one or more options" },
      { "set", "Replace all enabled options with the specified set" },
      { "options...", "One or more options" },
    })
    .with_example("fim-options add casefold notify")
    .with_example("fim-options set casefold")
    .with_note("The 'all' option enables every option and cannot be combined with others")
    .with_usage("fim-options <list|clear>")
    .with_args({
      { "list", "Lists the currently enabled options" },
      { "clear", "Disable all options" },
    })
    .get();
}

inline std::string capsule_usage()
{
  return HelpEntry{"fim-capsule"}
    .with_description("Toggle host userspace capsules brought into the sandbox")
    .with_note("Capsules: audio, gpu, all")
    .with_note("Capsules layer on top of the matching permission")
    .with_usage("fim-capsule <add|del|set> <capsules...>")
    .with_args({
      { "add", "Enable one or more capsules" },
      { "del", "Disable one or more capsules" },
      { "set", "Replace all enabled capsules with the specified set" },
      { "capsules...", "One or more capsules" },
    })
    .with_example("fim-capsule add gpu")
    .with_example("fim-capsule add audio")
    .with_example("fim-capsule set audio gpu")
    .with_note("The 'all' capsule enables every capsule and cannot be combined with others")
    .with_usage("fim-capsule <list|clear>")
    .with_args({
      { "list", "Lists the currently enabled capsules" },
      { "clear", "Disable all capsules" },
    })
    .get();
}

inline std::string desktop_usage()
{
  return HelpEntry{"fim-desktop"}
    .with_description("Configure the desktop integration")

    .with_usage("fim-desktop manifest <set> <json-file>")
    .with_args({
      { "manifest", "Manage the JSON config (name, icon, categories, integrations)" },
      { "set", "Load metadata from a JSON file (also extracts icon to icon slot)" },
      { "json-file", "Path to the JSON file" },
    })
    .with_usage("fim-desktop manifest <show|clear>")
    .with_args({
      { "show", "Print the stored JSON" },
      { "clear", "Wipe the stored JSON" },
    })

    .with_usage("fim-desktop integrations <set> <items...>")
    .with_args({
      { "integrations", "Manage which integrations are active on disk" },
      { "set", "Replace the active set" },
      { "items...", "One or more of: entry, mimetype, icon" },
    })
    .with_usage("fim-desktop integrations <show|clear>")
    .with_args({
      { "show", "Print the currently active items" },
      { "clear", "Empty the active set" },
    })

    .with_usage("fim-desktop entry <set> <.desktop-file>")
    .with_args({
      { "entry", "Manage the .desktop file content (override; empty = use generated default)" },
      { "set", "Replace the stored .desktop content" },
      { ".desktop-file", "Path to a .desktop file" },
    })
    .with_usage("fim-desktop entry <show|clear>")

    .with_usage("fim-desktop mimetype <set> <xml-file>")
    .with_args({
      { "mimetype", "Manage the MIME type XML content (override; empty = use generated default)" },
      { "set", "Replace the stored MIME XML" },
      { "xml-file", "Path to an XML file" },
    })
    .with_usage("fim-desktop mimetype <show|clear>")

    .with_usage("fim-desktop icon <set> <png|svg|jpg-file>")
    .with_args({
      { "icon", "Manage the icon image bytes" },
      { "set", "Replace the stored icon (PNG, JPG, or SVG)" },
      { "png|svg|jpg-file", "Path to a PNG, JPG, or SVG file" },
    })
    .with_usage("fim-desktop icon <show|clear>")
    .with_args({
      { "show", "Print the stored icon bytes to stdout (binary)" },
      { "clear", "Wipe the stored icon" },
    })
    .get();
}

inline std::string env_usage()
{
  return HelpEntry{"fim-env"}
    .with_description("Define environment variables in FlatImage")
    .with_usage("fim-env <add|set> <'key=value'...>")
    .with_args({
      { "add", "Include a novel environment variable" },
      { "set", "Redefines the environment variables as the input arguments" },
      { "'key=value'...", "List of variables to add or set" },
    })
    .with_example("fim-env add 'APP_NAME=hello-world' 'HOME=/home/my-app'")
    .with_usage("fim-env <del> <keys...>")
    .with_args({
      { "del", "Delete one or more environment variables" },
      { "keys...", "List of variable names to delete" },
    })
    .with_example("fim-env del APP_NAME HOME")
    .with_usage("fim-env <list>")
    .with_args({
      { "list", "Lists configured environment variables" },
    })
    .with_usage("fim-env <clear>")
    .with_args({
      { "clear", "Clears configured environment variables" },
    })
    .get();
}

inline std::string exec_usage()
{
  return HelpEntry{"fim-exec"}
    .with_description("Executes a command inside the container")
    .with_usage("fim-exec [--uid <uid>] [--gid <gid>] <program> [args...]")
    .with_args({
      { "--uid", "Run with the specified user ID (e.g., --uid 0 for root)" },
      { "--gid", "Run with the specified group ID (e.g., --gid 0 for root)" },
      { "program", "Name of the program to execute, it can be the name of a binary or the full path" },
      { "args...", "Arguments for the executed program" },
    })
    .with_example(R"(fim-exec echo -e "hello\nworld")")
    .with_example(R"(fim-exec --uid 0 --gid 0 id)")
    .get();
}

inline std::string instance_usage()
{
  return HelpEntry{"fim-instance"}
    .with_description("Manage running instances")
    .with_usage("fim-instance <exec> <id> [args...]")
    .with_args({
      { "exec", "Run a command in a running instance" },
      { "id" , "ID of the instance in which to execute the command" },
      { "args" , "Arguments for the 'exec' command" },
    })
    .with_example("fim-instance exec 0 echo hello")
    .with_usage("fim-instance <list>")
    .with_args({
      { "list", "Lists current instances" },
    })
    .get();
}

inline std::string layer_usage()
{
  return HelpEntry{"fim-layer"}
    .with_description("Manage the layer stack and save the live overlay")
    .with_usage("fim-layer overlay save [--from=<dir>] [--to=<dst>]")
    .with_args({
      { "overlay", "Operates on the live runtime overlay" },
      { "save", "Save the overlay (or any directory) to a destination" },
      { "--from", "Source directory; defaults to the live overlay" },
      { "--to", "Destination; defaults to the FlatImage binary." },
    })
    .with_example("fim-layer overlay save")
    .with_example("fim-layer overlay save --to=\"$FIM_DIR_LAYERS\"")
    .with_example("fim-layer overlay save --to=./out.layer")
    .with_example("fim-layer overlay save --from=./mydir --to=./out.layer")
    .with_usage("fim-layer stack <add|list>")
    .with_args({
      { "stack", "Operates on the committed layer stack" },
      { "add", "Append an existing layer file to the stack" },
      { "list", "Print embedded and external layers (index:offset:size:path)" },
    })
    .get();
}

inline std::string overlay_usage()
{
  return HelpEntry{"fim-overlay"}
    .with_description("Show or select the default overlay filesystem")
    .with_usage("fim-overlay <set> <overlayfs|unionfs|builtin>")
    .with_args({
      { "set", "Sets the default overlay filesystem to use" },
      { "overlayfs", "Uses 'fuse-overlayfs' as the overlay filesystem" },
      { "unionfs", "Uses 'unionfs-fuse' as the overlay filesystem" },
      { "builtin", "Uses the sandbox's native overlay (default)" },
    })
    .with_usage("fim-overlay <show>")
    .with_args({
      { "show", "Shows the current overlay filesystem" },
    })
    .with_usage("fim-overlay <clear>")
    .with_args({
      { "clear", "Reverts the overlay backend to the built-in default (builtin)" },
    })
    .get();
}

inline std::string perms_usage()
{
  return HelpEntry{"fim-perms"}
    .with_description("Edit current permissions for the flatimage")
    .with_note("Permissions: all,audio,dbus_system,dbus_user,dev,gpu,home,input,media,network,optical,shm,udev,usb,wayland,xorg")
    .with_usage("fim-perms <add|del|set> <perms...>")
    .with_args({
      { "add", "Allow one or more permissions" },
      { "del", "Delete one or more permissions" },
      { "set", "Replace all permissions with the specified set" },
      { "perms...", "One or more permissions" },
    })
    .with_example("fim-perms add home network gpu")
    .with_example("fim-perms set wayland audio network")
    .with_note("The 'all' permission sets all available permissions and cannot be combined with other permissions")
    .with_usage("fim-perms <list|clear>")
    .with_args({
      { "list", "Lists the current permissions" },
      { "clear", "Clears all permissions" },
    })
    .get();
}

inline std::string remote_usage()
{
  return HelpEntry{"fim-remote"}
    .with_description("Configure the remote URL for recipes")
    .with_usage("fim-remote <set> <url>")
    .with_args({
      { "set", "Set the remote URL" },
      { "url", "The remote URL to configure" },
    })
    .with_example("fim-remote set https://updates.example.com/repo")
    .with_usage("fim-remote <show>")
    .with_args({
      { "show", "Display the current remote URL" },
    })
    .with_usage("fim-remote <clear>")
    .with_args({
      { "clear", "Clear the configured remote URL" },
    })
    .get();
}

inline std::string recipe_usage()
{
  return HelpEntry{"fim-recipe"}
    .with_description("Fetch, inspect, and install recipes")
    .with_usage("fim-recipe <fetch>")
    .with_args({
      { "fetch", "Download all recipes from the configured remote as a tarball" },
    })
    .with_note("Downloads archive from the URL set by 'fim-remote set <url>'")
    .with_example(R"(fim-recipe fetch)")
    .with_usage("fim-recipe <info> <recipes...>")
    .with_args({
      { "info", "Display information about locally cached recipes" },
      { "recipes...", "Name(s) of the recipe(s) to inspect (space-separated)" },
    })
    .with_example(R"(fim-recipe info gpu)")
    .with_usage("fim-recipe <install> <recipes...>")
    .with_args({
      { "install", "Install packages from recipes (requires a root system)" },
      { "recipes...", "Name(s) of the recipe(s) to install (space-separated)" },
    })
    .with_note("Recipes are auto-fetched if not cached locally")
    .with_example(R"(fim-recipe install gpu audio xorg)")
    .with_usage("fim-recipe <list>")
    .with_args({
      { "list", "List cached recipes grouped by distribution and release" },
    })
    .with_example(R"(fim-recipe list)")
    .get();
}

inline std::string root_usage()
{
  return HelpEntry{"fim-root"}
    .with_description("Manage root systems")
    .with_usage("fim-root builder <args>...")
    .with_args({
      { "builder", "Delegate to the package resolver. Args are passed verbatim." },
      { "args...", "Arguments forwarded to the package resolver (install/search/query/remote/release)" },
    })
    .with_example(R"(fim-root builder --from debian:bookworm install bash firefox)")
    .with_example(R"(fim-root builder --from alpine:v3.21 search 'busybox*')")
    .with_example(R"(fim-root builder remote list)")
    .with_usage("fim-root system list")
    .with_args({
      { "system", "Manage roots already installed on this image" },
      { "list", "List installed root systems with the active marker" },
    })
    .with_usage("fim-root system use <name>")
    .with_args({
      { "use", "Switch the active root system to <name>" },
      { "name", "Name of an installed root (see system list)" },
    })
    .with_example(R"(fim-root system use arch-rolling)")
    .with_usage("fim-root system show")
    .with_args({
      { "show", "Print the active root system name (or '(none)')" },
    })
    .with_note("Pass --help to fim-root builder for the package resolver's full grammar.")
    .get();
}

inline std::string unshare_usage()
{
  return HelpEntry{"fim-unshare"}
    .with_description("Configure namespace unsharing options for isolation")
    .with_note("Unshare options: all,user,ipc,pid,net,uts,cgroup")
    .with_note("USER and CGROUP use '-try' variants in bubblewrap for permissiveness")
    .with_usage("fim-unshare <add|del|set> <options...>")
    .with_args({
      { "add", "Enable one or more unshare options" },
      { "del", "Remove one or more unshare options" },
      { "set", "Replace all unshare options with the specified set" },
      { "options...", "One or more unshare options (space-separated)" },
    })
    .with_example("fim-unshare add ipc pid")
    .with_example("fim-unshare set user ipc net")
    .with_note("The 'all' option enables all available unshare options and cannot be combined with others")
    .with_usage("fim-unshare <list|clear>")
    .with_args({
      { "list", "Lists the current unshare options" },
      { "clear", "Clears all unshare options" },
    })
    .get();
}

inline std::string version_usage()
{
  return HelpEntry{"fim-version"}
    .with_description("Displays version information of FlatImage")
    .with_usage("fim-version [--format=<plain|short|json>]")
    .with_args({
      { "--format=plain", "Full build metadata + dependency tree, dotted KEY=VALUE" },
      { "--format=short", "Just 'version.tag=<semver>' (alias for the default)" },
      { "--format=json",  "Same content as plain, formatted as JSON" },
    })
    .with_note("With no --format flag, prints only 'version.tag=<semver>'.")
    .with_example("fim-version")
    .with_example("fim-version --format=plain")
    .with_example("fim-version --format=json")
    .get();
}

} // namespace ns_cmd::ns_help

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
