#!/bin/python3

from cli.root.common import RootTestBase
from cli.test_runner import run_cmd


class TestFimRootInstall(RootTestBase):
  """Test fim-root install command (delegates to the package resolver)"""

  def test_install_creates_root(self):
    """Test that install creates a root directory with expected content"""
    out, err, code = self.init_root("debian:bookworm", "bash")
    self.assertEqual(code, 0)
    root_dir = self.dir_image / "roots" / "debian-bookworm"
    self.assertTrue(root_dir.exists())
    self.assertTrue((root_dir / "usr").exists() or (root_dir / "bin").exists())

  def test_install_auto_selects_first_root(self):
    """Test that first install auto-selects the root as active"""
    out, err, code = self.init_root("debian:bookworm", "bash")
    self.assertEqual(code, 0)
    roots = self.get_roots()
    self.assertTrue(roots.get("debian-bookworm"), f"debian-bookworm not active in {roots}")

  def test_install_second_root_preserves_active(self):
    """Test that second install does not change the active root"""
    out, err, code = self.init_root("debian:bookworm", "bash")
    self.assertEqual(code, 0)
    out, err, code = self.init_root("alpine:v3.21", "busybox", "alpine-release")
    self.assertEqual(code, 0)
    roots = self.get_roots()
    self.assertTrue(roots.get("debian-bookworm"),
                    f"debian-bookworm not active in {roots}")
    self.assertIn("alpine-v3.21", roots)
    self.assertFalse(roots["alpine-v3.21"],
                     f"alpine-v3.21 unexpectedly active in {roots}")

  def test_install_missing_from(self):
    """Test that install without --from is rejected by the package resolver"""
    out, err, code = run_cmd(self.file_image, "fim-root", "builder", "install", "bash")
    self.assertNotEqual(code, 0)

  def test_unknown_subcommand(self):
    """Test that an unknown subcommand produces an error before spawn"""
    out, err, code = run_cmd(self.file_image, "fim-root", "bogus")
    self.assertNotEqual(code, 0)
    self.assertIn("Invalid root subcommand", err)

  def test_install_exec_after_install(self):
    """Test that fim-exec works after install"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.exec_cmd("bash", "-c", "echo hello")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "hello")
