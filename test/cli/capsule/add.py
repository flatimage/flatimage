#!/bin/python3

import unittest
from .common import CapsuleTestBase
from cli.test_runner import run_cmd

class TestFimCapsuleAdd(CapsuleTestBase):
  """
  Test suite for fim-capsule add command:
  - Add individual capsules
  - Handle 'all' capsule
  - Validate capsule names
  """

  def test_add(self):
    """Test add command with various inputs"""
    # Empty initial state
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Missing capsule
    out, err, code = run_cmd(self.file_image, "fim-capsule", "add")
    self.assertEqual(out, "")
    self.assertIn("No arguments for 'add' command", err)
    self.assertEqual(code, 125)
    # Invalid capsule
    out, err, code = run_cmd(self.file_image, "fim-capsule", "add", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid capsule", err)
    self.assertEqual(code, 125)
    # Invalid mixed with valid
    out, err, code = run_cmd(self.file_image, "fim-capsule", "add", "gpu", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid capsule", err)
    self.assertEqual(code, 125)
    # 'none' rejected
    out, err, code = run_cmd(self.file_image, "fim-capsule", "add", "none")
    self.assertEqual(out, "")
    self.assertIn("'none' is not a valid item", err)
    self.assertEqual(code, 125)
    # Single capsule
    out, err, code = run_cmd(self.file_image, "fim-capsule", "add", "gpu")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "capsule.list.0=gpu")
    # Add all + others rejected
    out, err, code = run_cmd(self.file_image, "fim-capsule", "add", "all", "gpu")
    self.assertEqual(out, "")
    self.assertIn("Capsule 'all' should not be used with others", err)
    self.assertEqual(code, 125)
    # Add all (enables every capsule; list is lex-sorted: audio, gpu)
    out, err, code = run_cmd(self.file_image, "fim-capsule", "clear")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-capsule", "add", "all")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-capsule", "list")
    self.assertEqual(out, "capsule.list.0=audio\ncapsule.list.1=gpu")
