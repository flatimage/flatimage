//! Blocking HTTP downloads over ureq (rustls with bundled Mozilla roots, so
//! no host CA store is required). One entry point: [`Http::download`] GETs a
//! URL into a destination file with explicit timeouts, a hard body-size cap,
//! and a bounded retry policy that re-attempts only transient failures —
//! every other error surfaces immediately.

use anyhow::{Context, Result};
use std::path::Path;
use std::time::Duration;

/// Total tries per download, the first one included.
const DOWNLOAD_ATTEMPTS: u32 = 3;

/// Base delay before a retry; the wait after attempt N is
/// `RETRY_DELAY * 2^(N-1)`, i.e. 1s then 2s.
const RETRY_DELAY: Duration = Duration::from_secs(1);

/// Hard cap on the response body; a larger body is an error, never a
/// truncation.
const DOWNLOAD_LIMIT: u64 = 64 * 1024 * 1024;

/// Time allowed for the DNS/TCP/TLS connect phase of one attempt.
const TIMEOUT_CONNECT: Duration = Duration::from_secs(10);

/// Time allowed for one whole attempt, body transfer included.
const TIMEOUT_GLOBAL: Duration = Duration::from_secs(60);

/// The blocking download client.
pub struct Http;

impl Http {
  /// GET `url` into `path_file_dest`. Transient failures (see [`is_transient`])
  /// are retried up to [`DOWNLOAD_ATTEMPTS`] total tries with exponential
  /// backoff; anything else fails on the spot. The destination file is
  /// truncated at the start of every attempt, so a partial body from a failed
  /// try can never survive into a successful result.
  pub fn download(url: &str, path_file_dest: &Path) -> Result<()> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
      .timeout_connect(Some(TIMEOUT_CONNECT))
      .timeout_global(Some(TIMEOUT_GLOBAL))
      .build()
      .into();
    let mut attempt = 1;
    loop {
      match download_once(&agent, url, path_file_dest) {
        Ok(()) => return Ok(()),
        Err(error) if attempt < DOWNLOAD_ATTEMPTS && is_transient(&error) => {
          log::warn!("Attempt {attempt}/{DOWNLOAD_ATTEMPTS} for '{url}' failed: {error:#}");
          std::thread::sleep(RETRY_DELAY * 2u32.pow(attempt - 1));
          attempt += 1;
        }
        Err(error) => return Err(error.context(format!("GET '{url}' failed after {attempt} attempt(s)"))),
      }
    }
  }
}

/// One GET attempt: a non-2xx status, a body over [`DOWNLOAD_LIMIT`], and
/// every transport error are hard errors.
fn download_once(agent: &ureq::Agent, url: &str, path_file_dest: &Path) -> Result<()> {
  let mut response = agent.get(url).call().context("Request failed")?;
  let mut reader = response.body_mut().with_config().limit(DOWNLOAD_LIMIT).reader();
  let mut file = std::fs::File::create(path_file_dest)
    .with_context(|| format!("Could not create '{}'", path_file_dest.display()))?;
  std::io::copy(&mut reader, &mut file).context("Could not write response body")?;
  Ok(())
}

/// Whether a failed attempt is worth retrying. Strict whitelist: connect
/// failures, timeouts, transport-level I/O errors, and HTTP 429/5xx. Every
/// other cause — remaining 4xx statuses, TLS/trust failures, bad URLs, a
/// body over the cap, local destination-file I/O — is deterministic and
/// fails immediately.
fn is_transient(error: &anyhow::Error) -> bool {
  // The body-read leg wraps ureq errors inside `std::io::Error`; walking
  // the source chain finds the underlying `ureq::Error` in both the call
  // and the copy legs. An error with no ureq cause (e.g. creating or
  // writing the destination file) is local and never retried.
  for cause in error.chain() {
    if let Some(error_ureq) = cause.downcast_ref::<ureq::Error>() {
      return match error_ureq {
        ureq::Error::ConnectionFailed | ureq::Error::Timeout(_) | ureq::Error::Io(_) => true,
        ureq::Error::StatusCode(code) => *code == 429 || (500..=599).contains(code),
        _ => false,
      };
    }
  }
  false
}

#[cfg(test)]
mod tests {
  use super::*;
  use anyhow::anyhow;

  #[test]
  fn server_errors_and_too_many_requests_are_transient() {
    for code in [429u16, 500, 502, 503, 599] {
      let error = anyhow::Error::from(ureq::Error::StatusCode(code));
      assert!(is_transient(&error), "status {code} must be retryable");
    }
  }

  #[test]
  fn client_errors_are_not_transient() {
    for code in [400u16, 403, 404, 410] {
      let error = anyhow::Error::from(ureq::Error::StatusCode(code));
      assert!(!is_transient(&error), "status {code} must fail immediately");
    }
  }

  #[test]
  fn classification_sees_through_context_and_io_wrapping() {
    // The copy leg surfaces ureq errors wrapped in `std::io::Error`, then
    // `download_once` adds an anyhow context layer on top.
    let inner = std::io::Error::other(ureq::Error::StatusCode(503));
    let error = anyhow::Error::from(inner).context("Could not write response body");
    assert!(is_transient(&error));
  }

  #[test]
  fn local_errors_without_a_ureq_cause_are_not_transient() {
    let error = anyhow!("Could not create '/nonexistent/dir/file'");
    assert!(!is_transient(&error));
    let io = anyhow::Error::from(std::io::Error::other("disk full"));
    assert!(!is_transient(&io));
  }

  #[test]
  fn body_over_the_cap_is_not_transient() {
    let error = anyhow::Error::from(ureq::Error::BodyExceedsLimit(DOWNLOAD_LIMIT));
    assert!(!is_transient(&error));
  }
}
