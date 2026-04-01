#!/bin/python3

from cli.root.common import RootTestBase


class TestFimRootWorkflow(RootTestBase):
  """End-to-end workflow tests for multi-root"""

  def test_init_exec_commit_binary_exec(self):
    """Test init → exec → commit binary → wipe upper → exec still works"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.exec_cmd("bash", "-c", "echo before_commit")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "before_commit")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.exec_cmd("bash", "-c", "echo after_commit")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "after_commit")

  def test_init_exec_commit_layer_exec(self):
    """Test init → exec → commit layer → wipe upper → exec still works"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.exec_cmd("bash", "-c", "echo before_commit")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "before_commit")
    out, err, code = self.commit_layer()
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.exec_cmd("bash", "-c", "echo after_commit")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "after_commit")

  def test_multi_root_switch(self):
    """Test switching between two roots and executing"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    # Exec in debian (active by default)
    out, err, code = self.exec_cmd("cat", "/etc/os-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian", out.lower())
    # Switch to alpine
    out, err, code = self.set_root("alpine-v3.21")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = self.exec_cmd("cat", "/etc/alpine-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("3.21", out)

  def test_commit_preserves_multiple_roots(self):
    """Test that committing preserves both roots"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian-bookworm", out)
    self.assertIn("alpine-v3.21", out)

  def test_no_root_blocks_exec(self):
    """Test that exec fails when no root is configured"""
    out, err, code = self.exec_cmd("echo", "hi")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("No root system configured", err)
