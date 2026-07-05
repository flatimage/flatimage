//! Shared sandbox data: the native-overlay configuration.

use std::path::PathBuf;

/// Native-overlay configuration (bwrap `--overlay`).
#[derive(Clone, Debug)]
pub struct Overlay {
  pub vec_path_dir_layer: Vec<PathBuf>,
  pub path_dir_upper: PathBuf,
  pub path_dir_work: PathBuf,
}
