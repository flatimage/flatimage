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
    self.assertEqual(self.get_stack(), [], "Expected no layers before first save")

    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.assertEqual(code, 0)

    os.environ["FIM_DEBUG"] = "1"
    _, debug_err, _ = run_cmd(self.file_image, "fim-exec", "echo", "test")
    os.environ["FIM_DEBUG"] = "0"
    debug_lines = debug_err.split('\n')
    expected_offsets = []
    for line in debug_lines:
      match = re.search(r"Mounting layer from '.*?' with offset '(\d+)'", line)
      if match:
        expected_offsets.append(int(match.group(1)))

    stack = self.get_stack()
    self.assertGreater(len(stack), 0)
    self.assertEqual(len(stack), len(expected_offsets))
    for i, layer in enumerate(stack):
      self.assertEqual(int(layer["index"]), i)
      self.assertEqual(int(layer["offset"]), expected_offsets[i])
      self.assertGreater(int(layer["size"]), 0)
      self.assertGreater(len(layer["path"]), 0)

  def test_list_after_save(self):
    """list reports one more layer after saving to binary"""
    initial_count = len(self.get_stack())
    self.create_script("test layer 1")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.assertEqual(code, 0)
    stack = self.get_stack()
    self.assertEqual(len(stack), initial_count + 1)
    self.assertEqual(int(stack[-1]["index"]), initial_count)

  def test_list_multiple_saves(self):
    """list reports correct count after multiple binary saves"""
    initial_count = len(self.get_stack())
    num_saves = 3
    for i in range(num_saves):
      self.create_script(f"test layer {i}")
      out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
      self.assertEqual(code, 0)
    stack = self.get_stack()
    self.assertEqual(len(stack), initial_count + num_saves)
    for i, layer in enumerate(stack):
      self.assertEqual(int(layer["index"]), i)

  def test_list_with_external_layer(self):
    """list reports layers loaded via FIM_LAYERS"""
    initial_count = len(self.get_stack())
    self.create_script("external layer content")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              f"--from={self.get_active_root_dir()}",
                              f"--to={self.file_layer_external}")
    self.assertEqual(code, 0)
    self.assertTrue(self.file_layer_external.exists(),
                    "Layer file was not produced at the requested path")
    os.environ["FIM_LAYERS"] = str(self.file_layer_external)
    try:
      stack = self.get_stack()
    finally:
      del os.environ["FIM_LAYERS"]
    self.assertEqual(len(stack), initial_count + 1)
    last = stack[-1]
    self.assertEqual(int(last["index"]), initial_count)
    self.assertEqual(int(last["offset"]), 0)
    expected_size = self.file_layer_external.stat().st_size
    self.assertEqual(int(last["size"]), expected_size)
    self.assertIn(self.file_layer_external.name, last["path"])

  def test_list_format_validation(self):
    """list JSON output has well-formed records: index/offset/size/path."""
    # Need at least one layer to validate the record shape
    self.create_script("validation layer")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.assertEqual(code, 0)
    stack = self.get_stack()
    self.assertGreater(len(stack), 0)
    for layer in stack:
      self.assertIn("index", layer)
      self.assertIn("offset", layer)
      self.assertIn("size", layer)
      self.assertIn("path", layer)
      self.assertGreaterEqual(int(layer["index"]), 0)
      self.assertGreaterEqual(int(layer["offset"]), 0)
      self.assertGreater(int(layer["size"]), 0)
      self.assertGreater(len(layer["path"]), 0)

  def test_list_with_managed_layer(self):
    """list reports layers in the managed layers directory"""
    initial_count = len(self.get_stack())
    self.create_script("managed layer content")
    layers_dir = self.dir_image / "layers"
    out, _, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                            f"--to={layers_dir}")
    self.assertEqual(code, 0)
    stack = self.get_stack()
    self.assertEqual(len(stack), initial_count + 1)
    has_external = any(int(layer["offset"]) == 0 for layer in stack)
    self.assertTrue(has_external, "No external layer found with offset 0")

  def test_list_mixed_layers(self):
    """list reports embedded + managed + FIM_LAYERS together"""
    initial_embedded_count = len(self.get_stack())
    # Embedded
    self.create_script("embedded layer 1")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save")
    self.assertEqual(code, 0)
    shutil.rmtree(self.get_active_root_dir(), ignore_errors=True)
    # Managed
    self.create_script("managed layer 1")
    layers_dir = self.dir_image / "layers"
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              f"--to={layers_dir}")
    self.assertEqual(code, 0)
    shutil.rmtree(self.get_active_root_dir(), ignore_errors=True)
    # External via FIM_LAYERS
    external_layer = self.dir_data / "external_test.layer"
    self.create_script("external layer 1")
    out, err, code = run_cmd(self.file_image, "fim-layer", "overlay", "save",
                              f"--from={self.get_active_root_dir()}",
                              f"--to={external_layer}")
    self.assertEqual(code, 0)
    os.environ["FIM_LAYERS"] = str(external_layer)
    try:
      stack = self.get_stack()
    finally:
      del os.environ["FIM_LAYERS"]
      if external_layer.exists():
        os.unlink(external_layer)
    self.assertEqual(len(stack), initial_embedded_count + 3)
    for i, layer in enumerate(stack):
      self.assertEqual(int(layer["index"]), i)
    embedded_count = sum(1 for layer in stack if int(layer["offset"]) > 0)
    external_count = sum(1 for layer in stack if int(layer["offset"]) == 0)
    self.assertGreaterEqual(embedded_count, initial_embedded_count + 1)
    self.assertEqual(external_count, 2)

  def test_list_no_extra_arguments(self):
    """list rejects extra arguments"""
    out, err, code = run_cmd(self.file_image, "fim-layer", "stack", "list", "extra", "arguments")
    self.assertEqual(code, 125)
    self.assertIn("Trailing arguments for fim-layer", err)
