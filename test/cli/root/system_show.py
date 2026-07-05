#!/bin/python3

from cli.root.common import RootTestBase


class TestFimRootSystemShow(RootTestBase):
  """Test fim-root system show command"""

  def test_show_no_active(self):
    """Test show on fresh image emits zero bytes (per CLI spec for empty Tree)"""
    out, err, code = self.show_active()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "")

  def test_show_after_install(self):
    """Test show reflects the derived name after first install auto-selects it"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.show_active()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "root.system.show=debian-bookworm")

  def test_show_after_system_use(self):
    """Test show reflects the active root after an explicit system use"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.use_root("alpine-v3.21")
    self.assertEqual(code, 0)
    out, err, code = self.show_active()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "root.system.show=alpine-v3.21")
