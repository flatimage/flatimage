#!/bin/python3

import os
import shutil
import unittest
from pathlib import Path
from .common import DesktopTestBase, run_cmd
from cli.test_helpers import init_debian

class TestFimDesktopIntegrations(DesktopTestBase):
  """
  Test suite for fim-desktop integrations sub-noun:
  - integrations set <items...>: replace the active set
  - integrations show: print active items (one per line)
  - integrations clear: empty the active set
  Also exercises boot-time reconciliation via fim-exec.
  """

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)

  # ===========================================================================
  # fim-desktop integrations set / show / clear
  # ===========================================================================

  def test_integrations_show_after_manifest_set(self):
    """integrations show reflects the integrations field stored in the manifest JSON"""
    name = "MyApp"
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "show")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    self.assertEqual(sorted(out.strip().splitlines()), [
      "desktop.integrations.show.0=entry",
      "desktop.integrations.show.1=mimetype",
      "desktop.integrations.show.2=icon",
    ])

  def test_integrations_set_replaces(self):
    """integrations set replaces the active set with exactly the provided items"""
    name = "MyApp"
    self.make_json_setup("", name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    # Initially empty
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "show")
    self.assertEqual(out, "")
    self.assertEqual(code, 0)
    # All three
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "set", "entry", "mimetype", "icon")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "show")
    self.assertEqual(sorted(out.strip().splitlines()), [
      "desktop.integrations.show.0=entry",
      "desktop.integrations.show.1=mimetype",
      "desktop.integrations.show.2=icon",
    ])
    self.assertEqual(code, 0)
    # Replace with just one
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "set", "entry")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "show")
    self.assertEqual(out.strip().splitlines(), ["desktop.integrations.show.0=entry"])
    self.assertEqual(code, 0)

  def test_integrations_clear(self):
    """integrations clear empties the active set"""
    name = "MyApp"
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "show")
    self.assertEqual(out, "")
    self.assertEqual(code, 0)

  # ===========================================================================
  # CLI argument validation
  # ===========================================================================

  def test_integrations_set_no_args(self):
    """integrations set requires at least one item"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "set")
    self.assertEqual(out, "")
    self.assertIn("'integrations set' requires at least one item", err)
    self.assertEqual(code, 125)

  def test_integrations_set_invalid_item(self):
    """integrations set rejects unknown items"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "set", "foo")
    self.assertEqual(out, "")
    self.assertIn("Invalid integration item", err)
    self.assertEqual(code, 125)

  def test_integrations_set_none_rejected(self):
    """integrations set rejects 'none' explicitly (use 'integrations clear' instead)"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "set", "none")
    self.assertEqual(out, "")
    self.assertIn("'none' is not a valid item", err)
    self.assertEqual(code, 125)

  def test_integrations_show_cli(self):
    """integrations show rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "show", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  def test_integrations_clear_cli(self):
    """integrations clear rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "clear", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  # ===========================================================================
  # Boot reconciliation
  # ===========================================================================

  def test_path_change(self):
    """Boot reconciliation regenerates the on-disk artifacts when the binary path changes"""
    name = "MyApp"
    path_dir_xdg = self.setup_xdg_data_home()
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    os.environ["FIM_DEBUG"] = "1"
    # First run integrates mime database
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertIn("Updating mime database", err)
    self.assertEqual(code, 0)
    # Second run detects it is already integrated
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertNotIn("Updating mime database", err)
    self.assertEqual(code, 0)
    self.check_entry(self.file_image, name, path_dir_xdg, self.assertTrue)
    # Copy binary to another path
    file_image = Path(self.file_image).parent / "temp.flatimage"
    shutil.copyfile(self.file_image, file_image)
    os.chmod(file_image, 0o755)
    init_debian(str(file_image))
    out, err, code = run_cmd(str(file_image), "fim-exec", "echo")
    self.assertIn("Updating mime database", err)
    self.assertEqual(code, 0)
    self.check_entry(file_image, name, path_dir_xdg, self.assertTrue)
    out, err, code = run_cmd(str(file_image), "fim-exec", "echo")
    self.assertNotIn("Updating mime database", err)
    self.assertEqual(code, 0)
    os.environ["FIM_DEBUG"] = "0"

  def test_name_with_spaces(self):
    """Desktop integration handles application names containing spaces"""
    name = "My App"
    _ = self.setup_xdg_data_home()
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.check_enabled_options(name, self.assertTrue, self.assertTrue, self.assertTrue)

  def test_clear_erases_disk_artifacts(self):
    """integrations clear takes every on-disk artifact off the host as it runs"""
    name = "MyApp"
    path_dir_xdg = self.setup_xdg_data_home()
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    # First boot integrates everything
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.check_mime(name, path_dir_xdg, self.assertTrue)
    self.check_icons(name, path_dir_xdg, "png", self.assertTrue)
    self.check_entry(self.file_image, name, path_dir_xdg, self.assertTrue)
    # The artifacts are gone when the command returns, with no boot in between
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    self.check_mime(name, path_dir_xdg, self.assertFalse)
    self.check_icons(name, path_dir_xdg, "png", self.assertFalse)
    self.check_entry(self.file_image, name, path_dir_xdg, self.assertFalse)
    # And a boot with an empty set leaves the host as it is
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.check_mime(name, path_dir_xdg, self.assertFalse)
    self.check_icons(name, path_dir_xdg, "png", self.assertFalse)
    self.check_entry(self.file_image, name, path_dir_xdg, self.assertFalse)

  def test_set_erases_the_dropped_items(self):
    """integrations set takes the artifacts of the items it drops off the host, and keeps the ones it names"""
    name = "MyApp"
    path_dir_xdg = self.setup_xdg_data_home()
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.check_mime(name, path_dir_xdg, self.assertTrue)
    self.check_icons(name, path_dir_xdg, "png", self.assertTrue)
    self.check_entry(self.file_image, name, path_dir_xdg, self.assertTrue)
    # Dropping mimetype and icon erases theirs, and leaves the entry installed
    out, err, code = run_cmd(self.file_image, "fim-desktop", "integrations", "set", "entry")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    self.check_mime(name, path_dir_xdg, self.assertFalse)
    self.check_icons(name, path_dir_xdg, "png", self.assertFalse)
    self.check_entry(self.file_image, name, path_dir_xdg, self.assertTrue)
