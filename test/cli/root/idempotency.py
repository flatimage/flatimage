#!/bin/python3

from cli.root.common import RootTestBase


class TestFimRootIdempotency(RootTestBase):
  """Test idempotency of root operations"""

  def test_double_init_same_root(self):
    """Init same root twice — flatroot is idempotent, exec still works"""
    out, err, code = self.init_root("debian:bookworm", "bash")
    self.assertEqual(code, 0)
    out, err, code = self.init_root("debian:bookworm", "bash")
    self.assertEqual(code, 0)
    out, err, code = self.exec_cmd("bash", "-c", "echo works")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "works")

  def test_double_init_after_commit(self):
    """Init → commit → init again — updates upper dir, exec works"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    # Re-init into the same root (re-populates upper)
    out, err, code = self.init_root("debian:bookworm", "bash")
    self.assertEqual(code, 0)
    out, err, code = self.exec_cmd("bash", "-c", "echo still_works")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "still_works")

  def test_double_use_same_root(self):
    """Selecting the same root twice is idempotent (silent on success per spec)"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.use_root("debian-bookworm")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "")
    out, err, code = self.use_root("debian-bookworm")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "")

  def test_double_list(self):
    """Listing twice produces the same output"""
    self.init_root("debian:bookworm", "bash")
    out1, err1, code1 = self.list_roots()
    self.assertEqual(code1, 0)
    self.assertEqual(err1, "")
    out2, err2, code2 = self.list_roots()
    self.assertEqual(code2, 0)
    self.assertEqual(err2, "")
    self.assertEqual(out1, out2)
