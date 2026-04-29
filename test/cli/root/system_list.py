#!/bin/python3

from cli.root.common import RootTestBase
from cli.test_runner import run_cmd


class TestFimRootSystemList(RootTestBase):
  """Test fim-root system list command"""

  def test_list_no_roots(self):
    """Test list on fresh image emits zero bytes (per CLI spec for empty Tree)"""
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "")

  def test_list_single_uncommitted(self):
    """Test list with one uncommitted root"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian-bookworm (active)", out)

  def test_list_multiple_uncommitted(self):
    """Test list with multiple uncommitted roots"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian-bookworm (active)", out)
    self.assertIn("alpine-v3.21", out)

  def test_list_after_commit_binary(self):
    """Test list finds roots from committed binary layer"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian-bookworm", out)

  def test_list_after_commit_layer(self):
    """Test list finds roots from committed layer file"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_layer()
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian-bookworm", out)

  def test_list_after_commit_file_and_add(self):
    """Test list finds roots from committed file after adding"""
    self.init_root("debian:bookworm", "bash")
    layer_file = self.dir_image / "tmp" / "test.layer"
    layer_file.parent.mkdir(parents=True, exist_ok=True)
    out, err, code = self.commit_file(layer_file)
    self.assertEqual(code, 0)
    # Add the layer file to the binary
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "add", str(layer_file))
    self.assertEqual(code, 0)
    self.wipe_upper()
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian-bookworm", out)

  def test_list_combined_sources(self):
    """Test list combines roots from upper dir and committed layers"""
    # Root A: init and commit to binary
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    self.wipe_upper()
    # Root B: init (stays in upper only)
    out, err, code = self.init_root("alpine:v3.21", "busybox", "alpine-release")
    self.assertEqual(code, 0)
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("debian-bookworm", out)
    self.assertIn("alpine-v3.21", out)

  def test_list_deduplication(self):
    """Test that same root in upper and layer appears only once"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    # Root still in upper AND now in layer
    out, err, code = self.list_roots()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    # Count occurrences of the root name (should appear exactly once, with or without "(active)")
    lines = [l.strip() for l in out.splitlines() if "debian-bookworm" in l]
    self.assertEqual(len(lines), 1)
