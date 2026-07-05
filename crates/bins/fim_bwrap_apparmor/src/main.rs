//! Run (via pkexec) to install an AppArmor profile granting `userns` to a
//! copy of bwrap at `/opt/flatimage/bwrap`. Args: `<logfile> <src_bwrap>`.

use fim::internal::env::Env;
use fim::internal::log::Log;
use fim::internal::process::Subprocess;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const PROFILE: &str = "abi <abi/4.0>,
include <tunables/global>
profile bwrap /opt/flatimage/bwrap flags=(unconfined) {
  userns,
}
";

fn main() {
  Log::init();
  let args: Vec<String> = std::env::args().collect();
  if args.len() != 3 {
    log::error!("Incorrect # of arguments for bwrap-apparmor");
    std::process::exit(1);
  }
  let src_bwrap = &args[2];

  let _ = Log::set_sink_file(Path::new(&args[1]));

  match install(src_bwrap) {
    Ok(code) => std::process::exit(code),
    Err(e) => {
      log::error!("{e:#}");
      std::process::exit(1);
    }
  }
}

fn install(src_bwrap: &str) -> anyhow::Result<i32> {
  let apparmor_parser = Env::search_path("apparmor_parser")?;
  // The profile attaches by executable path, so bwrap must run from a
  // fixed copy at /opt/flatimage/bwrap.
  std::fs::create_dir_all("/opt/flatimage")?;
  std::fs::copy(src_bwrap, "/opt/flatimage/bwrap")?;
  std::fs::set_permissions("/opt/flatimage/bwrap", std::fs::Permissions::from_mode(0o755))?;
  std::fs::write("/etc/apparmor.d/flatimage", PROFILE)?;
  // `-r` replaces the profile when a previous load is already active.
  Subprocess::run(Command::new(apparmor_parser).arg("-r").arg("/etc/apparmor.d/flatimage"))
}
