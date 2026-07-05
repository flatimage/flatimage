#!/bin/python3

import unittest
from .common import OptionsTestBase
from cli.test_runner import run_cmd

class TestFimOptionsClear(OptionsTestBase):

  def test_clear(self):
    """Test clear command"""
    run_cmd(self.file_image, "fim-options", "add", "casefold", "notify")
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold\noptions.list.1=notify")
    # Clear
    out, err, code = run_cmd(self.file_image, "fim-options", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "")
    # Trailing arguments
    out, err, code = run_cmd(self.file_image, "fim-options", "clear", "foo")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-options: ['foo',]", err)
    self.assertEqual(code, 125)
