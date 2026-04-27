#!/bin/python3

import unittest
from cli.test_runner import run_cmd, run_cmd_raw
from .common import DesktopTestBase

class TestFimDesktopMimetype(DesktopTestBase):
  """
  Test suite for fim-desktop mimetype sub-noun:
  - mimetype set <path>: store user-provided MIME XML as override
  - mimetype show: print the stored override
  - mimetype clear: wipe the override slot
  """

  def _write_xml_file(self, content):
    path = self.dir_data / "custom.xml"
    with open(path, "w") as file:
      file.write(content)
    return path

  def test_mimetype_show_empty(self):
    """mimetype show is empty before any mimetype set"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_mimetype_set_show_clear(self):
    """mimetype set stores file bytes; show prints them; clear empties"""
    content = (
      '<?xml version="1.0" encoding="UTF-8"?>\n'
      '<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">\n'
      '  <mime-type type="application/x-custom"/>\n'
      '</mime-info>\n'
    )
    path = self._write_xml_file(content)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "set", str(path))
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "mimetype", "show")
    self.assertEqual(out, content)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "show")
    self.assertEqual(out, "")
    self.assertEqual(code, 0)

  def test_mimetype_set_missing_file(self):
    """mimetype set fails when the source file does not exist"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "set", "/nonexistent/file.xml")
    self.assertEqual(out, "")
    self.assertIn("Could not open '/nonexistent/file.xml'", err)
    self.assertEqual(code, 125)

  def test_mimetype_set_cli_missing_arg(self):
    """mimetype set requires a path argument"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "set")
    self.assertEqual(out, "")
    self.assertIn("Missing path for 'mimetype set'", err)
    self.assertEqual(code, 125)

  def test_mimetype_set_cli_trailing_args(self):
    """mimetype set rejects trailing arguments"""
    path = self._write_xml_file("<?xml version=\"1.0\"?>\n")
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "set", str(path), "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  def test_mimetype_show_cli_trailing_args(self):
    """mimetype show rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "show", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  def test_mimetype_clear_cli_trailing_args(self):
    """mimetype clear rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "clear", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)
