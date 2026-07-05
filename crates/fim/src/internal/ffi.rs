//! C-string construction for FFI call sites.

use anyhow::{Context, Result};
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// C-string conversions shared by every FFI call site.
pub struct Cstr;

impl Cstr {
  /// `path` as a `CString`; errors when the path contains a NUL byte.
  pub fn path(path: &Path) -> Result<CString> {
    CString::new(path.as_os_str().as_bytes()).context("path contains NUL")
  }

  /// `bytes` as a `CString`; errors on an interior NUL byte.
  pub fn bytes(bytes: Vec<u8>) -> Result<CString> {
    CString::new(bytes).context("string contains NUL")
  }

  /// NULL-terminated `*const c_char` view over a CString list (for execve).
  /// The pointers reference the CStrings' heap buffers, which stay put for
  /// the lifetime of `strings`.
  pub fn ptr_vec(strings: &[CString]) -> Vec<*const libc::c_char> {
    let mut out: Vec<*const libc::c_char> = strings.iter().map(|s| s.as_ptr()).collect();
    out.push(std::ptr::null());
    out
  }
}
