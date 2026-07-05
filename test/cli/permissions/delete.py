#!/bin/python3

import unittest
from .common import PermsTestBase
from cli.test_runner import run_cmd

class TestFimPermsDel(PermsTestBase):
  """
  Test suite for fim-perms del command:
  - Delete individual permissions
  - Delete multiple permissions
  - Validate deletion arguments
  """

  # ===========================================================================
  # fim-perms del Tests
  # ===========================================================================

  def test_del(self):
    """Test del command with various inputs"""
    # Missing permission
    out, err, code = run_cmd(self.file_image, "fim-perms", "del")
    self.assertIn("No arguments for 'del' command", err)
    self.assertEqual(out, "")
    self.assertEqual(code, 125)
    # Invalid permission
    out, err, code = run_cmd(self.file_image, "fim-perms", "del", "hello")
    self.assertIn("Invalid permission", err)
    self.assertEqual(out, "")
    self.assertEqual(code, 125)
    # Invalid permission mixed with valid permission
    out, err, code = run_cmd(self.file_image, "fim-perms", "del", "home", "hello")
    self.assertIn("Invalid permission", err)
    self.assertEqual(out, "")
    self.assertEqual(code, 125)
    # Trying to del 'none' permission
    out, err, code = run_cmd(self.file_image, "fim-perms", "del", "none")
    self.assertIn("Invalid permission 'NONE'", err)
    self.assertEqual(out, "")
    self.assertEqual(code, 125)

  def test_del_all_revokes_everything(self):
    """del all disables every permission, in the verb's direction"""
    run_cmd(self.file_image, "fim-perms", "set", "all")
    out, _, _ = run_cmd(self.file_image, "fim-perms", "list")
    self.assertNotEqual(out, "", "set all should grant permissions")
    # del all clears them, rather than re-granting everything.
    out, err, code = run_cmd(self.file_image, "fim-perms", "del", "all")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-perms", "list")
    self.assertEqual(out, "")
    self.assertEqual(code, 0)
