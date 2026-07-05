#!/bin/python3

import unittest
from .common import OptionsTestBase
from cli.test_runner import run_cmd

class TestFimOptionsDel(OptionsTestBase):

  def test_del(self):
    """Test del command"""
    # Set both options
    run_cmd(self.file_image, "fim-options", "set", "casefold", "notify")
    # Delete one
    out, err, code = run_cmd(self.file_image, "fim-options", "del", "notify")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold")
    # Delete the other
    out, err, code = run_cmd(self.file_image, "fim-options", "del", "casefold")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "")
    # Invalid option
    out, err, code = run_cmd(self.file_image, "fim-options", "del", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid option", err)
    self.assertEqual(code, 125)
    # Mixed valid + invalid
    out, err, code = run_cmd(self.file_image, "fim-options", "del", "casefold", "world")
    self.assertEqual(out, "")
    self.assertIn("Invalid option", err)
    self.assertEqual(code, 125)
