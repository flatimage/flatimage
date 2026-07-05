//! Launch-time reconciliation: the on-disk XDG state is made to match the
//! stored slots.

use super::artifacts::Artifacts;
use super::manifest::Manifest;
use crate::config::{Scratch, Xdg};
use crate::internal::env::Env;
use crate::internal::process::Subprocess;
use crate::reserved::desktop::manifest::IntegrationItem;
use crate::reserved::Store;
use anyhow::Result;
use std::process::Command;
use strum::IntoEnumIterator;

pub struct Reconciler<'a> {
  store: &'a Store,
  scratch: &'a Scratch,
  is_notify: bool,
}

impl<'a> Reconciler<'a> {
  pub fn new(store: &'a Store, scratch: &'a Scratch, is_notify: bool) -> Self {
    Reconciler {
      store,
      scratch,
      is_notify,
    }
  }

  /// Reconcile on-disk state with the stored slots: each [`IntegrationItem`]
  /// the manifest lists is installed, and each one it leaves out is erased.
  /// Without a stored manifest there is nothing to reconcile and the launch
  /// proceeds.
  pub fn apply(&self) -> Result<()> {
    let Some(desktop) = Manifest::new(self.store).show()? else {
      log::debug!("Missing or misconfigured desktop integration");
      return Ok(());
    };
    let artifacts = Artifacts::open(self.store, self.scratch)?;

    for item in IntegrationItem::iter() {
      match desktop.integrations.contains(&item) {
        true => artifacts.install(item, &desktop)?,
        false => artifacts.erase(item, &desktop.name)?,
      }
    }

    if self.is_notify {
      self.notify(artifacts.xdg(), &desktop.name);
    } else {
      log::debug!("Notify is disabled");
    }

    Ok(())
  }

  /// Startup notification via notify-send: the 64px application PNG,
  /// falling back to the scalable SVG; any failure logs an error and
  /// never aborts the launch.
  fn notify(&self, xdg: &Xdg, name: &str) {
    let Ok(bash) = Env::search_path("bash") else {
      log::error!("Failed to send notification");
      return;
    };
    let png64 = xdg.paths_icon_png(name, 64).path_file_application;
    let icon_path = if png64.exists() {
      png64
    } else {
      xdg.paths_icon_svg(name).path_file_application
    };
    let sent = Subprocess::run(
      Command::new(bash)
        .arg("-c")
        .arg(r#"notify-send "$@""#)
        .arg("--")
        .arg("-i")
        .arg(&icon_path)
        .arg(format!("Started '{name}' FlatImage")),
    );
    if sent.is_err() {
      log::error!("Failed to send notification");
    }
  }
}
