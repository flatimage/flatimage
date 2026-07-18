#!/bin/python3

import json
import os
import shutil
from .common import LayerTestBase
from cli.test_runner import run_cmd


class TestFimLayerMount(LayerTestBase):
  """Test suite for fim-layer stack add --mount and the mount sub-resource.

  A mount layer is a prefix-less DwarFS image included via stack add and
  grafted under the active root at an absolute path: it joins the root
  overlay there, so its files appear at that path, writes land in the root
  upper, it is recorded 'included', and it is not a root.
  """

  @classmethod
  def setUpClass(cls):
    super().setUpClass()
    cls.file_layer = cls.dir_data / "content.layer"

  def tearDown(self):
    super().tearDown()
    if self.file_layer.exists():
      os.unlink(self.file_layer)

  def _produce_content_layer(self, rel_path, content):
    """Build a prefix-less layer whose top-level holds <rel_path>=<content>."""
    src = self.dir_data / "content-src"
    shutil.rmtree(src, ignore_errors=True)
    target = src / rel_path
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content)
    _, _, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                          f"--from={src}", f"--to={self.file_layer}")
    self.assertEqual(code, 0)
    self.assertTrue(self.file_layer.exists())
    shutil.rmtree(src, ignore_errors=True)

  def _add_mounted(self, dst="/opt/game"):
    out, _, code = run_cmd(self.file_image, "fim-layer", "stack", "add",
                            f"--mount={dst}", str(self.file_layer))
    self.assertEqual(out, "")
    self.assertEqual(code, 0)

  def _mounts(self):
    out, _, code = run_cmd(self.file_image, "fim-layer", "mount", "list",
                            "--format=json")
    self.assertEqual(code, 0)
    if not out.strip():
      return []
    return json.loads(out)

  def test_add_with_mount_records_included_and_dst(self):
    """stack add --mount marks the layer 'included' with its mountpoint."""
    self._produce_content_layer("marker.txt", "from-mount-layer")
    self._add_mounted("/opt/game")
    top = self.get_stack()[-1]
    self.assertEqual(top["kind"], "included")
    self.assertEqual(top["dst"], "/opt/game")

  def test_mount_list_reports_the_mountpoint(self):
    self._produce_content_layer("marker.txt", "x")
    self._add_mounted("/opt/game")
    mounts = self._mounts()
    self.assertEqual(len(mounts), 1)
    self.assertEqual(mounts[0]["dst"], "/opt/game")

  def test_launched_image_exposes_files_at_mountpoint(self):
    """The layer's top-level file is readable at the mountpoint inside."""
    self._produce_content_layer("marker.txt", "from-mount-layer")
    self._add_mounted("/opt/game")
    out, _, code = run_cmd(self.file_image, "fim-exec", "cat", "/opt/game/marker.txt")
    self.assertEqual(code, 0)
    self.assertIn("from-mount-layer", out)

  def test_mount_layer_is_not_a_root(self):
    """A mount layer's prefix-less top-level is never a root name."""
    self._produce_content_layer("marker.txt", "x")
    self._add_mounted("/opt/game")
    out, _, code = run_cmd(self.file_image, "fim-root", "system", "list",
                            "--format=json")
    self.assertEqual(code, 0)
    self.assertNotIn("marker.txt", out)

  def test_writes_to_the_mountpoint_persist_in_the_root_upper(self):
    """Writing under the mountpoint copies up into roots/<root>/<dst>."""
    self._produce_content_layer("marker.txt", "base")
    self._add_mounted("/opt/game")
    _, _, code = run_cmd(self.file_image, "fim-exec", "sh", "-c",
                          "echo mutated > /opt/game/save.dat")
    self.assertEqual(code, 0)
    # Reads back inside the container...
    out, _, code = run_cmd(self.file_image, "fim-exec", "cat", "/opt/game/save.dat")
    self.assertEqual(code, 0)
    self.assertIn("mutated", out)
    # ...and lands in the active root's upper on the host, next to the read-only
    # marker the layer provides.
    saved = self.get_active_root_dir() / "opt" / "game" / "save.dat"
    self.assertTrue(saved.exists())
    self.assertIn("mutated", saved.read_text())

  def test_overlay_save_commits_mountpoint_writes(self):
    """A write under the mountpoint is committed by overlay save like any other."""
    self._produce_content_layer("marker.txt", "base")
    self._add_mounted("/opt/game")
    run_cmd(self.file_image, "fim-exec", "sh", "-c",
            "echo committed > /opt/game/save.dat")
    _, _, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.assertEqual(code, 0)
    # The upper is pruned by the commit; the write now serves from the layer.
    out, _, code = run_cmd(self.file_image, "fim-exec", "cat", "/opt/game/save.dat")
    self.assertEqual(code, 0)
    self.assertIn("committed", out)

  def test_mount_set_on_committed_layer_errors(self):
    """A committed layer (the debian root) cannot be given a mountpoint."""
    _, _, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.assertEqual(code, 0)
    hash_committed = self.get_stack()[-1]["hash"]
    out, err, code = run_cmd(self.file_image, "fim-layer", "mount", "set", hash_committed, "/opt/x")
    self.assertEqual(out, "")
    self.assertNotEqual(code, 0)
    self.assertIn("Only externally-included layers can be mounted", err)

  def test_mount_del_unknown_hash_is_an_error(self):
    """mount del of an unregistered hash errors and changes nothing."""
    out, err, code = run_cmd(self.file_image, "fim-layer", "mount", "del", "f" * 64)
    self.assertEqual(out, "")
    self.assertIn("No layer entry with hash", err)
    self.assertEqual(code, 125)

  def test_mount_del_clears_the_mountpoint(self):
    self._produce_content_layer("marker.txt", "x")
    self._add_mounted("/opt/game")
    hash_added = self.get_stack()[-1]["hash"]
    _, _, code = run_cmd(self.file_image, "fim-layer", "mount", "del", hash_added)
    self.assertEqual(code, 0)
    self.assertEqual(self.get_stack()[-1]["dst"], "")
    self.assertEqual(self._mounts(), [])
