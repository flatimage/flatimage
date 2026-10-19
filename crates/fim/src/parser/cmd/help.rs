//! Help / usage text for the `fim-*` commands: the [`Help`] topic table over
//! one private content function per command.
//!
//! Line grammar: every topic starts with the product header, then a
//! `fim-X : description` line, then interleaved `Usage:` / `  <arg> : desc` /
//! `Note:` / `Example:` lines in the exact order the builder calls were made.

/// The help topics of the CLI.
pub struct Help;

impl Help {
  /// Top-level usage (shown on stderr by `fim-help` with no topic).
  pub fn usage() -> String {
    HelpEntry::new("fim-help")
            .with_description("See usage details for specified command")
            .with_usage("fim-help <cmd>")
            .with_args(&[("cmd", "Name of the command to display help details")])
            .with_note("Available commands: fim-{bind,boot,capsule,desktop,env,exec,instance,layer,options,overlay,perms,root,sandbox,unshare,version}")
            .with_example("fim-help bind")
            .into_string()
  }

  /// Usage text for `topic`, or `None` if the topic is unknown.
  pub fn topic(topic: &str) -> Option<String> {
    match topic {
      "bind" => Some(bind_usage()),
      "boot" => Some(boot_usage()),
      "capsule" => Some(capsule_usage()),
      "desktop" => Some(desktop_usage()),
      "env" => Some(env_usage()),
      "exec" => Some(exec_usage()),
      "instance" => Some(instance_usage()),
      "layer" => Some(layer_usage()),
      "options" => Some(options_usage()),
      "overlay" => Some(overlay_usage()),
      "perms" => Some(perms_usage()),
      "root" => Some(root_usage()),
      "sandbox" => Some(sandbox_usage()),
      "unshare" => Some(unshare_usage()),
      "version" => Some(version_usage()),
      _ => None,
    }
  }
}

/// Fluent builder producing one topic's help text.
struct HelpEntry {
  msg: String,
  name: String,
}

impl HelpEntry {
  fn new(name: &str) -> HelpEntry {
    HelpEntry {
      msg: "Flatimage - Portable Linux Applications\n".to_string(),
      name: name.to_string(),
    }
  }

  fn with_description(mut self, description: &str) -> HelpEntry {
    self.msg.push_str(&format!("{} : {}\n", self.name, description));
    self
  }

  fn with_usage(mut self, usage: &str) -> HelpEntry {
    self.msg.push_str(&format!("Usage: {usage}\n"));
    self
  }

  fn with_args(mut self, args: &[(&str, &str)]) -> HelpEntry {
    for (arg, description) in args {
      self.msg.push_str(&format!("  <{arg}> : {description}\n"));
    }
    self
  }

  fn with_note(mut self, note: &str) -> HelpEntry {
    self.msg.push_str(&format!("Note: {note}\n"));
    self
  }

  fn with_example(mut self, example: &str) -> HelpEntry {
    self.msg.push_str(&format!("Example: {example}\n"));
    self
  }

  fn into_string(self) -> String {
    self.msg
  }
}

fn bind_usage() -> String {
  HelpEntry::new("fim-bind")
    .with_description("Bind paths from the host to inside the container")
    .with_usage("fim-bind <add> <src>:<dst>:<mode>...")
    .with_args(&[
      ("add", "Add one or more bindings"),
      ("src:dst:mode", "Host path : container path : ro|rw|dev"),
    ])
    .with_usage("fim-bind <set> <src>:<dst>:<mode>...")
    .with_args(&[
      ("set", "Replace all bindings with one or more new ones"),
      ("src:dst:mode", "Host path : container path : ro|rw|dev"),
    ])
    .with_usage("fim-bind <del> <index>")
    .with_args(&[
      ("del", "Deletes a binding with the specified index"),
      ("index", "Index of the binding to erase"),
    ])
    .with_usage("fim-bind <list>")
    .with_args(&[("list", "Lists current bindings")])
    .with_usage("fim-bind <clear>")
    .with_args(&[("clear", "Removes all bindings")])
    .with_note("Source / destination paths containing literal ':' are not supported")
    .into_string()
}

fn boot_usage() -> String {
  HelpEntry::new("fim-boot")
    .with_description("Configure the default startup command")
    .with_usage("fim-boot <set> <command> [args...]")
    .with_args(&[
      ("set", "Execute <command> with optional [args] when FlatImage is launched"),
      ("command", "Startup command"),
      ("args...", "Arguments for the startup command"),
    ])
    .with_example("fim-boot set echo test")
    .with_usage("fim-boot <show|clear>")
    .with_args(&[
      ("show", "Displays the current startup command"),
      ("clear", "Clears the set startup command"),
    ])
    .into_string()
}

fn options_usage() -> String {
  HelpEntry::new("fim-options")
    .with_description("Toggle runtime options (casefold filesystem, startup notification)")
    .with_note("Options: casefold, notify, all")
    .with_usage("fim-options <add|del|set> <options...>")
    .with_args(&[
      ("add", "Enable one or more options"),
      ("del", "Disable one or more options"),
      ("set", "Replace all enabled options with the specified set"),
      ("options...", "One or more options"),
    ])
    .with_example("fim-options add casefold notify")
    .with_example("fim-options set casefold")
    .with_note("The 'all' option enables every option and cannot be combined with others")
    .with_usage("fim-options <list|clear>")
    .with_args(&[
      ("list", "Lists the currently enabled options"),
      ("clear", "Disable all options"),
    ])
    .into_string()
}

fn capsule_usage() -> String {
  HelpEntry::new("fim-capsule")
    .with_description("Toggle host userspace capsules brought into the sandbox")
    .with_note("Capsules: audio, gpu, all")
    .with_note("Capsules layer on top of the matching permission")
    .with_usage("fim-capsule <add|del|set> <capsules...>")
    .with_args(&[
      ("add", "Enable one or more capsules"),
      ("del", "Disable one or more capsules"),
      ("set", "Replace all enabled capsules with the specified set"),
      ("capsules...", "One or more capsules"),
    ])
    .with_example("fim-capsule add gpu")
    .with_example("fim-capsule add audio")
    .with_example("fim-capsule set audio gpu")
    .with_note("The 'all' capsule enables every capsule and cannot be combined with others")
    .with_usage("fim-capsule <list|clear>")
    .with_args(&[
      ("list", "Lists the currently enabled capsules"),
      ("clear", "Disable all capsules"),
    ])
    .into_string()
}

fn desktop_usage() -> String {
  HelpEntry::new("fim-desktop")
    .with_description("Configure the desktop integration")
    .with_usage("fim-desktop manifest <set> <json-file>")
    .with_args(&[
      ("manifest", "Manage the JSON config (name, icon, categories, integrations)"),
      ("set", "Load metadata from a JSON file (also extracts icon to icon slot)"),
      ("json-file", "Path to the JSON file"),
    ])
    .with_usage("fim-desktop manifest <show|clear>")
    .with_args(&[("show", "Print the stored JSON"), ("clear", "Wipe the stored JSON")])
    .with_usage("fim-desktop integrations <set> <items...>")
    .with_args(&[
      ("integrations", "Manage which integrations are active on disk"),
      ("set", "Replace the active set"),
      ("items...", "One or more of: entry, mimetype, icon"),
    ])
    .with_usage("fim-desktop integrations <show|clear>")
    .with_args(&[
      ("show", "Print the currently active items"),
      ("clear", "Empty the active set"),
    ])
    .with_usage("fim-desktop entry <set> <.desktop-file>")
    .with_args(&[
      ("entry", "Manage the .desktop file content (override; empty = use generated default)"),
      ("set", "Replace the stored .desktop content"),
      (".desktop-file", "Path to a .desktop file"),
    ])
    .with_usage("fim-desktop entry <show|clear>")
    .with_usage("fim-desktop mimetype <set> <xml-file>")
    .with_args(&[
      ("mimetype", "Manage the MIME type XML content (override; empty = use generated default)"),
      ("set", "Replace the stored MIME XML"),
      ("xml-file", "Path to an XML file"),
    ])
    .with_usage("fim-desktop mimetype <show|clear>")
    .with_usage("fim-desktop icon <set> <png|svg|jpg-file>")
    .with_args(&[
      ("icon", "Manage the icon image bytes"),
      ("set", "Replace the stored icon (PNG, JPG, or SVG)"),
      ("png|svg|jpg-file", "Path to a PNG, JPG, or SVG file"),
    ])
    .with_usage("fim-desktop icon <show|clear>")
    .with_args(&[
      ("show", "Print the stored icon bytes to stdout (binary)"),
      ("clear", "Wipe the stored icon"),
    ])
    .into_string()
}

fn env_usage() -> String {
  HelpEntry::new("fim-env")
    .with_description("Define environment variables in FlatImage")
    .with_usage("fim-env <add|set> <'key=value'...>")
    .with_args(&[
      ("add", "Include a novel environment variable"),
      ("set", "Redefines the environment variables as the input arguments"),
      ("'key=value'...", "List of variables to add or set"),
    ])
    .with_example("fim-env add 'APP_NAME=hello-world' 'HOME=/home/my-app'")
    .with_usage("fim-env <del> <keys...>")
    .with_args(&[
      ("del", "Delete one or more environment variables"),
      ("keys...", "List of variable names to delete"),
    ])
    .with_example("fim-env del APP_NAME HOME")
    .with_usage("fim-env <list>")
    .with_args(&[("list", "Lists configured environment variables")])
    .with_usage("fim-env <clear>")
    .with_args(&[("clear", "Clears configured environment variables")])
    .into_string()
}

fn exec_usage() -> String {
  HelpEntry::new("fim-exec")
    .with_description("Executes a command inside the container")
    .with_usage("fim-exec [--uid <uid>] [--gid <gid>] <program> [args...]")
    .with_args(&[
      ("--uid", "Run with the specified user ID (e.g., --uid 0 for root)"),
      ("--gid", "Run with the specified group ID (e.g., --gid 0 for root)"),
      ("program", "Name of the program to execute, it can be the name of a binary or the full path"),
      ("args...", "Arguments for the executed program"),
    ])
    .with_example(r#"fim-exec echo -e "hello\nworld""#)
    .with_example("fim-exec --uid 0 --gid 0 id")
    .into_string()
}

fn instance_usage() -> String {
  HelpEntry::new("fim-instance")
    .with_description("Run instance commands")
    .with_usage("fim-instance <exec> [args...]")
    .with_args(&[
      ("exec", "Run a command in the instance running on this data directory"),
      ("args", "Command and arguments to run in the instance"),
    ])
    .with_example("fim-instance exec echo hello")
    .into_string()
}

fn layer_usage() -> String {
  HelpEntry::new("fim-layer")
        .with_description("Manage the layer stack and save the live overlay")
        .with_usage("fim-layer overlay save [--from=<dir>] [--to=<dst>]")
        .with_args(&[
            ("overlay", "Operates on the live runtime overlay"),
            ("save", "Save the overlay (or any directory) to a destination"),
            ("--from", "Source directory; defaults to the live overlay"),
            ("--to", "Destination; defaults to the FlatImage binary. '@layers' is the managed layers directory"),
        ])
        .with_example("fim-layer overlay save")
        .with_example("fim-layer overlay save --to=@layers")
        .with_example("fim-layer overlay save --to=./out.layer")
        .with_example("fim-layer overlay save --from=./mydir --to=./out.layer")
        .with_usage("fim-layer stack add [--mount=<path>] <file.layer>")
        .with_args(&[
            ("stack", "Operates on the committed layer stack"),
            ("add", "Append an existing layer file to the stack"),
            ("--mount", "Mount the added layer at an absolute container path (grafted into the active root, writable)"),
        ])
        .with_example("fim-layer stack add ./game.layer")
        .with_example("fim-layer stack add --mount=/opt/game ./game.layer")
        .with_usage("fim-layer stack list")
        .with_args(&[
            ("list", "Print embedded and external layers (fields: index, hash, offset, size, path, kind, dst)"),
        ])
        .with_usage("fim-layer mount <set|del|list|clear>")
        .with_args(&[
            ("mount", "View and manage per-layer mountpoints"),
            ("set", "Set a layer's mountpoint: set <hash> <path>. A known included layer is re-pointed; an unregistered hash records an external layer supplied at launch via FIM_LAYERS"),
            ("del", "Remove a layer's mountpoint: del <hash>. An external registration is dropped entirely"),
            ("list", "Print layers that carry a mountpoint (fields: hash, dst)"),
            ("clear", "Remove every layer mountpoint"),
        ])
        .with_example("fim-layer mount set <sha256> /opt/game")
        .with_example("fim-layer mount del <sha256>")
        .with_example("fim-layer mount list")
        .into_string()
}

fn overlay_usage() -> String {
  HelpEntry::new("fim-overlay")
    .with_description("Show or select the default overlay filesystem")
    .with_usage("fim-overlay <set> <overlayfs|unionfs|builtin>")
    .with_args(&[
      ("set", "Sets the default overlay filesystem to use"),
      ("overlayfs", "Uses 'fuse-overlayfs' as the overlay filesystem"),
      ("unionfs", "Uses 'unionfs-fuse' as the overlay filesystem"),
      ("builtin", "Uses the sandbox's native overlay (default)"),
    ])
    .with_usage("fim-overlay <show>")
    .with_args(&[("show", "Shows the current overlay filesystem")])
    .with_usage("fim-overlay <clear>")
    .with_args(&[("clear", "Reverts the overlay backend to the built-in default (builtin)")])
    .into_string()
}

fn sandbox_usage() -> String {
  HelpEntry::new("fim-sandbox")
    .with_description("Select how a bare execution runs the boot program")
    .with_usage("fim-sandbox <clear>")
    .with_args(&[("clear", "Returns to running the boot program inside bubblewrap")])
    .with_usage("fim-sandbox <set> <none|bwrap>")
    .with_args(&[
      ("set", "Sets how a bare execution runs the boot program"),
      ("none", "Runs the boot program on the host"),
      ("bwrap", "Runs the boot program inside bubblewrap (default)"),
    ])
    .with_usage("fim-sandbox <show>")
    .with_args(&[("show", "Shows the stored sandbox mode")])
    .into_string()
}

fn perms_usage() -> String {
  HelpEntry::new("fim-perms")
    .with_description("Edit current permissions for the flatimage")
    .with_note(
      "Permissions: all,audio,dbus_system,dbus_user,dev,gpu,home,input,media,network,optical,shm,udev,usb,wayland,xorg",
    )
    .with_usage("fim-perms <add|del|set> <perms...>")
    .with_args(&[
      ("add", "Allow one or more permissions"),
      ("del", "Delete one or more permissions"),
      ("set", "Replace all permissions with the specified set"),
      ("perms...", "One or more permissions"),
    ])
    .with_example("fim-perms add home network gpu")
    .with_example("fim-perms set wayland audio network")
    .with_note("The 'all' permission sets all available permissions and cannot be combined with other permissions")
    .with_usage("fim-perms <list|clear>")
    .with_args(&[
      ("list", "Lists the current permissions"),
      ("clear", "Clears all permissions"),
    ])
    .into_string()
}

fn root_usage() -> String {
  HelpEntry::new("fim-root")
    .with_description("Manage root systems")
    .with_usage("fim-root builder <args>...")
    .with_args(&[
      ("builder", "Delegate to the package resolver. Args are passed verbatim."),
      ("args...", "Arguments forwarded to the package resolver (install/search/query/remote/release)"),
    ])
    .with_example("fim-root builder --from debian:bookworm install bash firefox")
    .with_example("fim-root builder --from alpine:v3.21 search 'busybox*'")
    .with_example("fim-root builder remote list")
    .with_usage("fim-root system list")
    .with_args(&[
      ("system", "Manage roots already installed on this image"),
      ("list", "List installed root systems with the active marker"),
    ])
    .with_usage("fim-root system use <name>")
    .with_args(&[
      ("use", "Switch the active root system to <name>"),
      ("name", "Name of an installed root (see system list)"),
    ])
    .with_example("fim-root system use arch-rolling")
    .with_usage("fim-root system show")
    .with_args(&[("show", "Print the active root system name (or empty stdout when none is configured)")])
    .with_note("Pass --help to fim-root builder for the package resolver's full grammar.")
    .into_string()
}

fn unshare_usage() -> String {
  HelpEntry::new("fim-unshare")
    .with_description("Configure namespace unsharing options for isolation")
    .with_note("Unshare options: all,user,ipc,pid,net,uts,cgroup")
    .with_note("USER and CGROUP use '-try' variants in bubblewrap for permissiveness")
    .with_usage("fim-unshare <add|del|set> <options...>")
    .with_args(&[
      ("add", "Enable one or more unshare options"),
      ("del", "Remove one or more unshare options"),
      ("set", "Replace all unshare options with the specified set"),
      ("options...", "One or more unshare options (space-separated)"),
    ])
    .with_example("fim-unshare add ipc pid")
    .with_example("fim-unshare set user ipc net")
    .with_note("The 'all' option enables all available unshare options and cannot be combined with others")
    .with_usage("fim-unshare <list|clear>")
    .with_args(&[
      ("list", "Lists the current unshare options"),
      ("clear", "Clears all unshare options"),
    ])
    .into_string()
}

fn version_usage() -> String {
  HelpEntry::new("fim-version")
    .with_description("Displays version information of FlatImage")
    .with_usage("fim-version [--format=<plain|short|json>]")
    .with_args(&[
      ("--format=plain", "Full build metadata + dependency tree, dotted KEY=VALUE"),
      ("--format=short", "Just 'version.tag=<semver>' (alias for the default)"),
      ("--format=json", "Same content as plain, formatted as JSON"),
    ])
    .with_note("With no --format flag, prints only 'version.tag=<semver>'.")
    .with_example("fim-version")
    .with_example("fim-version --format=plain")
    .with_example("fim-version --format=json")
    .into_string()
}
