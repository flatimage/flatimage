#!/bin/python3

import os
from .common import OverlayTestBase
from cli.test_runner import run_cmd
from cli.test_helpers import init_debian

class TestFimOverlaySet(OverlayTestBase):

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)
    # Commit so there's a layer and the overlay actually mounts
    run_cmd(self.file_image, "fim-layer", "overlay", "save")
  """Test suite for fim-overlay set command"""

  def test_set_show(self):
    """Test setting and verifying overlay types"""
    def success(out,err,code):
      self.assertEqual(out, "")
      self.assertEqual(err, "")
      self.assertEqual(code, 0)
    def check_overlay(name):
      out,err,code = run_cmd(self.file_image, "fim-overlay", "show")
      self.assertEqual(out, f"overlay.show={name}")
      self.assertEqual(err, "")
      self.assertEqual(code, 0)
    def check_debug(name):
      os.environ["FIM_DEBUG"] = "1"
      _,err,code = run_cmd(self.file_image, "fim-exec", "echo")
      self.assertIn(f"Overlay type: {name}", err)
      self.assertEqual(code, 0)
      os.environ["FIM_DEBUG"] = "0"
    out,err,code = run_cmd(self.file_image, "fim-overlay", "set", "unionfs")
    success(out,err,code)
    check_overlay("unionfs")
    check_debug("UNIONFS_FUSE")
    out,err,code = run_cmd(self.file_image, "fim-overlay", "set", "overlayfs")
    success(out,err,code)
    check_overlay("overlayfs")
    check_debug("FUSE_OVERLAYFS")
    out,err,code = run_cmd(self.file_image, "fim-overlay", "set", "builtin")
    success(out,err,code)
    check_overlay("builtin")
    check_debug("BUILTIN")

  def test_set_cli(self):
    """Test CLI argument validation for set command"""
    # Missing arguments
    out,err,code = run_cmd(self.file_image, "fim-overlay", "set")
    self.assertEqual(out, "")
    self.assertIn("Missing argument for 'set'", err)
    self.assertEqual(code, 125)
    # Invalid arguments
    out,err,code = run_cmd(self.file_image, "fim-overlay", "set", "foo")
    self.assertEqual(out, "")
    self.assertIn("Invalid overlay type", err)
    self.assertEqual(code, 125)
    # Trailing arguments
    out,err,code = run_cmd(self.file_image, "fim-overlay", "set", "unionfs", "foo")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-overlay: ['foo',]", err)
    self.assertEqual(code, 125)

  def test_set_env(self):
    """Test setting overlay type via environment variable"""
    def check_overlay(name):
      out,err,code = run_cmd(self.file_image, "fim-overlay", "show")
      self.assertEqual(out, f"overlay.show={name}")
      self.assertEqual(err, "")
      self.assertEqual(code, 0)
    def check_debug(name):
      os.environ["FIM_DEBUG"] = "1"
      _,err,code = run_cmd(self.file_image, "fim-exec", "echo")
      self.assertIn(f"Overlay type: {name}", err)
      self.assertEqual(code, 0)
      os.environ["FIM_DEBUG"] = "0"
    os.environ["FIM_OVERLAY"] = "unionfs"
    check_overlay("unionfs")
    check_debug("UNIONFS_FUSE")
    os.environ["FIM_OVERLAY"] = "overlayfs"
    check_overlay("overlayfs")
    check_debug("FUSE_OVERLAYFS")
    os.environ["FIM_OVERLAY"] = "builtin"
    check_overlay("builtin")
    check_debug("BUILTIN")
    # An unrecognized value is rejected, not coerced to a default
    os.environ["FIM_OVERLAY"] = "hello"
    out,err,code = run_cmd(self.file_image, "fim-overlay", "show")
    self.assertEqual(out, "")
    self.assertIn('invalid FIM_OVERLAY value "hello"', err)
    self.assertEqual(code, 125)
    _,err,code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertIn('invalid FIM_OVERLAY value "hello"', err)
    self.assertEqual(code, 125)
    # A set-but-empty value is present and invalid, rejected like any other
    os.environ["FIM_OVERLAY"] = ""
    out,err,code = run_cmd(self.file_image, "fim-overlay", "show")
    self.assertEqual(out, "")
    self.assertIn('invalid FIM_OVERLAY value ""', err)
    self.assertEqual(code, 125)
