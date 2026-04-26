#!/bin/python3

import unittest
from pathlib import Path
from .common import BindTestBase
from cli.test_runner import run_cmd
from cli.test_helpers import init_debian

class TestFimBindAdd(BindTestBase):

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)
  """
  Test suite for fim-bind add command:
  - Add read-only bindings
  - Add read-write bindings
  - Add device bindings
  - Add multiple bindings in a single call (variadic)
  - Validate add command arguments and token shape
  """

  # ===========================================================================
  # fim-bind add Tests
  # ===========================================================================

  def test_add_binding(self):
    """Test adding a single read-only file binding"""
    # Add binding and read file contents
    test_file: Path = self.create_tmp("output")
    out, err, code = run_cmd(self.file_image, "fim-bind", "add", f"{test_file}:/host/test_file:ro")
    self.assertIn("Binding index is '0'", out)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    test_file.write_text("binding to inside the container")
    out, err, code = run_cmd(self.file_image, "fim-exec", "cat", "/host/test_file")
    self.assertIn("binding to inside the container", out)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_add_variadic(self):
    """Test adding multiple bindings in one call"""
    test_file_1: Path = self.create_tmp("a")
    test_file_2: Path = self.create_tmp("b")
    test_file_1.write_text("content-a")
    test_file_2.write_text("content-b")
    out, err, code = run_cmd(self.file_image, "fim-bind", "add",
      f"{test_file_1}:/host/a:ro",
      f"{test_file_2}:/host/b:ro")
    self.assertIn("Binding index is '0'", out)
    self.assertIn("Binding index is '1'", out)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_add_negative_cases(self):
    """Test add command CLI argument validation"""
    test_file: Path = self.create_tmp("output")
    # No arguments
    out, err, code = run_cmd(self.file_image, "fim-bind", "add")
    self.assertEqual(out, "")
    self.assertIn("'add' requires at least one binding", err)
    self.assertEqual(code, 125)
    # Token with no colons
    out, err, code = run_cmd(self.file_image, "fim-bind", "add", "ro")
    self.assertEqual(out, "")
    self.assertIn("Invalid binding 'ro'", err)
    self.assertEqual(code, 125)
    # Token with only one colon
    out, err, code = run_cmd(self.file_image, "fim-bind", "add", "/a:/b")
    self.assertEqual(out, "")
    self.assertIn("Invalid binding '/a:/b'", err)
    self.assertEqual(code, 125)
    # Token with too many colons
    out, err, code = run_cmd(self.file_image, "fim-bind", "add", "/a:/b:/c:ro")
    self.assertEqual(out, "")
    self.assertIn("Invalid binding '/a:/b:/c:ro'", err)
    self.assertEqual(code, 125)
    # Empty src
    out, err, code = run_cmd(self.file_image, "fim-bind", "add", ":/dst:ro")
    self.assertEqual(out, "")
    self.assertIn("Invalid binding ':/dst:ro'", err)
    self.assertEqual(code, 125)
    # Empty dst
    out, err, code = run_cmd(self.file_image, "fim-bind", "add", "/src::ro")
    self.assertEqual(out, "")
    self.assertIn("Invalid binding '/src::ro'", err)
    self.assertEqual(code, 125)
    # Empty mode
    out, err, code = run_cmd(self.file_image, "fim-bind", "add", "/src:/dst:")
    self.assertEqual(out, "")
    self.assertIn("Invalid binding '/src:/dst:'", err)
    self.assertEqual(code, 125)
    # Invalid mode
    out, err, code = run_cmd(self.file_image, "fim-bind", "add", f"{test_file}:/host/dst:foo")
    self.assertEqual(out, "")
    self.assertIn("Invalid bind type", err)
    self.assertEqual(code, 125)

  def test_change_file_contents(self):
    """Test modifying bound files (read-write binding)"""
    test_file: Path = self.create_tmp("output")
    test_file.write_text("written by the host")
    # Bind
    run_cmd(self.file_image, "fim-bind", "add", f"{test_file}:/host/output:rw")
    # Original content
    out, err, code = run_cmd(self.file_image, "fim-exec", "cat", "/host/output")
    self.assertEqual(out, "written by the host")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Writeable file
    run_cmd(self.file_image, "fim-exec", "sh", "-c", "echo 'written by the container' > /host/output")
    out, err, code = run_cmd(self.file_image, "fim-exec", "cat", "/host/output")
    self.assertEqual(out, "written by the container")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_readonly_file(self):
    """Test read-only binding prevents writes"""
    test_file: Path = self.create_tmp("output")
    test_file.write_text("unchanged")
    run_cmd(self.file_image, "fim-bind", "del", "0")
    run_cmd(self.file_image, "fim-bind", "add", f"{test_file}:/host/output:ro")
    run_cmd(self.file_image, "fim-exec", "sh", "-c", "echo 'written by the container' > /host/output")
    out, err, code = run_cmd(self.file_image, "fim-exec", "cat", "/host/output")
    self.assertEqual(out.strip(), "unchanged")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
