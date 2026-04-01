#!/bin/python3

from cli.root.common import RootTestBase


class TestFimRootMultiCommit(RootTestBase):
  """Test multi-root with sequential commits and switches"""

  def test_init_a_commit_init_b_commit_exec_a(self):
    """Init A → commit → init B → commit → set A → wipe upper → exec A works"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.set_root("debian-bookworm")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = self.exec_cmd("bash", "-c", "echo from_a")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "from_a")

  def test_init_a_commit_init_b_commit_exec_b(self):
    """Init A → commit → init B → commit → set B → wipe upper → exec B works"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.set_root("alpine-v3.21")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = self.exec_cmd("cat", "/etc/alpine-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("3.21", out)

  def test_init_a_commit_layer_init_b_commit_layer_switch(self):
    """Same flow using commit layer — switch between roots"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_layer()
    self.assertEqual(code, 0)
    self.wipe_upper()
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.commit_layer()
    self.assertEqual(code, 0)
    self.wipe_upper()
    # Set A and exec
    out, err, code = self.set_root("debian-bookworm")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = self.exec_cmd("cat", "/etc/os-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian", out.lower())
    # Set B and exec
    out, err, code = self.set_root("alpine-v3.21")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = self.exec_cmd("cat", "/etc/alpine-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("3.21", out)

  def test_commit_switch_delete_upper_exec(self):
    """Init A → init B → commit → set A → delete upper → exec A → set B → delete upper → exec B"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    # Set A, wipe, exec
    out, err, code = self.set_root("debian-bookworm")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.wipe_upper()
    out, err, code = self.exec_cmd("cat", "/etc/os-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian", out.lower())
    # Set B, wipe, exec
    out, err, code = self.set_root("alpine-v3.21")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.wipe_upper()
    out, err, code = self.exec_cmd("cat", "/etc/alpine-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("3.21", out)

  def test_layered_commit_preserves_both_roots(self):
    """Init A and B → single commit → wipe upper → list shows both → exec both works"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    # List shows both
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian-bookworm", out)
    self.assertIn("alpine-v3.21", out)
    # Exec A
    out, err, code = self.set_root("debian-bookworm")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = self.exec_cmd("bash", "-c", "echo a_works")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "a_works")
    # Exec B
    out, err, code = self.set_root("alpine-v3.21")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = self.exec_cmd("cat", "/etc/alpine-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("3.21", out)
