#!/bin/python3

import unittest
from cli.test_runner import run_cmd, run_cmd_raw
from cli.test_helpers import init_debian
from .common import DesktopTestBase

class TestFimDesktopEntry(DesktopTestBase):
  """
  Test suite for fim-desktop entry sub-noun:
  - entry set <path>: store user-provided .desktop content as override
  - entry show: print the stored override
  - entry clear: wipe the override slot
  """

  def _write_desktop_file(self, content):
    path = self.dir_data / "custom.desktop"
    with open(path, "w") as file:
      file.write(content)
    return path

  def test_entry_show_empty(self):
    """entry show is empty before any entry set"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_entry_set_show_clear(self):
    """entry set stores file bytes; show prints them; clear empties"""
    content = (
      "[Desktop Entry]\n"
      "Name=Custom\n"
      "Type=Application\n"
      "Exec=/bin/true\n"
    )
    path = self._write_desktop_file(content)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "set", str(path))
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "entry", "show")
    self.assertEqual(out, content)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "show")
    self.assertEqual(out, "")
    self.assertEqual(code, 0)

  def test_entry_clear_erases_the_installed_entry(self):
    """entry clear takes the installed .desktop file off the host; the generated one returns on the next boot"""
    name = "MyApp"
    path_dir_xdg = self.setup_xdg_data_home()
    init_debian(self.file_image)
    self.make_json_setup(r'''"ENTRY"''', name)
    _, _, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    content = (
      "[Desktop Entry]\n"
      "Name=Custom\n"
      "Type=Application\n"
      "Exec=/bin/true\n"
    )
    path = self._write_desktop_file(content)
    _, _, code = run_cmd(self.file_image, "fim-desktop", "entry", "set", str(path))
    self.assertEqual(code, 0)
    _, _, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    path_file_entry = path_dir_xdg / "applications" / f"flatimage-{name}.desktop"
    self.assertEqual(path_file_entry.read_text(), content)
    # The override is off the host when the command returns
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    self.assertFalse(path_file_entry.exists())
    # The generated entry takes its place on the next boot
    _, _, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.check_entry(self.file_image, name, path_dir_xdg, self.assertTrue)

  def test_entry_set_missing_file(self):
    """entry set fails when the source file does not exist"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "set", "/nonexistent/file.desktop")
    self.assertEqual(out, "")
    self.assertIn("Could not open '/nonexistent/file.desktop'", err)
    self.assertEqual(code, 125)

  def test_entry_set_cli_missing_arg(self):
    """entry set requires a path argument"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "set")
    self.assertEqual(out, "")
    self.assertIn("Missing path for 'entry set'", err)
    self.assertEqual(code, 125)

  def test_entry_set_cli_trailing_args(self):
    """entry set rejects trailing arguments"""
    path = self._write_desktop_file("[Desktop Entry]\n")
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "set", str(path), "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  def test_entry_show_cli_trailing_args(self):
    """entry show rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "show", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  def test_entry_clear_cli_trailing_args(self):
    """entry clear rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "clear", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)
