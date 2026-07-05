#!/bin/python3

from .common import OverlayTestBase
from cli.test_runner import run_cmd

class TestFimOverlayClear(OverlayTestBase):
  """
  Test suite for fim-overlay clear command:
  - Clear after a non-default set reverts to BUILTIN
  - Clear with no prior set succeeds (already BUILTIN)
  - Validate trailing-args rejection
  """

  def test_clear_after_set(self):
    """Setting unionfs then clearing reverts to BUILTIN"""
    out, err, code = run_cmd(self.file_image, "fim-overlay", "set", "unionfs")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-overlay", "show")
    self.assertEqual(out, "overlay.show=unionfs")
    # Clear
    out, err, code = run_cmd(self.file_image, "fim-overlay", "clear")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Show
    out, err, code = run_cmd(self.file_image, "fim-overlay", "show")
    self.assertEqual(out, "overlay.show=builtin")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_clear_default(self):
    """Clear with no prior set succeeds and shows BUILTIN"""
    out, err, code = run_cmd(self.file_image, "fim-overlay", "clear")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-overlay", "show")
    self.assertEqual(out, "overlay.show=builtin")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_clear_trailing_args(self):
    """Clear must reject trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-overlay", "clear", "foo")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-overlay: ['foo',]", err)
    self.assertEqual(code, 125)
