#!/bin/python3
"""Exact I/O tests for fim-exec (stdout / stderr / exit code).

fim-exec is a process launcher — its output IS the child process's output.
Happy-path testing requires a configured root + sandbox and is covered by
test/cli/execute/. These tests cover only the no-root path and parser error
paths.
"""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_parser_error


# Verbatim text printed by executor.hpp:79-90 when no root is configured.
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


class TestIoFimExec(TestBase):
  """Per-spec exact I/O for fim-exec (no-root paths only)."""

  # ----------------------------------------------------------- no-root

  def test_exec_no_root(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-exec", "bash")
    self.assertEqual(out, "")
    self.assertEqual(err, NO_ROOT_STDERR)
    self.assertEqual(code, 1)

  def test_exec_with_args_no_root(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-exec", "bash", "-c", "echo hi"
    )
    self.assertEqual(out, "")
    self.assertEqual(err, NO_ROOT_STDERR)
    self.assertEqual(code, 1)

  # ----------------------------------------------------------- error paths

  def test_no_program(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-exec")
    assert_parser_error(self, out, err, code,
      "Incorrect number of arguments for fim-exec")

  def test_invalid_uid(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-exec", "--uid=garbage", "bash")
    assert_parser_error(self, out, err, code, "Invalid UID value")

  def test_invalid_gid(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-exec", "--gid=garbage", "bash")
    assert_parser_error(self, out, err, code, "Invalid GID value")
