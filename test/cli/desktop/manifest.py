#!/bin/python3

import unittest
import json
from cli.test_runner import run_cmd, run_cmd_bytes
from cli.test_helpers import init_debian
from .common import DesktopTestBase

class TestFimDesktopManifest(DesktopTestBase):
  """
  Test suite for fim-desktop manifest sub-noun:
  - manifest set <json>: store the JSON config and extract icon to icon slot
  - manifest show: print the stored JSON
  - manifest clear: wipe the stored JSON
  """

  # ===========================================================================
  # fim-desktop manifest set
  # ===========================================================================

  def test_manifest_set(self):
    """manifest set populates the manifest slot and the icon slot, but leaves entry/mimetype slots empty"""
    name = "MyApp"
    self.make_json_setup(r'''"ICON","MIMETYPE","ENTRY"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # manifest slot is populated and contains the integrations field but no icon path
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "show", "--format=json")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    manifest = json.loads(out)
    self.assertEqual(manifest["categories"], ["Network", "System"])
    self.assertEqual(manifest["integrations"], ["entry", "mimetype", "icon"])
    self.assertEqual(manifest["name"], name)
    self.assertNotIn("icon", manifest)
    # icon slot has been populated with the file bytes (binary output: raw PNG)
    out_bytes, err_bytes, code = run_cmd_bytes(self.file_image, "fim-desktop", "icon", "show")
    self.assertGreater(len(out_bytes), 0)
    self.assertEqual(err_bytes, b"")
    self.assertEqual(code, 0)
    # entry slot remains empty (override-only, not populated by manifest set)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "entry", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # mimetype slot remains empty (override-only, not populated by manifest set)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "mimetype", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_manifest_set_missing_icon_file(self):
    """manifest set fails when the JSON's icon path points at a missing file"""
    name = "MyApp"
    self.make_json_setup(r'''"ICON"''', name)
    with open(self.file_desktop, "r") as file:
      desktop = json.loads(file.read())
    desktop["icon"] = "/some/path/to/missing/icon.png"
    with open(self.file_desktop, "w") as file:
      json.dump(desktop, file)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(out, "")
    self.assertIn("Could not get size of file '/some/path/to/missing/icon.png': No such file or directory", err)
    self.assertEqual(code, 125)

  def test_manifest_set_invalid_name(self):
    """manifest set rejects an application name containing the '/' character"""
    name = "My/App"
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(out, "")
    self.assertIn("Application name cannot contain the '/' character", err)
    self.assertEqual(code, 125)

  def test_manifest_set_cli(self):
    """manifest set CLI argument validation"""
    # Missing path
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set")
    self.assertEqual(out, "")
    self.assertIn("Missing path for 'manifest set'", err)
    self.assertEqual(code, 125)
    # Trailing arg
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", "some-file.json", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)
    # Missing JSON file
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", "some-file.json")
    self.assertEqual(out, "")
    self.assertIn("Failed to open file 'some-file.json' for desktop integration", err)
    self.assertEqual(code, 125)

  # ===========================================================================
  # fim-desktop manifest show
  # ===========================================================================

  def test_manifest_show_empty(self):
    """manifest show prints nothing when nothing has been stored"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_manifest_show_cli(self):
    """manifest show rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "show", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  # ===========================================================================
  # fim-desktop manifest clear
  # ===========================================================================

  def test_manifest_clear(self):
    """manifest clear wipes the stored JSON"""
    name = "MyApp"
    self.make_json_setup(r'''"ICON"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "show")
    self.assertNotEqual(out, "")
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_manifest_clear_cli(self):
    """manifest clear rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "clear", "extra")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-desktop", err)
    self.assertEqual(code, 125)

  def test_manifest_clear_erases_disk_artifacts(self):
    """manifest clear takes the installed artifacts off the host as it runs, while their name is still stored"""
    name = "MyApp"
    path_dir_xdg = self.setup_xdg_data_home()
    init_debian(self.file_image)
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', name)
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.check_entry(self.file_image, name, path_dir_xdg, self.assertTrue)
    self.check_mime(name, path_dir_xdg, self.assertTrue)
    self.check_icons(name, path_dir_xdg, "png", self.assertTrue)
    # The artifacts are gone when the command returns, with no boot in between
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "clear")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    self.check_entry(self.file_image, name, path_dir_xdg, self.assertFalse)
    self.check_mime(name, path_dir_xdg, self.assertFalse)
    self.check_icons(name, path_dir_xdg, "png", self.assertFalse)

  def test_manifest_set_erases_the_previous_application(self):
    """manifest set takes the artifacts of the manifest it replaces off the host, which the incoming name cannot reach"""
    path_dir_xdg = self.setup_xdg_data_home()
    init_debian(self.file_image)
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', "MyApp")
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.check_entry(self.file_image, "MyApp", path_dir_xdg, self.assertTrue)
    self.check_mime("MyApp", path_dir_xdg, self.assertTrue)
    self.check_icons("MyApp", path_dir_xdg, "png", self.assertTrue)
    # A manifest under another name erases what the previous one installed
    self.make_json_setup(r'''"ENTRY","MIMETYPE","ICON"''', "OtherApp")
    out, err, code = run_cmd(self.file_image, "fim-desktop", "manifest", "set", str(self.file_desktop))
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    self.check_entry(self.file_image, "MyApp", path_dir_xdg, self.assertFalse)
    self.check_mime("MyApp", path_dir_xdg, self.assertFalse)
    self.check_icons("MyApp", path_dir_xdg, "png", self.assertFalse)
    # The incoming application reaches the host on the next boot
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo")
    self.assertEqual(code, 0)
    self.check_entry(self.file_image, "OtherApp", path_dir_xdg, self.assertTrue)
    self.check_mime("OtherApp", path_dir_xdg, self.assertTrue)
    self.check_icons("OtherApp", path_dir_xdg, "png", self.assertTrue)
