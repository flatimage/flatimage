#!/bin/python3

import os
import subprocess
import unittest
from cli.test_runner import run_cmd
from .common import DesktopTestBase

class TestFimDesktopIcon(DesktopTestBase):
  """
  Test suite for fim-desktop icon sub-noun:
  - icon set <path>: replace the stored icon bytes (PNG/JPG/SVG)
  - icon show: write stored bytes to stdout (binary)
  - icon clear: wipe the icon slot
  """

  def _run_binary(self, *args):
    """Run fim-desktop and return raw stdout bytes (no text decoding)."""
    res = subprocess.run(
      [self.file_image] + list(args),
      stdout=subprocess.PIPE,
      stderr=subprocess.PIPE,
      env=os.environ.copy(),
    )
    return res.stdout, res.stderr, res.returncode

  def _sha256(self, path_or_bytes):
    if isinstance(path_or_bytes, (bytes, bytearray)):
      res = subprocess.run(["sha256sum"], input=path_or_bytes, stdout=subprocess.PIPE)
      return res.stdout.decode()[:64]
    res = subprocess.run(["sha256sum", str(path_or_bytes)], stdout=subprocess.PIPE, text=True)
    return res.stdout[:64]

  def test_icon_show_empty(self):
    """icon show is empty before any icon set"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_icon_set_show_roundtrip_png(self):
    """icon set stores PNG bytes; icon show prints byte-equal output"""
    src = self.dir_data / "icon.png"
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "set", str(src))
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    stdout, stderr, rc = self._run_binary("fim-desktop", "icon", "show")
    self.assertEqual(rc, 0)
    self.assertEqual(self._sha256(src), self._sha256(stdout))

  def test_icon_set_show_roundtrip_svg(self):
    """icon set stores SVG bytes; icon show prints byte-equal output"""
    src = self.dir_data / "icon.svg"
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "set", str(src))
    self.assertEqual(code, 0)
    stdout, stderr, rc = self._run_binary("fim-desktop", "icon", "show")
    self.assertEqual(rc, 0)
    self.assertEqual(self._sha256(src), self._sha256(stdout))

  def test_icon_set_oversized_is_resized(self):
    """icon set auto-resizes an oversized icon to fit the slot instead of failing"""
    src = self.dir_data / "icon.big.png"
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "set", str(src))
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Stored icon is a valid PNG, under the 1 MiB slot, and at most 256x256
    stdout, stderr, rc = self._run_binary("fim-desktop", "icon", "show")
    self.assertEqual(rc, 0)
    self.assertTrue(stdout.startswith(b"\x89PNG\r\n\x1a\n"))
    self.assertLess(len(stdout), 1 << 20)
    w = int.from_bytes(stdout[16:20], "big")
    h = int.from_bytes(stdout[20:24], "big")
    self.assertLessEqual(max(w, h), 256)

  def test_icon_clear(self):
    """icon clear wipes the slot"""
    src = self.dir_data / "icon.png"
    run_cmd(self.file_image, "fim-desktop", "icon", "set", str(src))
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "show")
    self.assertEqual(out, "")
    self.assertEqual(code, 0)

  def test_icon_set_unsupported_extension(self):
    """icon set rejects files with unsupported extensions"""
    bad = self.dir_data / "icon.txt"
    with open(bad, "w") as f:
      f.write("not an icon")
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "set", str(bad))
    self.assertEqual(out, "")
    self.assertIn("not supported", err)
    self.assertEqual(code, 125)

  def test_icon_set_cli_missing_arg(self):
    """icon set requires a path argument"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "set")
    self.assertEqual(out, "")
    self.assertIn("Missing path for 'icon set'", err)
    self.assertEqual(code, 125)

  def test_icon_set_cli_trailing_args(self):
    """icon set rejects trailing arguments"""
    src = self.dir_data / "icon.png"
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "set", str(src), "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  def test_icon_show_cli_trailing_args(self):
    """icon show rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "show", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  def test_icon_clear_cli_trailing_args(self):
    """icon clear rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "icon", "clear", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)
