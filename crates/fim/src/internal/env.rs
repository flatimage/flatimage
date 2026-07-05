//! All environment-variable interaction, owned by the [`Env`] type.

use anyhow::{bail, ensure, Context, Result};
use std::path::{Path, PathBuf};

/// Environment variable access and expansion.
pub struct Env;

impl Env {
  /// Set `name=value`, replacing any existing value (setenv replace=1).
  pub fn set(name: &str, value: impl AsRef<str>) {
    std::env::set_var(name, value.as_ref());
  }

  /// Set `name=value` only if `name` is not already present (setenv replace=0).
  pub fn set_keep(name: &str, value: impl AsRef<str>) {
    if std::env::var_os(name).is_none() {
      std::env::set_var(name, value.as_ref());
    }
  }

  /// Get `name`; absence errors with `Could not read variable '<name>'`.
  pub fn get(name: &str) -> Result<String> {
    std::env::var(name).with_context(|| format!("Could not read variable '{name}'"))
  }

  /// Get `name` as an optional: `Ok(None)` when unset, `Err` when the value is
  /// not valid unicode — a set-but-undecodable variable is never treated as
  /// absent.
  pub fn get_opt(name: &str) -> Result<Option<String>> {
    match std::env::var(name) {
      Ok(value) => Ok(Some(value)),
      Err(std::env::VarError::NotPresent) => Ok(None),
      Err(std::env::VarError::NotUnicode(raw)) => {
        bail!("Variable '{name}' is not valid unicode: {raw:?}")
      }
    }
  }

  /// True iff `name` is present and equals `value`.
  pub fn exists(name: &str, value: &str) -> bool {
    std::env::var(name).map(|v| v == value).unwrap_or(false)
  }

  /// POSIX word expansion of `s` via wordexp(3): variables, tilde, command
  /// substitution, and field splitting, with the expanded fields rejoined by
  /// single spaces (lossy on whitespace runs, byte-identical for single-space
  /// content). An input that expands to zero fields (e.g. a lone unset `$VAR`)
  /// is returned unchanged. On error the unexpanded input stays usable as
  /// a fallback (`Env::expand(x).unwrap_or(x)`).
  pub fn expand(s: &str) -> Result<String> {
    wordexp::expand(s)
  }

  /// Resolve `query` against `$PATH` (or check it directly if absolute).
  pub fn search_path(query: &str) -> Result<PathBuf> {
    let candidate = Path::new(query);
    if candidate.is_absolute() {
      ensure!(candidate.exists(), "Absolute path '{query}' does not exist");
      return Ok(candidate.to_path_buf());
    }
    let path = Env::get("PATH")?;
    for dir in path.split(':') {
      let full = Path::new(dir).join(query);
      if full.exists() {
        return Ok(full);
      }
    }
    bail!("File '{query}' not found in PATH")
  }
}

/// FFI binding for wordexp(3)/wordfree(3) — the `libc` crate exposes neither.
/// glibc and musl share the three-field `wordexp_t` layout and the 1..=5
/// error numbering, so one declaration serves both build targets. wordexp
/// runs `/bin/sh` for the expansion itself, making a shell a runtime
/// dependency of expansion.
mod wordexp {
  use anyhow::{bail, Result};
  use std::ffi::{c_char, c_int, CStr, CString};

  #[repr(C)]
  struct WordExp {
    we_wordc: libc::size_t,
    we_wordv: *mut *mut c_char,
    we_offs: libc::size_t,
  }

  extern "C" {
    fn wordexp(words: *const c_char, pwordexp: *mut WordExp, flags: c_int) -> c_int;
    fn wordfree(pwordexp: *mut WordExp);
  }

  const WRDE_NOSPACE: c_int = 1;
  const WRDE_BADCHAR: c_int = 2;
  const WRDE_BADVAL: c_int = 3;
  const WRDE_CMDSUB: c_int = 4;
  const WRDE_SYNTAX: c_int = 5;

  /// The wordexp error-code label is the entire error message.
  fn error_label(code: c_int) -> &'static str {
    match code {
      WRDE_BADCHAR => "WRDE_BADCHAR",
      WRDE_BADVAL => "WRDE_BADVAL",
      WRDE_CMDSUB => "WRDE_CMDSUB",
      WRDE_NOSPACE => "WRDE_NOSPACE",
      WRDE_SYNTAX => "WRDE_SYNTAX",
      _ => "unknown",
    }
  }

  pub fn expand(s: &str) -> Result<String> {
    // An interior NUL cannot cross the C API boundary, so it errors
    // like any other failed expansion.
    let words = CString::new(s)?;
    let mut we = WordExp {
      we_wordc: 0,
      we_wordv: std::ptr::null_mut(),
      we_offs: 0,
    };
    // SAFETY: `words` outlives the call and `we` is zero-initialized
    // plain-old-data that wordexp fills in on success.
    let ret = unsafe { wordexp(words.as_ptr(), &mut we, 0) };
    if ret != 0 {
      // POSIX: only WRDE_NOSPACE may leave a partial allocation behind.
      if ret == WRDE_NOSPACE {
        unsafe { wordfree(&mut we) };
      }
      bail!("{}", error_label(ret));
    }
    // Zero fields: keep the input unchanged.
    let mut joined = s.to_string();
    if we.we_wordc > 0 {
      // SAFETY: on success we_wordv holds we_wordc NUL-terminated strings.
      let parts: Vec<String> = (0..we.we_wordc)
        .map(|i| {
          unsafe { CStr::from_ptr(*we.we_wordv.add(i)) }
            .to_string_lossy()
            .into_owned()
        })
        .collect();
      joined = parts.join(" ");
    }
    unsafe { wordfree(&mut we) };
    Ok(joined)
  }
}

#[cfg(test)]
mod tests {
  use super::Env;

  #[test]
  fn get_opt_returns_the_value_when_set() {
    std::env::set_var("FIM_TEST_GET_OPT_SET", "value");
    assert_eq!(Env::get_opt("FIM_TEST_GET_OPT_SET").unwrap(), Some("value".to_string()));
  }

  #[test]
  fn get_opt_returns_none_when_unset() {
    assert_eq!(Env::get_opt("FIM_TEST_GET_OPT_DEFINITELY_UNSET").unwrap(), None);
  }

  #[test]
  fn get_opt_errors_on_a_non_unicode_value() {
    use std::os::unix::ffi::OsStrExt;
    let name = "FIM_TEST_GET_OPT_NON_UNICODE";
    std::env::set_var(name, std::ffi::OsStr::from_bytes(&[0xff, 0xfe]));
    let err = Env::get_opt(name).unwrap_err();
    assert!(err.to_string().contains("not valid unicode"), "got: {err}");
  }

  #[test]
  fn expand_passes_a_literal_through() {
    assert_eq!(Env::expand("hello").unwrap(), "hello");
  }

  #[test]
  fn expand_resolves_a_variable() {
    std::env::set_var("FIM_TEST_EXPAND_VAR", "resolved");
    assert_eq!(Env::expand("$FIM_TEST_EXPAND_VAR").unwrap(), "resolved");
  }

  #[test]
  fn expand_runs_command_substitution() {
    assert_eq!(Env::expand("$(echo hi)").unwrap(), "hi");
  }

  #[test]
  fn expand_rejoins_fields_with_single_spaces() {
    // Unquoted whitespace runs collapse to single spaces on rejoin.
    assert_eq!(Env::expand("a   b").unwrap(), "a b");
    // Quoted whitespace is a single field and survives verbatim.
    assert_eq!(Env::expand("'a   b'").unwrap(), "a   b");
  }

  #[test]
  fn expand_preserves_a_key_value_entry_with_spaces() {
    // The whole-entry form fim-env expands on read: two fields, rejoined.
    assert_eq!(Env::expand("JAVA_OPTS=-Xmx2g -Xms512m").unwrap(), "JAVA_OPTS=-Xmx2g -Xms512m");
  }

  #[test]
  fn expand_returns_zero_field_input_unchanged() {
    assert_eq!(Env::expand("$FIM_TEST_EXPAND_DEFINITELY_UNSET").unwrap(), "$FIM_TEST_EXPAND_DEFINITELY_UNSET");
  }

  #[test]
  fn expand_labels_a_misplaced_metachar() {
    // musl — the shipped binaries' libc and the unit tier's environment —
    // parses through /bin/sh and reports the unquoted `|` as WRDE_SYNTAX
    // (glibc pre-scans metachars to WRDE_BADCHAR instead).
    let err = Env::expand("a|b").unwrap_err();
    assert_eq!(err.to_string(), "WRDE_SYNTAX");
  }
}
