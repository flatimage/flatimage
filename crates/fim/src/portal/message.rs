//! A portal IPC request, sent from the in-container dispatcher to the host
//! daemon as JSON. The FIFO paths are the embedded
//! [`CommandFifos`](crate::config::CommandFifos), serde-flattened so the
//! wire JSON keeps the seven flat keys.

use crate::config::CommandFifos;
use crate::internal::payload::Payload;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
  pub command: Vec<String>,
  #[serde(flatten)]
  pub fifos: CommandFifos,
  pub environment: Vec<String>,
}

impl Message {
  pub fn new(command: Vec<String>, fifos: CommandFifos, environment: Vec<String>) -> Message {
    Message {
      command,
      fifos,
      environment,
    }
  }
}

impl Payload for Message {}

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::Path;

  // The wire JSON is the IPC contract between dispatcher and daemon: the
  // seven FIFO paths appear as flat top-level keys, exactly as the septet
  // names them.
  #[test]
  fn wire_json_keeps_the_seven_flat_fifo_keys() {
    let fifos = CommandFifos::new(Path::new("/p/fifo"), 7);
    let message = Message::new(vec!["echo".into()], fifos, vec!["A=1".into()]);
    let json: serde_json::Value = serde_json::from_str(&message.to_json().unwrap()).unwrap();
    for key in [
      "command",
      "stdin",
      "stdout",
      "stderr",
      "exit",
      "pid",
      "heartbeat",
      "signal",
      "environment",
    ] {
      assert!(json.get(key).is_some(), "missing wire key '{key}'");
    }
    assert_eq!(json["stdin"], "/p/fifo/7/stdin.fifo");
    let back = Message::from_json(&message.to_json().unwrap()).unwrap();
    assert_eq!(back.fifos.signal, message.fifos.signal);
  }
}
