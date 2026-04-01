#!/bin/python3

from cli.root.common import RootTestBase


class TestFimRootSystemShow(RootTestBase):
  """Test fim-root system show command"""

  def test_show_no_active(self):
    """Test show on fresh image prints (none)"""
    out, err, code = self.show_active()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "(none)")

  def test_show_after_install(self):
    """Test show reflects the derived name after first install auto-selects it"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.show_active()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "debian-bookworm")

  def test_show_after_system_set(self):
    """Test show reflects the active root after an explicit system set"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.set_root("alpine-v3.21")
    self.assertEqual(code, 0)
    out, err, code = self.show_active()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "alpine-v3.21")
