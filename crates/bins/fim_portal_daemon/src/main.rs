//! Portal daemon entrypoint (host side): builds the
//! [`Listener`](fim::portal::listener::Listener) from the environment
//! payloads and runs its listen-and-fork loop.

use fim::internal::log::Log;
use fim::portal::listener::Listener;

fn main() {
  Log::init();
  let result = Listener::from_env().and_then(|listener| listener.listen());
  if let Err(e) = result {
    log::error!("{e:#}");
    std::process::exit(1);
  }
}
