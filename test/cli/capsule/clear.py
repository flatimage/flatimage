#!/bin/python3

import unittest
from .common import CapsuleTestBase
from cli.test_runner import run_cmd

class TestFimCapsuleClear(CapsuleTestBase):

  def test_clear(self):
    """Test clear command"""
    run_cmd(self.file_image, "fim-capsule", "add", "gpu")
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "capsule.list.0=gpu")
    # Clear
    out, err, code = run_cmd(self.file_image, "fim-capsule", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "")
    # Trailing arguments
    out, err, code = run_cmd(self.file_image, "fim-capsule", "clear", "foo")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-capsule: ['foo',]", err)
    self.assertEqual(code, 125)
