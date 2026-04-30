#!/bin/python3

import json
from pathlib import Path
from .common import BindTestBase
from cli.test_runner import run_cmd

class TestFimBindSet(BindTestBase):
  """
  Test suite for fim-bind set command:
  - Replace existing list with one or more new bindings
  - Reject zero-token invocation
  - Reject malformed binding tokens
  """

  # ===========================================================================
  # fim-bind set Tests
  # ===========================================================================

  def test_set_single(self):
    """Set with a single binding replaces the existing list"""
    test_file_1: Path = self.create_tmp("a")
    test_file_2: Path = self.create_tmp("b")
    # Pre-populate with two bindings
    run_cmd(self.file_image, "fim-bind", "add", f"{test_file_1}:/host/a:ro")
    run_cmd(self.file_image, "fim-bind", "add", f"{test_file_2}:/host/b:rw")
    # Replace with one
    out, err, code = run_cmd(self.file_image, "fim-bind", "set", f"{test_file_1}:/host/c:ro")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-bind", "list", "--format=json")
    parsed = json.loads(out)["bind"]
    self.assertEqual(len(parsed), 1)
    self.assertEqual(parsed[0]["dst"], "/host/c")
    self.assertEqual(parsed[0]["type"], "ro")

  def test_set_multiple(self):
    """Set with multiple bindings replaces the existing list"""
    test_file_1: Path = self.create_tmp("a")
    test_file_2: Path = self.create_tmp("b")
    # Pre-populate
    run_cmd(self.file_image, "fim-bind", "add", f"{test_file_1}:/host/old:ro")
    # Replace
    out, err, code = run_cmd(self.file_image, "fim-bind", "set",
      f"{test_file_1}:/host/x:ro",
      f"{test_file_2}:/host/y:rw")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-bind", "list", "--format=json")
    parsed = json.loads(out)["bind"]
    self.assertEqual(len(parsed), 2)
    self.assertEqual(parsed[0]["dst"], "/host/x")
    self.assertEqual(parsed[1]["dst"], "/host/y")

  def test_set_no_args(self):
    """Set without any binding tokens is rejected"""
    out, err, code = run_cmd(self.file_image, "fim-bind", "set")
    self.assertEqual(out, "")
    self.assertIn("'set' requires at least one binding", err)
    self.assertEqual(code, 125)

  def test_set_invalid_token(self):
    """Set with a malformed token is rejected"""
    out, err, code = run_cmd(self.file_image, "fim-bind", "set", "/a:/b")
    self.assertEqual(out, "")
    self.assertIn("Invalid binding '/a:/b'", err)
    self.assertEqual(code, 125)

  def test_set_invalid_mode(self):
    """Set with an invalid mode token is rejected"""
    out, err, code = run_cmd(self.file_image, "fim-bind", "set", "/a:/b:foo")
    self.assertEqual(out, "")
    self.assertIn("Invalid bind type", err)
    self.assertEqual(code, 125)
