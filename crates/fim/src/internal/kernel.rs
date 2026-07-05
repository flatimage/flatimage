//! Kernel-state probes.

use anyhow::{Context, Result};
use std::io::{BufRead, BufReader};

/// Kernel probes read from `/proc`.
pub struct Kernel;

impl Kernel {
  /// True iff `/proc/modules` lists a module whose line contains `name`.
  pub fn module_loaded(name: &str) -> Result<bool> {
    let file = std::fs::File::open("/proc/modules").context("could not open /proc/modules")?;
    for line in BufReader::new(file).lines() {
      let line = line?;
      if line.contains(name) {
        return Ok(true);
      }
    }
    Ok(false)
  }
}

#[cfg(test)]
mod tests {
  use super::Kernel;

  #[test]
  fn module_loaded_finds_a_listed_module_and_misses_a_nonsense_name() {
    // The positive probe uses a module the kernel actually lists, so the
    // test asserts real matching, not a guessed module set.
    let first = std::fs::read_to_string("/proc/modules")
      .unwrap()
      .lines()
      .next()
      .and_then(|l| l.split_whitespace().next().map(str::to_string))
      .expect("/proc/modules must list at least one module");
    assert!(Kernel::module_loaded(&first).unwrap());
    assert!(!Kernel::module_loaded("fim_no_such_module_xyz").unwrap());
  }
}
