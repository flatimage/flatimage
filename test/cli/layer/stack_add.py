#!/bin/python3

import os
import shutil
from pathlib import Path
from .common import LayerTestBase
from cli.test_runner import run_cmd

class TestFimLayerStackAdd(LayerTestBase):
  """Test suite for fim-layer stack add command"""

  @classmethod
  def setUpClass(cls):
    super().setUpClass()
    cls.file_layer = cls.dir_data / "external.layer"

  def tearDown(self):
    super().tearDown()
    if Path.exists(self.file_layer):
      os.unlink(self.file_layer)

  def _produce_layer(self, content):
    """Create a layer file via overlay save --from=<dir> --to=<file>"""
    self.create_script(content, self.dir_root / "debian-bookworm")
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              f"--from={self.dir_root}", f"--to={self.file_layer}",
                              env=env_dbg)
    self.assertEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Layer saved to", err)
    shutil.rmtree(self.dir_root, ignore_errors=True)

  def test_add_appends_to_stack(self):
    """fim-layer stack add appends an existing layer file to the stack"""
    self._produce_layer("hello from stack add")
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "add", str(self.file_layer), env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Included novel layer from file", err)
    self.assertEqual(code, 0)
    # Verify the layer is at the top of the stack
    out, _, _ = run_cmd(self.file_image, "fim-exec", "sh", "-c", "hello-world.sh")
    self.assertIn("hello from stack add", out)

  def test_add_missing_arg_rejected(self):
    """fim-layer stack add without an argument errors out"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "add")
    self.assertEqual(out, "")
    self.assertIn("Expected exactly one path for 'fim-layer stack add'", err)
    self.assertEqual(code, 125)

  def test_add_missing_file_rejected(self):
    """fim-layer stack add with a nonexistent file errors out"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "add", "/nonexistent/path.layer")
    self.assertEqual(out, "")
    self.assertIn("Failed to open input file", err)
    self.assertEqual(code, 125)

  def test_add_trailing_args_rejected(self):
    """fim-layer stack add rejects a second positional argument"""
    self._produce_layer("trailing-args")
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "add", str(self.file_layer), "extra")
    self.assertEqual(out, "")
    self.assertIn("Expected exactly one path for 'fim-layer stack add'", err)
    self.assertEqual(code, 125)
