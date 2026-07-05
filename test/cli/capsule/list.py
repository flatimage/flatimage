#!/bin/python3

import unittest
from .common import CapsuleTestBase
from cli.test_runner import run_cmd

class TestFimCapsuleList(CapsuleTestBase):

  def test_list(self):
    """Test list command"""
    # Empty initial
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Populated
    run_cmd(self.file_image, "fim-capsule", "add", "gpu")
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "capsule.list.0=gpu")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Trailing arguments
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list", "foo")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-capsule list: ['foo',]", err)
    self.assertEqual(code, 125)
