#!/bin/python3
"""Exact I/O tests for fim-remote (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error


class TestIoFimRemote(TestBase):
  """Per-spec exact I/O for fim-remote (set / show / clear).

  setUp clears the build-time-set URL so every test starts from a deterministic
  empty state.
  """

  def setUp(self):
    super().setUp()
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "clear")
    assert_silent_success(self, out, err, code)

  # ----------------------------------------------------------- show

  def test_show_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "show")
    self.assertEqual(out, "remote=\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_empty_format_plain(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "show", "--format=plain")
    self.assertEqual(out, "remote=\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_empty_format_json(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "show", "--format=json")
    self.assertEqual(out, '{\n  "remote": ""\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- set

  def test_set_silent(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "set", "https://example.com/r.tar.gz")
    assert_silent_success(self, out, err, code)

  def test_show_after_set(self):
    run_cmd_raw(self.file_image, "fim-remote", "set", "https://example.com/r.tar.gz")
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "show")
    self.assertEqual(out, "remote=https://example.com/r.tar.gz\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_after_set_json(self):
    run_cmd_raw(self.file_image, "fim-remote", "set", "https://example.com/r.tar.gz")
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "show", "--format=json")
    self.assertEqual(out, '{\n  "remote": "https://example.com/r.tar.gz"\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- clear

  def test_clear_silent(self):
    run_cmd_raw(self.file_image, "fim-remote", "set", "https://example.com/r.tar.gz")
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "clear")
    assert_silent_success(self, out, err, code)

  def test_show_after_clear(self):
    run_cmd_raw(self.file_image, "fim-remote", "set", "https://example.com/r.tar.gz")
    run_cmd_raw(self.file_image, "fim-remote", "clear")
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "show")
    self.assertEqual(out, "remote=\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-remote")
    assert_parser_error(self, out, err, code,
      "Missing op for 'fim-remote' (<set|show|clear>)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "garbage")
    assert_parser_error(self, out, err, code, "Invalid remote operation")

  def test_set_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "set")
    assert_parser_error(self, out, err, code, "Missing URL for 'set' operation")

  def test_show_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-remote", "show", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-remote show: ['garbage',]")
