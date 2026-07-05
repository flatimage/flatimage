#!/bin/python3

import os
import unittest
from pathlib import Path
from cli.test_runner import run_cmd, run_cmd_raw
from cli.test_helpers import init_debian
from .common import DesktopTestBase


class TestFimDesktopMimetype(DesktopTestBase):
  """
  Test suite for fim-desktop mimetype sub-noun:
  - mimetype set <path>: store user-provided MIME XML as override
  - mimetype show: print the stored override
  - mimetype clear: wipe the override slot
  Also exercises boot-time reconciliation of the override against the host.
  """

  def _write_xml_file(self, content):
    path = self.dir_data / "custom.xml"
    with open(path, "w") as file:
      file.write(content)
    return path

  def _override_xml(self):
    """A valid override package. Its glob names the binary, exactly as the
    generated package's does, so the two are distinguishable only by their full
    content."""
    return (
      '<?xml version="1.0" encoding="UTF-8"?>\n'
      '<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">\n'
      '  <mime-type type="application/x-custom">\n'
      '    <comment>Custom Override</comment>\n'
      f'    <glob weight="100" pattern="{Path(self.file_image).name}"/>\n'
      '  </mime-type>\n'
      '</mime-info>\n'
    )

  def _set_override(self):
    """Store the override and return its content."""
    content = self._override_xml()
    path = self._write_xml_file(content)
    _, _, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "set", str(path))
    self.assertEqual(code, 0)
    return content

  def _integrate_mimetype(self, name):
    """Install a root and a manifest with `mimetype` active, so that a launch
    reconciles the MIME packages onto XDG_DATA_HOME. Returns that directory."""
    path_dir_xdg = self.setup_xdg_data_home()
    init_debian(self.file_image)
    self.make_json_setup(r'''"MIMETYPE"''', name)
    _, _, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    return path_dir_xdg

  def _path_file_mime(self, path_dir_xdg, name):
    return path_dir_xdg / "mime" / "packages" / f"flatimage-{name}.xml"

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

  # ===========================================================================
  # Boot reconciliation of the override
  # ===========================================================================

  def test_override_is_written_at_boot(self):
    """A stored override is installed verbatim as the application MIME package,
    in place of the generated one"""
    name = "MyApp"
    path_dir_xdg = self._integrate_mimetype(name)
    content = self._set_override()
    _, _, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    path_file_mime = self._path_file_mime(path_dir_xdg, name)
    self.assertTrue(path_file_mime.exists())
    self.assertEqual(path_file_mime.read_text(), content)
    # The generic package accompanies it.
    self.check_mime_generic(name, path_dir_xdg, self.assertTrue)

  def test_override_database_refresh_is_skipped_when_unchanged(self):
    """update-mime-database is expensive, so an unchanged override does not
    trigger it on a subsequent launch"""
    name = "MyApp"
    _ = self._integrate_mimetype(name)
    self._set_override()
    os.environ["FIM_DEBUG"] = "1"
    try:
      _, err, code = run_cmd(self.file_image, "fim-exec", "echo")
      self.assertEqual(code, 0)
      self.assertIn("Updating mime database", err)
      _, err, code = run_cmd(self.file_image, "fim-exec", "echo")
      self.assertEqual(code, 0)
      self.assertNotIn("Updating mime database", err)
    finally:
      os.environ["FIM_DEBUG"] = "0"

  def test_cleared_override_is_replaced_by_the_generated_package(self):
    """Clearing the override takes this image's package off the host as it runs,
    and the generated one takes its place on the next launch"""
    name = "MyApp"
    path_dir_xdg = self._integrate_mimetype(name)
    content = self._set_override()
    _, _, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.assertEqual(self._path_file_mime(path_dir_xdg, name).read_text(), content)

    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    self.assertFalse(self._path_file_mime(path_dir_xdg, name).exists())

    _, _, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    # check_mime asserts the generated package byte-for-byte.
    self.check_mime(name, path_dir_xdg, self.assertTrue)

  def test_generic_package_is_restored_when_deleted(self):
    """The generic package is reinstalled when it goes missing from the host"""
    name = "MyApp"
    path_dir_xdg = self._integrate_mimetype(name)
    _, _, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    path_file_generic = path_dir_xdg / "mime" / "packages" / "flatimage.xml"
    self.assertTrue(path_file_generic.exists())

    os.unlink(path_file_generic)
    _, _, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.check_mime_generic(name, path_dir_xdg, self.assertTrue)
