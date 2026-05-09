#!/bin/python3

import unittest
from .common import CapsuleTestBase
from cli.test_runner import run_cmd

class TestFimCapsuleDel(CapsuleTestBase):

  def test_del(self):
    """Test del command"""
    # Set capsule
    run_cmd(self.file_image, "fim-capsule", "set", "gpu")
    # Delete it
    out, err, code = run_cmd(self.file_image, "fim-capsule", "del", "gpu")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "")
    # Invalid capsule
    out, err, code = run_cmd(self.file_image, "fim-capsule", "del", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid capsule", err)
    self.assertEqual(code, 125)
    # Mixed valid + invalid
    out, err, code = run_cmd(self.file_image, "fim-capsule", "del", "gpu", "world")
    self.assertEqual(out, "")
    self.assertIn("Invalid capsule", err)
    self.assertEqual(code, 125)
