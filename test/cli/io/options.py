#!/bin/python3
"""Exact I/O tests for fim-options (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error


class TestIoFimOptions(TestBase):
  """Per-spec exact I/O for fim-options (add / del / set / list / clear)."""

  # ----------------------------------------------------------- list

  def test_list_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_empty_format_json(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "list", "--format=json")
    self.assertEqual(out, '{\n  "options": []\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- add

  def test_add_silent_single(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "add", "casefold")
    assert_silent_success(self, out, err, code)

  def test_add_silent_multi(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "add", "casefold", "notify")
    assert_silent_success(self, out, err, code)

  def test_list_after_add_single(self):
    run_cmd_raw(self.file_image, "fim-options", "add", "casefold")
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.0=casefold\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_multi(self):
    run_cmd_raw(self.file_image, "fim-options", "add", "casefold", "notify")
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.0=casefold\noptions.1=notify\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_format_json(self):
    run_cmd_raw(self.file_image, "fim-options", "add", "casefold", "notify")
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "list", "--format=json")
    self.assertEqual(out, '{\n  "options": [\n    "casefold",\n    "notify"\n  ]\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- set

  def test_set_silent(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "set", "notify")
    assert_silent_success(self, out, err, code)

  def test_set_replaces(self):
    run_cmd_raw(self.file_image, "fim-options", "add", "casefold", "notify")
    run_cmd_raw(self.file_image, "fim-options", "set", "casefold")
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.0=casefold\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- del

  def test_del_silent(self):
    run_cmd_raw(self.file_image, "fim-options", "add", "casefold", "notify")
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "del", "notify")
    assert_silent_success(self, out, err, code)

  def test_list_after_del(self):
    run_cmd_raw(self.file_image, "fim-options", "add", "casefold", "notify")
    run_cmd_raw(self.file_image, "fim-options", "del", "casefold")
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.0=notify\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- clear

  def test_clear_silent(self):
    run_cmd_raw(self.file_image, "fim-options", "add", "casefold")
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "clear")
    assert_silent_success(self, out, err, code)

  def test_list_after_clear(self):
    run_cmd_raw(self.file_image, "fim-options", "add", "casefold", "notify")
    run_cmd_raw(self.file_image, "fim-options", "clear")
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options")
    assert_parser_error(self, out, err, code,
      "Missing op for fim-options (add,del,list,set,clear)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "garbage")
    assert_parser_error(self, out, err, code, "Invalid options operation")

  def test_add_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "add")
    assert_parser_error(self, out, err, code, "No arguments for 'add' command")

  def test_add_invalid(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "add", "garbage")
    assert_parser_error(self, out, err, code, "Invalid option")

  def test_list_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-options", "list", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-options list: ['garbage',]")
