//! Parsed-command data model: one enum per `fim-*` command, with the top-level
//! [`Command`] as the union the executor matches on. A read verb's `format` is
//! `Option<Format>` (`None` = `--format` not passed).

use crate::internal::report::Format;
use crate::reserved::bindings::Bind;
use crate::reserved::capsules::Capsule;
use crate::reserved::desktop::manifest::IntegrationItem;
use crate::reserved::options::Option_ as RuntimeOption;
use crate::reserved::overlay::OverlayType;
use crate::reserved::permissions::Permission;
use crate::reserved::sandbox::Sandbox;
use crate::reserved::unshare::Unshare;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub enum CmdRoot {
  Builder(Vec<String>),
  SystemList { format: Option<Format> },
  SystemUse { name: String },
  SystemShow { format: Option<Format> },
}

pub struct CmdExec {
  pub uid: Option<u32>,
  pub gid: Option<u32>,
  pub program: String,
  pub args: Vec<String>,
}

pub enum CmdPerms {
  Add(BTreeSet<Permission>),
  Clear,
  Del(BTreeSet<Permission>),
  List { format: Option<Format> },
  Set(BTreeSet<Permission>),
}

pub enum CmdEnv {
  Add(Vec<String>),
  Clear,
  Del(Vec<String>),
  List { format: Option<Format> },
  Set(Vec<String>),
}

/// A `set <path> | show [--format] | clear` verb (manifest/entry/mimetype/icon).
pub enum DesktopFile {
  Set(PathBuf),
  Show { format: Option<Format> },
  Clear,
}

pub enum DesktopIntegrations {
  Set(BTreeSet<IntegrationItem>),
  Show { format: Option<Format> },
  Clear,
}

pub enum CmdDesktop {
  Manifest(DesktopFile),
  Integrations(DesktopIntegrations),
  Entry(DesktopFile),
  Mimetype(DesktopFile),
  Icon(DesktopFile),
}

pub enum CmdBoot {
  Clear,
  Set { program: String, args: Vec<String> },
  Show { format: Option<Format> },
}

pub enum CmdLayer {
  OverlaySave {
    path_from: Option<PathBuf>,
    path_to: Option<PathBuf>,
  },
  StackAdd {
    path: PathBuf,
    mount: Option<PathBuf>,
  },
  StackList {
    format: Option<Format>,
  },
  MountSet {
    hash: String,
    dst: PathBuf,
  },
  MountDel {
    hash: String,
  },
  MountList {
    format: Option<Format>,
  },
  MountClear,
}

pub enum CmdBind {
  Add(Vec<Bind>),
  Clear,
  Del(usize),
  List { format: Option<Format> },
  Set(Vec<Bind>),
}

pub enum CmdOptions {
  Add(BTreeSet<RuntimeOption>),
  Clear,
  Del(BTreeSet<RuntimeOption>),
  List { format: Option<Format> },
  Set(BTreeSet<RuntimeOption>),
}

pub enum CmdCapsule {
  Add(BTreeSet<Capsule>),
  Clear,
  Del(BTreeSet<Capsule>),
  List { format: Option<Format> },
  Set(BTreeSet<Capsule>),
}

pub enum CmdInstance {
  /// Command + arguments to run in the running instance.
  Exec(Vec<String>),
}

pub enum CmdOverlay {
  Clear,
  Set(OverlayType),
  Show { format: Option<Format> },
}

pub enum CmdSandbox {
  Clear,
  Set(Sandbox),
  Show { format: Option<Format> },
}

pub enum CmdUnshare {
  Add(BTreeSet<Unshare>),
  Clear,
  Del(BTreeSet<Unshare>),
  List { format: Option<Format> },
  Set(BTreeSet<Unshare>),
}

pub enum CmdVersion {
  Show { format: Option<Format> },
}

/// Bare invocation (no `fim-*` subcommand): run the boot program with the
/// stored args plus the full argv tail (everything after argv[0]).
pub struct CmdRun {
  pub args: Vec<String>,
}

/// The full parsed command.
pub enum Command {
  Root(CmdRoot),
  Exec(CmdExec),
  Perms(CmdPerms),
  Env(CmdEnv),
  Desktop(CmdDesktop),
  Layer(CmdLayer),
  Bind(CmdBind),
  Options(CmdOptions),
  Capsule(CmdCapsule),
  Boot(CmdBoot),
  Instance(CmdInstance),
  Overlay(CmdOverlay),
  Sandbox(CmdSandbox),
  Unshare(CmdUnshare),
  Version(CmdVersion),
  /// Bare invocation (no `fim-*` subcommand) — run the boot program.
  Run(CmdRun),
  /// A command whose work already happened during parse (e.g. help);
  /// running it just returns success.
  Exit,
}
