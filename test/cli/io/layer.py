#!/bin/python3
"""Exact I/O tests for fim-layer (stdout / stderr / exit code).

fim-layer overlay save requires a sandbox + filesystem layer materialization
and is covered by the existing test/cli/layer/* suite. fim-layer stack add
requires a real DwarFS layer file. These tests cover the in-process surface:
stack list (pure read) and the parser error paths.
"""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_parser_error


class TestIoFimLayer(TestBase):
  """Per-spec exact I/O for fim-layer (stack list + parser errors)."""

  # ----------------------------------------------------------- stack list

  def test_stack_list_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "stack", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_stack_list_empty_format_json(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-layer", "stack", "list", "--format=json"
    )
    self.assertEqual(out, '[]\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer")
    assert_parser_error(self, out, err, code,
      "Missing sub-resource for 'fim-layer' (overlay,stack,mount)")

  def test_invalid_sub_resource(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "garbage")
    assert_parser_error(self, out, err, code, "Invalid fim-layer sub-resource")

  def test_overlay_no_verb(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "overlay")
    assert_parser_error(self, out, err, code,
      "Missing verb for 'fim-layer overlay' (save)")

  def test_overlay_invalid_verb(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "overlay", "garbage")
    assert_parser_error(self, out, err, code, "Invalid fim-layer overlay verb")

  def test_stack_no_verb(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "stack")
    assert_parser_error(self, out, err, code,
      "Missing verb for 'fim-layer stack' (add,list)")

  def test_stack_invalid_verb(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "stack", "garbage")
    assert_parser_error(self, out, err, code, "Invalid fim-layer stack verb")

  def test_stack_add_no_path(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "stack", "add")
    assert_parser_error(self, out, err, code,
      "Expected exactly one path for 'fim-layer stack add' (/path/to/file.layer)")

  def test_stack_add_relative_mount_rejected(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-layer", "stack", "add", "--mount=opt/game", "x.layer"
    )
    assert_parser_error(self, out, err, code,
      "Mountpoint must be an absolute path, got 'opt/game'")

  def test_stack_list_trailing_args(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-layer", "stack", "list", "garbage"
    )
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-layer stack list: ['garbage',]")

  # ------------------------------------------------------------ mount verbs

  def test_mount_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "mount", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_mount_empty_format_json(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-layer", "mount", "list", "--format=json"
    )
    self.assertEqual(out, '[]\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_mount_no_verb(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "mount")
    assert_parser_error(self, out, err, code,
      "Missing verb for 'fim-layer mount' (set,del,list,clear)")

  def test_mount_invalid_verb(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer", "mount", "garbage")
    assert_parser_error(self, out, err, code, "Invalid fim-layer mount verb")

  def test_mount_set_relative_rejected(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-layer", "mount", "set", "0", "opt/game"
    )
    assert_parser_error(self, out, err, code,
      "Mountpoint must be an absolute path, got 'opt/game'")
