#!/bin/python3

import unittest
from .common import OptionsTestBase
from cli.test_runner import run_cmd

class TestFimOptionsList(OptionsTestBase):

  def test_list(self):
    """Test list command"""
    # Empty initial
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Populated
    run_cmd(self.file_image, "fim-options", "add", "casefold", "notify")
    out, err, code = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "options.list.0=casefold\noptions.list.1=notify")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Trailing arguments
    out, err, code = run_cmd(self.file_image, "fim-options", "list", "foo")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-options list: ['foo',]", err)
    self.assertEqual(code, 125)
