//! The `[u64-LE size][bytes]` appended-frame format — the one owner of the
//! layout that carries both embedded tools and layers behind the boot ELF.

use anyhow::{Context, Result};
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// One appended frame: `offset` is the payload start (just past the 8-byte
/// size prefix), `size` the payload length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
  pub offset: u64,
  pub size: u64,
}

impl Frame {
  /// The first byte past this frame — where the next frame's size prefix
  /// begins.
  pub fn end(&self) -> u64 {
    self.offset + self.size
  }
}

/// The appended-frame format: writer and reader over one on-disk layout.
pub struct Frames;

impl Frames {
  /// Append `[u64-LE size][bytes]` of `path_payload` to `path_binary`.
  pub fn append(path_binary: &Path, path_payload: &Path) -> Result<(u64, u64)> {
    let file_binary = std::fs::OpenOptions::new()
      .append(true)
      .open(path_binary)
      .with_context(|| format!("Failed to open output file '{}'", path_binary.display()))?;
    // EOF before the append is where the 8-byte size prefix lands; the
    // payload begins 8 bytes later.
    let offset_frame = file_binary
      .metadata()
      .with_context(|| format!("Failed to stat output file '{}'", path_binary.display()))?
      .len();
    let mut file_payload = std::fs::File::open(path_payload)
      .with_context(|| format!("Failed to open input file '{}'", path_payload.display()))?;
    let size = file_payload.metadata()?.len();
    let mut writer = BufWriter::new(file_binary);
    writer.write_all(&size.to_le_bytes())?;
    std::io::copy(&mut file_payload, &mut writer).context("Error writing data to file")?;
    writer.flush()?;
    Ok((offset_frame + 8, size))
  }

  /// Walk the frames of `path` starting at `offset`.
  pub fn iter(path: &Path, offset: u64) -> FrameIter {
    let file = File::open(path)
      .ok()
      .and_then(|mut f| f.seek(SeekFrom::Start(offset)).is_ok().then_some(f));
    FrameIter { file, offset }
  }
}

/// Iterator over the frames of one file; see [`Frames::iter`].
pub struct FrameIter {
  file: Option<File>,
  offset: u64,
}

impl Iterator for FrameIter {
  type Item = Frame;

  fn next(&mut self) -> Option<Frame> {
    let file = self.file.as_mut()?;
    // Each frame starts with the payload size. Hitting EOF here means
    // the previous frame was the last one.
    let mut size_buf = [0u8; 8];
    if file.read_exact(&mut size_buf).is_err() {
      self.file = None;
      return None;
    }
    let size = u64::from_le_bytes(size_buf);
    // A zero size is the stream terminator: with no frames appended this
    // read lands in zeroed padding, not a frame.
    if size == 0 {
      self.file = None;
      return None;
    }
    let frame = Frame {
      offset: self.offset + 8,
      size,
    };
    // Jump over the payload to the next frame's size prefix.
    self.offset = frame.end();
    if file.seek(SeekFrom::Start(self.offset)).is_err() {
      self.file = None;
    }
    Some(frame)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::PathBuf;

  /// A per-test temp directory removed on drop.
  struct Dir(PathBuf);

  impl Dir {
    fn new(name: &str) -> Dir {
      let path = std::env::temp_dir().join(format!("fim-frames-test-{}-{name}", std::process::id()));
      let _ = std::fs::remove_dir_all(&path);
      std::fs::create_dir_all(&path).unwrap();
      Dir(path)
    }
  }

  impl Drop for Dir {
    fn drop(&mut self) {
      let _ = std::fs::remove_dir_all(&self.0);
    }
  }

  #[test]
  fn append_missing_input_names_the_input_file() {
    let dir = Dir::new("no-input");
    let binary = dir.0.join("app");
    std::fs::write(&binary, b"ELF").unwrap();
    let err = Frames::append(&binary, &dir.0.join("absent.layer")).unwrap_err();
    assert!(err.to_string().starts_with("Failed to open input file"), "{err}");
  }

  #[test]
  fn append_missing_output_names_the_output_file() {
    let dir = Dir::new("no-output");
    let payload = dir.0.join("a.layer");
    std::fs::write(&payload, b"DWARFS").unwrap();
    let err = Frames::append(&dir.0.join("absent-binary"), &payload).unwrap_err();
    assert!(err.to_string().starts_with("Failed to open output file"), "{err}");
  }

  #[test]
  fn append_writes_size_framed_bytes() {
    let dir = Dir::new("frame");
    let binary = dir.0.join("app");
    std::fs::write(&binary, b"HEAD").unwrap();
    // Larger than any internal copy buffer so the streamed path is exercised.
    let payload: Vec<u8> = (0..3 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect();
    let layer = dir.0.join("a.layer");
    std::fs::write(&layer, &payload).unwrap();
    let (offset, size) = Frames::append(&binary, &layer).unwrap();
    assert_eq!((offset, size), (12, payload.len() as u64));
    let out = std::fs::read(&binary).unwrap();
    assert_eq!(&out[..4], b"HEAD");
    assert_eq!(&out[4..12], &(payload.len() as u64).to_le_bytes());
    assert_eq!(&out[12..], &payload[..]);
  }

  #[test]
  fn iter_round_trips_appended_frames() {
    let dir = Dir::new("iter");
    let binary = dir.0.join("app");
    std::fs::write(&binary, b"HEAD").unwrap();
    let a = dir.0.join("a");
    let b = dir.0.join("b");
    std::fs::write(&a, b"first-payload").unwrap();
    std::fs::write(&b, b"second").unwrap();
    let first = Frames::append(&binary, &a).unwrap();
    let second = Frames::append(&binary, &b).unwrap();
    let frames: Vec<Frame> = Frames::iter(&binary, 4).collect();
    assert_eq!(frames.len(), 2);
    assert_eq!((frames[0].offset, frames[0].size), first);
    assert_eq!((frames[1].offset, frames[1].size), second);
    assert_eq!(frames[0].end(), first.0 + first.1);
  }

  #[test]
  fn iter_stops_on_a_zero_size_prefix() {
    let dir = Dir::new("zero-stop");
    let binary = dir.0.join("app");
    // A frame followed by zeroed padding (the reserved-region shape).
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(3u64).to_le_bytes());
    bytes.extend_from_slice(b"abc");
    bytes.extend_from_slice(&[0u8; 32]);
    std::fs::write(&binary, &bytes).unwrap();
    let frames: Vec<Frame> = Frames::iter(&binary, 0).collect();
    assert_eq!(frames.len(), 1);
    assert_eq!((frames[0].offset, frames[0].size), (8, 3));
  }

  #[test]
  fn iter_on_a_missing_file_yields_nothing() {
    let missing = std::env::temp_dir().join("fim-frames-definitely-missing");
    assert_eq!(Frames::iter(&missing, 0).count(), 0);
  }

  #[test]
  fn iter_ends_at_a_truncated_tail() {
    let dir = Dir::new("truncated");
    let binary = dir.0.join("app");
    // A size prefix promising more bytes than the file holds: the frame is
    // still reported (its size field parsed), and the next header read
    // fails at EOF, ending the walk.
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(100u64).to_le_bytes());
    bytes.extend_from_slice(b"short");
    std::fs::write(&binary, &bytes).unwrap();
    let frames: Vec<Frame> = Frames::iter(&binary, 0).collect();
    assert_eq!(frames.len(), 1);
  }
}
