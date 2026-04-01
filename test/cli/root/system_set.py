#!/bin/python3

from cli.root.common import RootTestBase


class TestFimRootSystemSet(RootTestBase):
  """Test fim-root system set command"""

  def test_set_existing_root(self):
    """Test setting an existing root as active"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.set_root("alpine-v3.21")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("Active root set to", out)
    # Verify list shows the new active root
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("alpine-v3.21 (active)", out)
    self.assertNotIn("debian-bookworm (active)", out)

  def test_set_nonexistent_root(self):
    """Test setting a non-existent root fails"""
    out, err, code = self.set_root("nonexistent")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("does not exist", err)

  def test_set_committed_root(self):
    """Test setting a root that only exists in a committed layer"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.set_root("debian-bookworm")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("Active root set to", out)

  def test_set_and_exec(self):
    """Test that exec uses the correct root after set"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    # Switch to alpine
    out, err, code = self.set_root("alpine-v3.21")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = self.exec_cmd("cat", "/etc/alpine-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("3.21", out)
