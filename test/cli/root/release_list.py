#!/bin/python3

from cli.root.common import RootTestBase
from cli.test_runner import run_cmd


class TestFimRootReleaseList(RootTestBase):
  """Test fim-root release list command (passthrough to package resolver)"""

  def test_release_list_debian(self):
    """Test that release list for debian returns known releases (network-dependent)"""
    out, err, code = run_cmd(self.file_image, "fim-root", "builder",
                              "--from", "debian", "release", "list")
    self.assertEqual(code, 0)
    self.assertIn("bookworm", out)

  def test_release_list_requires_from(self):
    """Test that release list without --from fails"""
    out, err, code = run_cmd(self.file_image, "fim-root", "builder", "release", "list")
    self.assertNotEqual(code, 0)
