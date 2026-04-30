#!/bin/python3

from cli.root.common import RootTestBase
from cli.test_runner import run_cmd


class TestFimRootRemoteList(RootTestBase):
  """Test fim-root remote list command (passthrough to package resolver)"""

  def test_remote_list_succeeds(self):
    """Test that remote list runs and prints known distro prefixes"""
    out, err, code = run_cmd(self.file_image, "fim-root", "builder", "remote", "list")
    self.assertEqual(code, 0)
    self.assertIn("debian", out)
    self.assertIn("alpine", out)
    self.assertIn("arch", out)

  def test_remote_list_no_global_from_required(self):
    """Test that remote list does not require --from"""
    out, err, code = run_cmd(self.file_image, "fim-root", "builder", "remote", "list")
    self.assertEqual(code, 0)
