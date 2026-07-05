#!/bin/python3

import unittest
from .common import PermsTestBase
from cli.test_runner import run_cmd

class TestFimPermsSet(PermsTestBase):
  """
  Test suite for fim-perms set command:
  - Set permissions (replacing existing)
  - Handle 'all' permission
  - Validate set command arguments
  """

  # ===========================================================================
  # fim-perms set Tests
  # ===========================================================================

  def test_set_permissions(self):
    """Test set command replaces existing permissions"""
    run_cmd(self.file_image, "fim-perms", "add", "audio", "wayland", "xorg")
    run_cmd(self.file_image, "fim-perms", "set", "input", "gpu")
    out, err, code = run_cmd(self.file_image, "fim-perms", "list")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    lines = out.strip().splitlines()
    self.assertIn("input", out)
    self.assertIn("gpu", out)
    self.assertGreaterEqual(len(lines), 2)

  def test_set(self):
    """Test set command with various inputs"""
    # Missing permission
    out, err, code = run_cmd(self.file_image, "fim-perms", "set")
    self.assertEqual(out, "")
    self.assertIn("No arguments for 'set' command", err)
    self.assertEqual(code, 125)
    # Invalid permission
    out, err, code = run_cmd(self.file_image, "fim-perms", "set", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid permission", err)
    self.assertEqual(code, 125)
    # Invalid permission mixed with valid permission
    out, err, code = run_cmd(self.file_image, "fim-perms", "set", "home", "hello")
    self.assertEqual(out, "")
    self.assertIn("Invalid permission", err)
    self.assertEqual(code, 125)
    # Trying to set 'none' permission
    out, err, code = run_cmd(self.file_image, "fim-perms", "set", "none")
    self.assertEqual(out, "")
    self.assertIn("Invalid permission 'NONE'", err)
    self.assertEqual(code, 125)
    # Argument set
    out, err, code = run_cmd(self.file_image, "fim-perms", "set", "home", "xorg", "wayland", "network")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-perms", "list")
    self.assertEqual("perms.list.0=home\nperms.list.1=network\nperms.list.2=wayland\nperms.list.3=xorg", out)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Argument re-set
    out, err, code = run_cmd(self.file_image, "fim-perms", "set", "dbus_system", "dbus_user")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-perms", "list")
    self.assertEqual("perms.list.0=dbus_system\nperms.list.1=dbus_user", out)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Set all + others
    out, err, code = run_cmd(self.file_image, "fim-perms", "set", "all", "home")
    self.assertEqual(out, "")
    self.assertIn("Permission 'all' should not be used with others", err)
    self.assertEqual(code, 125)
    # Set all
    out, err, code = run_cmd(self.file_image, "fim-perms", "set", "all")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-perms", "list")
    self.assertEqual(
      "perms.list.0=audio\nperms.list.1=dbus_system\nperms.list.2=dbus_user\nperms.list.3=dev\n"
      "perms.list.4=gpu\nperms.list.5=home\nperms.list.6=input\nperms.list.7=media\nperms.list.8=network\n"
      "perms.list.9=optical\nperms.list.10=shm\nperms.list.11=udev\nperms.list.12=usb\nperms.list.13=wayland\nperms.list.14=xorg"
      , out
    )
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-perms", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-perms", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
