#!/bin/python3
"""Exact I/O tests for fim-overlay (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error


class TestIoFimOverlay(TestBase):
  """Per-spec exact I/O for fim-overlay (set / show / clear)."""

  # ----------------------------------------------------------- show

  def test_show_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "show")
    self.assertEqual(out, "overlay=builtin\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_format_plain(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "show", "--format=plain")
    self.assertEqual(out, "overlay=builtin\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_format_json(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "show", "--format=json")
    self.assertEqual(out, '{\n  "overlay": "builtin"\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- set

  def test_set_silent_unionfs(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "set", "unionfs")
    assert_silent_success(self, out, err, code)

  def test_set_silent_overlayfs(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "set", "overlayfs")
    assert_silent_success(self, out, err, code)

  def test_set_silent_builtin(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "set", "builtin")
    assert_silent_success(self, out, err, code)

  def test_show_after_set_unionfs(self):
    run_cmd_raw(self.file_image, "fim-overlay", "set", "unionfs")
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "show")
    self.assertEqual(out, "overlay=unionfs\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_after_set_unionfs_json(self):
    run_cmd_raw(self.file_image, "fim-overlay", "set", "unionfs")
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "show", "--format=json")
    self.assertEqual(out, '{\n  "overlay": "unionfs"\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- clear

  def test_clear_silent(self):
    run_cmd_raw(self.file_image, "fim-overlay", "set", "unionfs")
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "clear")
    assert_silent_success(self, out, err, code)

  def test_show_after_clear(self):
    run_cmd_raw(self.file_image, "fim-overlay", "set", "unionfs")
    run_cmd_raw(self.file_image, "fim-overlay", "clear")
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "show")
    self.assertEqual(out, "overlay=builtin\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay")
    assert_parser_error(self, out, err, code,
      "Missing op for 'fim-overlay' (<clear|set|show>)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "garbage")
    assert_parser_error(self, out, err, code, "Invalid overlay operation")

  def test_set_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "set")
    assert_parser_error(self, out, err, code, "Missing argument for 'set'")

  def test_set_invalid_type(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "set", "garbage")
    assert_parser_error(self, out, err, code, "Invalid overlay type")

  def test_show_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-overlay", "show", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-overlay show: ['garbage',]")
