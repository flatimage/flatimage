#!/bin/python3

import unittest
from .common import OptionsTestBase
from cli.test_runner import run_cmd

class TestFimOptionsAdd(OptionsTestBase):
  """
  Test suite for fim-options add command:
  - Add individual options
  - Add multiple options
  - Handle 'all' option
  - Validate option names
  """

  def test_add(self):
    """Test add command with various inputs"""
    # Empty initial state
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Missing option
    out, err, code = run_cmd(self.file_image, "fim-options", "add")
    self.assertEqual(out, "")
    self.assertIn("No arguments for 'add' command", err)
    self.assertEqual(code, 125)
    # Invalid option
    out, err, code = run_cmd(self.file_image, "fim-options", "add", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid option", err)
    self.assertEqual(code, 125)
    # Invalid mixed with valid
    out, err, code = run_cmd(self.file_image, "fim-options", "add", "casefold", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid option", err)
    self.assertEqual(code, 125)
    # 'none' rejected
    out, err, code = run_cmd(self.file_image, "fim-options", "add", "none")
    self.assertEqual(out, "")
    self.assertIn("'none' is not a valid item", err)
    self.assertEqual(code, 125)
    # Single option
    out, err, code = run_cmd(self.file_image, "fim-options", "add", "casefold")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold")
    # Add another
    out, err, code = run_cmd(self.file_image, "fim-options", "add", "notify")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold\noptions.list.1=notify")
    # Add all + others rejected
    out, err, code = run_cmd(self.file_image, "fim-options", "add", "all", "casefold")
    self.assertEqual(out, "")
    self.assertIn("Option 'all' should not be used with others", err)
    self.assertEqual(code, 125)
    # Add all
    out, err, code = run_cmd(self.file_image, "fim-options", "clear")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-options", "add", "all")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold\noptions.list.1=notify")

  def test_add_multiple(self):
    """Test adding multiple options at once"""
    run_cmd(self.file_image, "fim-options", "add", "casefold", "notify")
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold\noptions.list.1=notify")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
