#!/bin/python3

from cli.root.common import RootTestBase
from cli.test_runner import run_cmd


class TestFimRootSearch(RootTestBase):
  """Test fim-root search command (passthrough to package resolver)"""

  def test_search_finds_package(self):
    """Test that search finds a known package in alpine (network-dependent)"""
    out, err, code = run_cmd(self.file_image, "fim-root", "builder",
                              "--from", "alpine:v3.21", "search", "busybox")
    self.assertEqual(code, 0)
    self.assertIn("busybox", out)

  def test_search_requires_from(self):
    """Test that search without --from fails"""
    out, err, code = run_cmd(self.file_image, "fim-root", "builder", "search", "busybox")
    self.assertNotEqual(code, 0)
