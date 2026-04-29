#!/bin/python3
"""Exact I/O tests for fim-unshare (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error


class TestIoFimUnshare(TestBase):
  """Per-spec exact I/O for fim-unshare (add / del / set / list / clear)."""

  # ----------------------------------------------------------- list

  def test_list_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_empty_format_json(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "list", "--format=json")
    self.assertEqual(out, '{\n  "unshare": []\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- add

  def test_add_silent(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "add", "net", "pid")
    assert_silent_success(self, out, err, code)

  def test_list_after_add(self):
    run_cmd_raw(self.file_image, "fim-unshare", "add", "net", "pid")
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "list")
    self.assertEqual(out, "unshare.0=net\nunshare.1=pid\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_format_json(self):
    run_cmd_raw(self.file_image, "fim-unshare", "add", "net", "pid")
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "list", "--format=json")
    self.assertEqual(out, '{\n  "unshare": [\n    "net",\n    "pid"\n  ]\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- set

  def test_set_silent(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "set", "user")
    assert_silent_success(self, out, err, code)

  def test_set_replaces(self):
    run_cmd_raw(self.file_image, "fim-unshare", "add", "net", "pid")
    run_cmd_raw(self.file_image, "fim-unshare", "set", "user")
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "list")
    self.assertEqual(out, "unshare.0=user\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- del

  def test_del_silent(self):
    run_cmd_raw(self.file_image, "fim-unshare", "add", "net", "pid")
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "del", "net")
    assert_silent_success(self, out, err, code)

  def test_list_after_del(self):
    run_cmd_raw(self.file_image, "fim-unshare", "add", "net", "pid", "user")
    run_cmd_raw(self.file_image, "fim-unshare", "del", "pid")
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "list")
    self.assertEqual(out, "unshare.0=net\nunshare.1=user\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- clear

  def test_clear_silent(self):
    run_cmd_raw(self.file_image, "fim-unshare", "add", "net", "pid")
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "clear")
    assert_silent_success(self, out, err, code)

  def test_list_after_clear(self):
    run_cmd_raw(self.file_image, "fim-unshare", "add", "net", "pid")
    run_cmd_raw(self.file_image, "fim-unshare", "clear")
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare")
    assert_parser_error(self, out, err, code,
      "Missing op for fim-unshare (add,clear,del,list,set)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "garbage")
    assert_parser_error(self, out, err, code, "Invalid unshare operation")

  def test_add_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "add")
    assert_parser_error(self, out, err, code, "No arguments for 'add' command")

  def test_add_invalid(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "add", "garbage")
    assert_parser_error(self, out, err, code, "Invalid unshare option")

  def test_list_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-unshare", "list", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-unshare list: ['garbage',]")
