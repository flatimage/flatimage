//! FlatImage entry point. The objcopy-patched `FIM_RESERVED_OFFSET` section
//! reaches this binary through the `fim` library it links.

use anyhow::Context;
use fim::config::FlatImage;
use fim::internal::log::Log;
use fim::parser::interface::Command;
use fim::relocate::Relocation;
use std::ffi::OsString;

fn main() {
  Log::init();

  std::env::set_var("FIM_VERSION", fim::common::FIM_VERSION);
  std::env::set_var("FIM_COMMIT", fim::common::FIM_COMMIT);
  std::env::set_var("FIM_TIMESTAMP", fim::common::FIM_TIMESTAMP);

  let argv: Vec<OsString> = std::env::args_os().collect();
  match run(&argv).context("The program exited with an error") {
    Ok(code) => std::process::exit(code),
    Err(e) => {
      // Rendered by hand so the error text also reaches boot.log and
      // the process exits 125; the format matches anyhow's own
      // `Error: {e:?}` output.
      let text = format!("Error: {e:?}");
      Log::write_raw(&text);
      eprintln!("{text}");
      std::process::exit(125);
    }
  }
}

fn run(argv: &[OsString]) -> anyhow::Result<i32> {
  // May extract tools and re-exec fim_boot (never returns in that case).
  Relocation::run(argv)?;

  let mut fim = FlatImage::new()?;

  let _ = Log::set_sink_file(&fim.logs.path_file_boot);

  let args: Vec<String> = argv.iter().map(|a| a.to_string_lossy().into_owned()).collect();

  Command::parse(&args)?.run(&mut fim)
}
