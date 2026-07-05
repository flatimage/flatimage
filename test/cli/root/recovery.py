#!/bin/python3

from cli.root.common import RootTestBase


class TestFimRootRecovery(RootTestBase):
  """Test recovery from data loss scenarios"""

  def test_delete_data_dir_after_init(self):
    """Init → delete data dir → exec fails with empty root error"""
    self.init_root("debian:bookworm", "bash")
    self.wipe_data()
    out, err, code = self.exec_cmd("echo", "hi")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("is empty", err)

  def test_delete_data_dir_after_commit_binary(self):
    """Init → commit binary → delete data dir → exec still works from layer"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_data()
    # List should still find the root in the committed layer
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian-bookworm", out)
    # Exec should work: config/factory.rs::config() recreates the missing
    # root dir, and the overlay merges it with the committed layer
    out, err, code = self.exec_cmd("bash", "-c", "echo recovered")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "recovered")

  def test_delete_data_dir_after_commit_layer(self):
    """Init → commit layer → delete data dir → layer file is lost, exec fails"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_layer()
    self.assertEqual(code, 0)
    self.wipe_data()
    # Layer file was inside .data/layers/ which was deleted — root is gone
    out, err, code = self.exec_cmd("echo", "hi")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("is empty", err)

  def test_delete_upper_root_subdir_after_commit(self):
    """Init → commit binary → delete root subdir → exec still works"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.exec_cmd("bash", "-c", "echo from_layer")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "from_layer")

  def test_delete_upper_root_subdir_no_commit(self):
    """Init → delete root subdir (no commit) → exec fails with empty root error"""
    self.init_root("debian:bookworm", "bash")
    self.wipe_upper()
    out, err, code = self.exec_cmd("echo", "hi")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("is empty", err)
