#!/bin/python3

import unittest
from .common import OptionsTestBase
from cli.test_runner import run_cmd

class TestFimOptionsSet(OptionsTestBase):

  def test_set(self):
    """Test set command (replace semantics)"""
    # Initial set
    run_cmd(self.file_image, "fim-options", "set", "casefold", "notify")
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold\noptions.list.1=notify")
    # Replace
    out, err, code = run_cmd(self.file_image, "fim-options", "set", "casefold")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold")
    # Set all
    out, err, code = run_cmd(self.file_image, "fim-options", "set", "all")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold\noptions.list.1=notify")
    # Invalid option
    out, err, code = run_cmd(self.file_image, "fim-options", "set", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid option", err)
    self.assertEqual(code, 125)
    # Mixed valid + invalid
    out, err, code = run_cmd(self.file_image, "fim-options", "set", "casefold", "world")
    self.assertEqual(out, "")
    self.assertIn("Invalid option", err)
    self.assertEqual(code, 125)
