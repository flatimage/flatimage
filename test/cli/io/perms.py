#!/bin/python3
"""Exact I/O tests for fim-perms (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error


class TestIoFimPerms(TestBase):
  """Per-spec exact I/O for fim-perms (add / del / set / list / clear)."""

  # ----------------------------------------------------------- list

  def test_list_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_empty_format_plain(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list", "--format=plain")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_empty_format_json(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list", "--format=json")
    self.assertEqual(out, '{\n  "perms": []\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- add

  def test_add_silent_single(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "add", "audio")
    assert_silent_success(self, out, err, code)

  def test_add_silent_multi(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "add", "audio", "gpu", "network")
    assert_silent_success(self, out, err, code)

  def test_list_after_add_single(self):
    run_cmd_raw(self.file_image, "fim-perms", "add", "audio")
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list")
    self.assertEqual(out, "perms.0=audio\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_multi(self):
    run_cmd_raw(self.file_image, "fim-perms", "add", "audio", "gpu", "network")
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list")
    self.assertEqual(out, "perms.0=audio\nperms.1=gpu\nperms.2=network\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_format_json(self):
    run_cmd_raw(self.file_image, "fim-perms", "add", "audio", "gpu")
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list", "--format=json")
    self.assertEqual(out, '{\n  "perms": [\n    "audio",\n    "gpu"\n  ]\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- set

  def test_set_silent(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "set", "wayland")
    assert_silent_success(self, out, err, code)

  def test_set_replaces(self):
    run_cmd_raw(self.file_image, "fim-perms", "add", "audio", "gpu", "network")
    run_cmd_raw(self.file_image, "fim-perms", "set", "wayland")
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list")
    self.assertEqual(out, "perms.0=wayland\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- del

  def test_del_silent(self):
    run_cmd_raw(self.file_image, "fim-perms", "add", "audio", "gpu")
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "del", "audio")
    assert_silent_success(self, out, err, code)

  def test_list_after_del(self):
    run_cmd_raw(self.file_image, "fim-perms", "add", "audio", "gpu", "network")
    run_cmd_raw(self.file_image, "fim-perms", "del", "audio", "network")
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list")
    self.assertEqual(out, "perms.0=gpu\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- clear

  def test_clear_silent(self):
    run_cmd_raw(self.file_image, "fim-perms", "add", "audio", "gpu")
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "clear")
    assert_silent_success(self, out, err, code)

  def test_list_after_clear(self):
    run_cmd_raw(self.file_image, "fim-perms", "add", "audio", "gpu")
    run_cmd_raw(self.file_image, "fim-perms", "clear")
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms")
    assert_parser_error(self, out, err, code,
      "Missing op for fim-perms (add,del,list,set,clear)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "garbage")
    assert_parser_error(self, out, err, code, "Invalid perms operation")

  def test_add_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "add")
    assert_parser_error(self, out, err, code, "No arguments for 'add' command")

  def test_add_invalid_perm(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "add", "garbage")
    assert_parser_error(self, out, err, code, "Invalid permission")

  def test_list_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-perms", "list", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-perms list: ['garbage',]")
