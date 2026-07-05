//! Portal dispatcher entrypoint (in-container side): deserializes the
//! `FIM_DISPATCHER_CFG` payload and dispatches the requested command through
//! the host daemon.

use anyhow::{Context, Result};
use fim::internal::log::Log;
use fim::internal::payload::Payload;
use fim::portal::dispatcher::Dispatcher;

fn run(args: &[String]) -> Result<i32> {
  let dispatcher = Dispatcher::from_json(&std::env::var("FIM_DISPATCHER_CFG").context("FIM_DISPATCHER_CFG")?)?;
  let _ = Log::set_sink_file(&dispatcher.path_file_log);
  dispatcher.dispatch(args)
}

fn main() {
  Log::init();
  let args: Vec<String> = std::env::args().skip(1).collect();
  if args.is_empty() {
    log::error!("No arguments for dispatcher");
    std::process::exit(1);
  }
  match run(&args) {
    Ok(code) => std::process::exit(code),
    Err(e) => {
      log::error!("{e:#}");
      std::process::exit(1);
    }
  }
}
