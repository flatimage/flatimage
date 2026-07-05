#!/bin/python3
"""Exact I/O tests for fim-instance (stdout / stderr / exit code).

fim-instance enters the sandbox and so requires a configured root system.
Without a root, the executor short-circuits with a "No root system configured."
multi-line message on stderr and exit code 1.

These tests cover only the no-root path; happy-path testing requires
init_debian / init_alpine helpers (network + sandbox + root install) and lives
in the existing per-verb tests under test/cli/instance/.
"""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_parser_error


# Verbatim text printed by parser/executor.rs when no root is configured.
NO_ROOT_STDERR = (
  "No root system configured.\n"
  "Initialize one with:\n"
  "  fim-root builder --from debian:bookworm install bash\n"
  "  fim-root builder --from alpine:v3.21 install busybox\n"
  "  fim-root builder --from fedora:42 install bash\n"
  "\n"
  "List all supported distributions with: fim-root builder remote list\n"
  "\n"
  "Then manage roots with:\n"
  "  fim-root system list\n"
  "  fim-root system use <name>\n"
)


class TestIoFimInstance(TestBase):
  """Per-spec exact I/O for fim-instance (no-root paths only)."""

  # ----------------------------------------------------------- no-root

  def test_exec_no_root(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-instance", "exec", "echo")
    self.assertEqual(out, "")
    self.assertEqual(err, NO_ROOT_STDERR)
    self.assertEqual(code, 1)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-instance")
    assert_parser_error(self, out, err, code,
      "Missing op for 'fim-instance' (<exec>)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-instance", "garbage")
    assert_parser_error(self, out, err, code, "Invalid instance operation")

  def test_exec_no_cmd(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-instance", "exec")
    assert_parser_error(self, out, err, code,
      "Missing 'cmd' argument for 'fim-instance'")
