#!/bin/python3

import os
import shutil
from pathlib import Path
from .common import LayerTestBase
from cli.test_runner import run_cmd

class TestFimLayerOverlaySave(LayerTestBase):
  """Test suite for fim-layer overlay save command"""

  @classmethod
  def setUpClass(cls):
    super().setUpClass()
    cls.file_layer = cls.dir_data / "out.layer"

  def tearDown(self):
    super().tearDown()
    if Path.exists(self.file_layer):
      os.unlink(self.file_layer)

  def script_exec(self, stdout=None, stderr=None, exit_code=None):
    """Executes a script in the image and checks outputs"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "sh", "-c", "hello-world.sh")
    if stdout:
      self.assertIn(stdout, out)
    if stderr:
      self.assertIn(stderr, err)
    if exit_code is not None:
      self.assertEqual(exit_code, code)
    return (out, err, code)

  def save_to_binary(self, content):
    """Saves a layer with a novel script that echoes 'content', appended to binary"""
    self.create_script(content)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Filesystem appended to binary", err)
    self.assertEqual(code, 0)
    shutil.rmtree(self.dir_image, ignore_errors=True)
    self.script_exec(content, "", 0)
    out, _, code = self.script_exec(content, "", 0)
    os.environ["FIM_DEBUG"] = "1"
    _, dbg_err, code = self.script_exec(None, None, 0)
    os.environ["FIM_DEBUG"] = "0"
    return (out, dbg_err.splitlines())

  def test_save_to_binary_default(self):
    """fim-layer overlay save (no flags) appends the live overlay to the binary"""
    out, _, _ = run_cmd(self.file_image, "fim-layer", "stack", "list")
    count_layers = len(out.strip().split('\n')) if out.strip() else 0
    for content in ["hello world", "second layer", "third layer"]:
      output, debug = self.save_to_binary(content)
      self.assertIn(content, output)
      overlays = set()
      [overlays.add(line) for line in debug if "Overlay layer" in line]
      self.assertEqual(len(overlays), count_layers + 1)
      shutil.rmtree(self.dir_image, ignore_errors=True)
      count_layers += 1

  def test_save_to_explicit_file(self):
    """fim-layer overlay save --to=<file> writes a layer file without appending to the binary"""
    # Save base root to binary first so we don't trip empty-root validation later
    run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.create_script("saved to file")
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              f"--to={self.file_layer}", env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Layer saved to", err)
    self.assertEqual(code, 0)
    self.assertTrue(self.file_layer.exists())
    self.assertGreater(self.file_layer.stat().st_size, 0)
    # Layer is NOT in the binary yet
    shutil.rmtree(self.get_active_root_dir(), ignore_errors=False)
    self.script_exec(None, None, 127)
    # Now add it to the stack
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "add",
                              str(self.file_layer), env=env_dbg)
    self.assertEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Included novel layer from file", err)
    shutil.rmtree(self.get_active_root_dir(), ignore_errors=False)
    self.script_exec("saved to file", None, 0)

  def test_save_to_managed_dir(self):
    """fim-layer overlay save --to=<managed-dir> writes an auto-numbered layer-NNN.layer"""
    self.create_script("managed layer")
    layers_dir = self.dir_image / "layers"
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", f"--to={layers_dir}",
                              env=env_dbg)
    self.assertEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Layer saved to", err)
    layer_files = list(layers_dir.glob("layer-*.layer"))
    self.assertEqual(len(layer_files), 1)
    self.assertEqual(layer_files[0].name, "layer-000.layer")
    self.assertGreater(layer_files[0].stat().st_size, 0)

  def test_save_to_at_layers_directive(self):
    """fim-layer overlay save --to=@layers resolves to the managed layers dir"""
    self.create_script("at layers directive")
    layers_dir = self.dir_image / "layers"
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", "--to=@layers",
                              env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Layer saved to", err)
    self.assertEqual(code, 0)
    layer_files = list(layers_dir.glob("layer-*.layer"))
    self.assertEqual(len(layer_files), 1)
    self.assertEqual(layer_files[0].name, "layer-000.layer")

  def test_save_to_unknown_directive_rejected(self):
    """A --to value starting with '@' that names no known location is refused"""
    self.create_script("unknown directive")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", "--to=@bogus")
    self.assertEqual(out, "")
    self.assertIn("Unknown '--to' directive '@bogus'", err)
    self.assertEqual(code, 125)

  def test_save_to_managed_dir_sequence(self):
    """Auto-numbering increments across successive saves to the managed dir"""
    layers_dir = self.dir_image / "layers"
    for i in range(3):
      self.create_script(f"managed layer {i}")
      run_cmd(self.file_image, "fim-layer", "overlay", "save", f"--to={layers_dir}")
    layer_files = sorted(list(layers_dir.glob("layer-*.layer")))
    self.assertEqual(len(layer_files), 3)
    for i in range(3):
      self.assertEqual(layer_files[i].name, "layer-{:03d}.layer".format(i))
      self.assertGreater(layer_files[i].stat().st_size, 0)

  def test_save_to_managed_dir_exceeds_max(self):
    """Auto-numbering rejects when the maximum number is reached"""
    self.create_script("managed layer fst")
    layers_dir = self.dir_image / "layers"
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", f"--to={layers_dir}",
                              env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Layer saved to", err)
    self.assertEqual(code, 0)
    (layers_dir / "layer-000.layer").rename(layers_dir / "layer-999.layer")
    self.create_script("managed layer snd")
    _, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", f"--to={layers_dir}")
    self.assertIn("Maximum number of layers exceeded", err)
    self.assertEqual(code, 125)

  def test_save_with_explicit_from(self):
    """fim-layer overlay save --from=<dir> --to=<file> compresses the dir, leaves overlay alone"""
    # Pre-populate root directory used as --from source
    self.create_script("explicit source", self.dir_root / "debian-bookworm")
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              f"--from={self.dir_root}", f"--to={self.file_layer}",
                              env=env_dbg)
    self.assertEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Layer saved to", err)
    self.assertTrue(self.file_layer.exists())
    self.assertGreater(self.file_layer.stat().st_size, 0)
    # Append it to the stack
    out, _, code = run_cmd(self.file_image, "fim-layer", "stack", "add", str(self.file_layer))
    self.assertEqual(code, 0)
    shutil.rmtree(self.dir_root, ignore_errors=True)
    out, _, code = run_cmd(self.file_image, "fim-exec", "sh", "-c", "hello-world.sh")
    self.assertIn("explicit source", out)
    self.assertEqual(code, 0)

  def test_save_from_missing_source(self):
    """fim-layer overlay save --from=<missing-dir> errors out"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              "--from=/no/such/path", f"--to={self.file_layer}")
    self.assertIn("Source directory '/no/such/path' does not exist", err)
    self.assertEqual(code, 125)

  def test_save_from_non_directory(self):
    """fim-layer overlay save --from=<not-a-dir> errors out"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              f"--from={Path(__file__).resolve()}", f"--to={self.file_layer}")
    self.assertIn("is not a directory", err)
    self.assertEqual(code, 125)

  def test_save_to_existing_file(self):
    """fim-layer overlay save --to=<existing-file> rejects overwriting"""
    # Pre-create the destination file
    with open(self.file_layer, "w") as f:
      f.write("existing")
    self.create_script("dest exists")
    _, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", f"--to={self.file_layer}")
    self.assertIn("Destination file already exists", err)
    self.assertEqual(code, 125)

  def test_save_trailing_positional_rejected(self):
    """fim-layer overlay save rejects trailing positional arguments"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing positional arguments", err)
    self.assertEqual(code, 125)

  def test_save_unknown_flag_rejected(self):
    """fim-layer overlay save rejects unknown flags"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", "--bogus=value")
    self.assertEqual(out, "")
    self.assertEqual(code, 125)
