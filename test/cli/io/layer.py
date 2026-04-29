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
    self.assertEqual(out, '{\n  "layer": {\n    "stack": []\n  }\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-layer")
    assert_parser_error(self, out, err, code,
      "Missing sub-resource for 'fim-layer' (overlay,stack)")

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
      "Missing path for 'stack add' (/path/to/file.layer)")

  def test_stack_list_trailing_args(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-layer", "stack", "list", "garbage"
    )
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-layer stack list: ['garbage',]")
