#!/bin/python3

import json
from pathlib import Path
from .common import BindTestBase
from cli.test_runner import run_cmd

class TestFimBindClear(BindTestBase):
  """
  Test suite for fim-bind clear command:
  - Clear with empty list (no-op, no error)
  - Clear after adds (list becomes empty)
  - Validate trailing-args rejection
  """

  # ===========================================================================
  # fim-bind clear Tests
  # ===========================================================================

  def test_clear_empty(self):
    """Clear with no existing bindings should succeed"""
    out, err, code = run_cmd(self.file_image, "fim-bind", "clear")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-bind", "list")
    self.assertEqual(out, '')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_clear_after_adds(self):
    """Clear should remove every binding"""
    test_file_1: Path = self.create_tmp("a")
    test_file_2: Path = self.create_tmp("b")
    run_cmd(self.file_image, "fim-bind", "add", f"{test_file_1}:/host/a:ro")
    run_cmd(self.file_image, "fim-bind", "add", f"{test_file_2}:/host/b:rw")
    out, err, code = run_cmd(self.file_image, "fim-bind", "list", "--format=json")
    parsed = json.loads(out)["bind"]
    self.assertEqual(len(parsed), 2)
    # Clear
    out, err, code = run_cmd(self.file_image, "fim-bind", "clear")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # List should be empty
    out, err, code = run_cmd(self.file_image, "fim-bind", "list")
    self.assertEqual(out, '')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_clear_trailing_args(self):
    """Clear must reject trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-bind", "clear", "foo")
    self.assertEqual(out, "")
    self.assertIn("'clear' command takes no arguments", err)
    self.assertEqual(code, 125)
