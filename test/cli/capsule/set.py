#!/bin/python3

import unittest
from .common import CapsuleTestBase
from cli.test_runner import run_cmd

class TestFimCapsuleSet(CapsuleTestBase):

  def test_set(self):
    """Test set command (replace semantics)"""
    # Initial set
    run_cmd(self.file_image, "fim-capsule", "set", "gpu")
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "capsule.list.0=gpu")
    # Replace with the same single value
    out, err, code = run_cmd(self.file_image, "fim-capsule", "set", "gpu")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "capsule.list.0=gpu")
    # Set all (enables every capsule; list is lex-sorted: audio, gpu)
    out, err, code = run_cmd(self.file_image, "fim-capsule", "set", "all")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "capsule.list.0=audio\ncapsule.list.1=gpu")
    # Invalid capsule
    out, err, code = run_cmd(self.file_image, "fim-capsule", "set", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid capsule", err)
    self.assertEqual(code, 125)
    # Mixed valid + invalid
    out, err, code = run_cmd(self.file_image, "fim-capsule", "set", "gpu", "world")
    self.assertEqual(out, "")
    self.assertIn("Invalid capsule", err)
    self.assertEqual(code, 125)
