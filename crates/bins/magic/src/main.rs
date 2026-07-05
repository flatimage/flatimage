//! Stamp the FlatImage magic bytes (`F`, `I`, 0x01) at byte offset 8 of the
//! assembled binary (post-link build step). Exit-code contract: "Invalid
//! parameters" exits 1; the per-stage open/seek/write failures exit 255 with
//! their stage-specific texts.

use std::fs::OpenOptions;
use std::io::{Seek, SeekFrom, Write};

fn main() {
  let args: Vec<String> = std::env::args().collect();
  if args.len() != 2 {
    eprintln!("Invalid parameters");
    std::process::exit(1);
  }

  let Ok(mut file) = OpenOptions::new().read(true).write(true).open(&args[1]) else {
    eprintln!("Error opening file");
    std::process::exit(255);
  };

  if file.seek(SeekFrom::Start(8)).is_err() {
    eprintln!("Error seeking position");
    std::process::exit(255);
  }

  if file.write_all(&[b'F', b'I', 0x01]).is_err() {
    eprintln!("Error writing to file");
    std::process::exit(255);
  }

  println!("Patched file {}", args[1]);
}
