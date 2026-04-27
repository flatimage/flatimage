#!/bin/python3

import os
import re
import shutil
from pathlib import Path
from .common import LayerTestBase
from cli.test_runner import run_cmd

class TestFimLayerStackList(LayerTestBase):
  """Test suite for fim-layer stack list command"""

  @classmethod
  def setUpClass(cls):
    super().setUpClass()
    cls.file_layer_external = cls.dir_data / "external.layer"

  def tearDown(self):
    super().tearDown()
    if self.file_layer_external.exists():
      os.unlink(self.file_layer_external)

  def test_list_empty_then_one(self):
    """list: zero layers before first save, one after saving to binary"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "list")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out.strip(), "", "Expected no layers before first save")

    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.assertEqual(code, 0)

    os.environ["FIM_DEBUG"] = "1"
    debug_out, _, _ = run_cmd(self.file_image, "fim-exec", "echo", "test")
    os.environ["FIM_DEBUG"] = "0"
    debug_lines = debug_out.split('\n')
    expected_offsets = []
    for line in debug_lines:
      match = re.search(r"Mounting layer from '.*?' with offset '(\d+)'", line)
      if match:
        expected_offsets.append(int(match.group(1)))

    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "list")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    lines = out.strip().split('\n') if out.strip() else []
    self.assertGreater(len(lines), 0)
    self.assertEqual(len(lines), len(expected_offsets))
    for i, line in enumerate(lines):
      parts = line.split(':', 3)
      self.assertEqual(len(parts), 4, f"Invalid format: {line}")
      self.assertEqual(int(parts[0]), i)
      self.assertEqual(int(parts[1]), expected_offsets[i])
      self.assertGreater(int(parts[2]), 0)
      self.assertGreater(len(parts[3]), 0)

  def test_list_after_save(self):
    """list reports one more layer after saving to binary"""
    out_before, _, _ = run_cmd(self.file_image, "fim-layer", "stack", "list")
    initial_count = len(out_before.strip().split('\n')) if out_before.strip() else 0
    self.create_script("test layer 1")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.assertEqual(code, 0)
    self.assertIn("Filesystem appended to binary", out)
    out_after, err, code = run_cmd(self.file_image, "fim-layer", "stack", "list")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    lines = out_after.strip().split('\n')
    self.assertEqual(len(lines), initial_count + 1)
    last_line = lines[-1]
    parts = last_line.split(':', 3)
    self.assertEqual(int(parts[0]), initial_count)

  def test_list_multiple_saves(self):
    """list reports correct count after multiple binary saves"""
    out_before, _, _ = run_cmd(self.file_image, "fim-layer", "stack", "list")
    initial_count = len(out_before.strip().split('\n')) if out_before.strip() else 0
    num_saves = 3
    for i in range(num_saves):
      self.create_script(f"test layer {i}")
      out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
      self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "list")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    lines = out.strip().split('\n')
    self.assertEqual(len(lines), initial_count + num_saves)
    for i, line in enumerate(lines):
      parts = line.split(':', 3)
      self.assertEqual(int(parts[0]), i)

  def test_list_with_external_layer(self):
    """list reports layers loaded via FIM_LAYERS"""
    out_before, _, _ = run_cmd(self.file_image, "fim-layer", "stack", "list")
    initial_count = len(out_before.strip().split('\n')) if out_before.strip() else 0
    self.create_script("external layer content")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              f"--from={self.get_active_root_dir()}",
                              f"--to={self.file_layer_external}")
    self.assertEqual(code, 0)
    self.assertIn("Layer saved to", out)
    os.environ["FIM_LAYERS"] = str(self.file_layer_external)
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "list")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    del os.environ["FIM_LAYERS"]
    lines = out.strip().split('\n')
    self.assertEqual(len(lines), initial_count + 1)
    last_line = lines[-1]
    parts = last_line.split(':', 3)
    self.assertEqual(int(parts[0]), initial_count)
    self.assertEqual(int(parts[1]), 0)
    expected_size = self.file_layer_external.stat().st_size
    self.assertEqual(int(parts[2]), expected_size)
    self.assertIn(self.file_layer_external.name, parts[3])

  def test_list_format_validation(self):
    """list output format is index:offset:size:path with positive size"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "list")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    lines = out.strip().split('\n')
    for line in lines:
      if not line:
        continue
      parts = line.split(':', 3)
      self.assertEqual(len(parts), 4, f"Invalid format: {line}")
      self.assertGreaterEqual(int(parts[0]), 0)
      self.assertGreaterEqual(int(parts[1]), 0)
      self.assertGreater(int(parts[2]), 0)
      self.assertGreater(len(parts[3]), 0)

  def test_list_with_managed_layer(self):
    """list reports layers in the managed layers directory"""
    out_before, _, _ = run_cmd(self.file_image, "fim-layer", "stack", "list")
    initial_count = len(out_before.strip().split('\n')) if out_before.strip() else 0
    self.create_script("managed layer content")
    layers_dir = self.dir_image / "layers"
    out, _, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", f"--to={layers_dir}")
    self.assertEqual(code, 0)
    self.assertIn("Layer saved to", out)
    out, _, code = run_cmd(self.file_image, "fim-layer", "stack", "list")
    self.assertEqual(code, 0)
    lines = out.strip().split('\n')
    self.assertEqual(len(lines), initial_count + 1)
    has_external = any(line.split(':', 3)[1] == '0' for line in lines if line)
    self.assertTrue(has_external, "No external layer found with offset 0")

  def test_list_mixed_layers(self):
    """list reports embedded + managed + FIM_LAYERS together"""
    out_initial, _, _ = run_cmd(self.file_image, "fim-layer", "stack", "list")
    initial_embedded_count = len(out_initial.strip().split('\n')) if out_initial.strip() else 0
    # Embedded
    self.create_script("embedded layer 1")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.assertEqual(code, 0)
    self.assertIn("Filesystem appended to binary", out)
    shutil.rmtree(self.get_active_root_dir(), ignore_errors=True)
    # Managed
    self.create_script("managed layer 1")
    layers_dir = self.dir_image / "layers"
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save", f"--to={layers_dir}")
    self.assertEqual(code, 0)
    self.assertIn("Layer saved to", out)
    shutil.rmtree(self.get_active_root_dir(), ignore_errors=True)
    # External via FIM_LAYERS
    external_layer = self.dir_data / "external_test.layer"
    self.create_script("external layer 1")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              f"--from={self.get_active_root_dir()}",
                              f"--to={external_layer}")
    self.assertEqual(code, 0)
    self.assertIn("Layer saved to", out)
    os.environ["FIM_LAYERS"] = str(external_layer)
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "list")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    del os.environ["FIM_LAYERS"]
    if external_layer.exists():
      os.unlink(external_layer)
    lines = out.strip().split('\n')
    self.assertEqual(len(lines), initial_embedded_count + 3)
    for i, line in enumerate(lines):
      parts = line.split(':', 3)
      self.assertEqual(int(parts[0]), i)
    offset_types = {"embedded": 0, "external": 0}
    for line in lines:
      parts = line.split(':', 3)
      offset = int(parts[1])
      if offset > 0:
        offset_types["embedded"] += 1
      else:
        offset_types["external"] += 1
    self.assertGreaterEqual(offset_types["embedded"], initial_embedded_count + 1)
    self.assertEqual(offset_types["external"], 2)

  def test_list_no_extra_arguments(self):
    """list rejects extra arguments"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "list", "extra", "arguments")
    self.assertEqual(code, 125)
    self.assertIn("Trailing arguments for fim-layer", err)
