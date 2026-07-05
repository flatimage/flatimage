#!/bin/python3
"""Exact I/O tests for fim-desktop (stdout / stderr / exit code).

Covers the in-process surface across the 5 sub-resources (manifest,
integrations, entry, mimetype, icon). entry/mimetype emit raw stored content
verbatim per R8; icon emits raw bytes per R9.
"""

import json
from pathlib import Path

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw, run_cmd_bytes
from cli.io.common import assert_silent_success, assert_parser_error, assert_runtime_error


# Tiny PNG file content produced once and reused across icon tests.
_PNG_HEADER_1x1 = (
  b"\x89PNG\r\n\x1a\n"
  b"\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00"
  b"\x1f\x15\xc4\x89"
  b"\x00\x00\x00\rIDATx\x9cc\xfc\xff\xff?\x00\x05\xfe\x02\xfe\xa3\x00\x00\x00"
  b"\x00\x00IEND\xaeB`\x82"
)


class TestIoFimDesktop(TestBase):
  """Per-spec exact I/O for fim-desktop sub-commands."""

  def setUp(self):
    super().setUp()
    self.path_file_manifest = self.dir_data / "manifest.json"
    self.path_file_entry = self.dir_data / "test.desktop"
    self.path_file_mime = self.dir_data / "test.xml"
    self.path_file_icon = self.dir_data / "test.png"
    # Scratch icon for _write_manifest.
    self.path_file_manifest_icon = self.dir_data / "manifest.png"

  def _write_manifest(self):
    """Write a manifest JSON. manifest_set is a combined manifest+icon write,
    so the JSON must point to a valid icon file that's then encoded into the
    icon slot. The "icon" field is stripped from the persisted manifest JSON."""
    self.path_file_manifest_icon.write_bytes(_PNG_HEADER_1x1)
    self.path_file_manifest.write_text(json.dumps({
      "name": "test",
      "categories": ["Utility", "Network"],
      "integrations": ["entry", "mimetype"],
      "icon": str(self.path_file_manifest_icon),
    }))

  def _write_entry(self):
    self.path_file_entry.write_text(
      "[Desktop Entry]\n"
      "Name=test\n"
      "Type=Application\n"
      "Exec=/usr/bin/test\n"
    )

  def _write_mime(self):
    self.path_file_mime.write_text(
      '<?xml version="1.0" encoding="UTF-8"?>\n'
      '<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">\n'
      '</mime-info>\n'
    )

  def _write_icon(self):
    self.path_file_icon.write_bytes(_PNG_HEADER_1x1)

  def _apply_manifest(self):
    """Give the image a stored manifest. integrations set/clear operate on the
    integrations field inside it, so a manifest must exist first."""
    self._write_manifest()
    run_cmd_raw(
      self.file_image, "fim-desktop", "manifest", "set", str(self.path_file_manifest)
    )

  # ===================================================== manifest

  def test_manifest_set_silent(self):
    self._write_manifest()
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "manifest", "set", str(self.path_file_manifest)
    )
    assert_silent_success(self, out, err, code)

  def test_manifest_show_empty(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "manifest", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_manifest_show_after_set(self):
    self._write_manifest()
    run_cmd_raw(
      self.file_image, "fim-desktop", "manifest", "set", str(self.path_file_manifest)
    )
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "manifest", "show")
    expected = (
      "desktop.manifest.show.categories.0=Network\n"
      "desktop.manifest.show.categories.1=Utility\n"
      "desktop.manifest.show.integrations.0=entry\n"
      "desktop.manifest.show.integrations.1=mimetype\n"
      "desktop.manifest.show.name=test\n"
    )
    self.assertEqual(out, expected)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_manifest_show_after_set_format_json(self):
    self._write_manifest()
    run_cmd_raw(
      self.file_image, "fim-desktop", "manifest", "set", str(self.path_file_manifest)
    )
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "manifest", "show", "--format=json"
    )
    expected = (
      '{\n'
      '  "categories": [\n'
      '    "Network",\n'
      '    "Utility"\n'
      '  ],\n'
      '  "integrations": [\n'
      '    "entry",\n'
      '    "mimetype"\n'
      '  ],\n'
      '  "name": "test"\n'
      '}\n'
    )
    self.assertEqual(out, expected)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_manifest_clear_silent(self):
    self._write_manifest()
    run_cmd_raw(
      self.file_image, "fim-desktop", "manifest", "set", str(self.path_file_manifest)
    )
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "manifest", "clear")
    assert_silent_success(self, out, err, code)

  def test_manifest_show_after_clear(self):
    self._write_manifest()
    run_cmd_raw(
      self.file_image, "fim-desktop", "manifest", "set", str(self.path_file_manifest)
    )
    run_cmd_raw(self.file_image, "fim-desktop", "manifest", "clear")
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "manifest", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ===================================================== integrations

  def test_integrations_set_silent(self):
    self._apply_manifest()
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "integrations", "set", "entry", "icon"
    )
    assert_silent_success(self, out, err, code)

  def test_integrations_set_without_manifest_errors(self):
    """integrations set has no manifest to modify until one is set."""
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "integrations", "set", "entry"
    )
    assert_runtime_error(self, out, err, code,
      "No desktop manifest is set; run 'fim-desktop manifest set' first")

  def test_integrations_clear_without_manifest_silent(self):
    """integrations clear on a blank manifest is a silent no-op, not an error."""
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "integrations", "clear")
    assert_silent_success(self, out, err, code)

  def test_integrations_show_empty(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "integrations", "show"
    )
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_integrations_show_after_set(self):
    self._apply_manifest()
    run_cmd_raw(
      self.file_image, "fim-desktop", "integrations", "set", "entry", "mimetype"
    )
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "integrations", "show"
    )
    self.assertEqual(out, "desktop.integrations.show.0=entry\ndesktop.integrations.show.1=mimetype\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_integrations_show_format_json(self):
    self._apply_manifest()
    run_cmd_raw(
      self.file_image, "fim-desktop", "integrations", "set", "entry", "mimetype"
    )
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "integrations", "show", "--format=json"
    )
    expected = (
      '[\n  "entry",\n  "mimetype"\n]\n'
    )
    self.assertEqual(out, expected)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_integrations_clear_silent(self):
    self._apply_manifest()
    run_cmd_raw(self.file_image, "fim-desktop", "integrations", "set", "entry")
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "integrations", "clear")
    assert_silent_success(self, out, err, code)

  # ===================================================== entry

  def test_entry_set_silent(self):
    self._write_entry()
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "entry", "set", str(self.path_file_entry)
    )
    assert_silent_success(self, out, err, code)

  def test_entry_show_after_set(self):
    """entry show emits the verbatim stored .desktop content per R8."""
    self._write_entry()
    run_cmd_raw(
      self.file_image, "fim-desktop", "entry", "set", str(self.path_file_entry)
    )
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "entry", "show")
    self.assertEqual(out, self.path_file_entry.read_text())
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_entry_clear_silent(self):
    self._write_entry()
    run_cmd_raw(
      self.file_image, "fim-desktop", "entry", "set", str(self.path_file_entry)
    )
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "entry", "clear")
    assert_silent_success(self, out, err, code)

  # ===================================================== mimetype

  def test_mimetype_set_silent(self):
    self._write_mime()
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "mimetype", "set", str(self.path_file_mime)
    )
    assert_silent_success(self, out, err, code)

  def test_mimetype_show_after_set(self):
    """mimetype show emits the verbatim stored XML content per R8."""
    self._write_mime()
    run_cmd_raw(
      self.file_image, "fim-desktop", "mimetype", "set", str(self.path_file_mime)
    )
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "mimetype", "show")
    self.assertEqual(out, self.path_file_mime.read_text())
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_mimetype_clear_silent(self):
    self._write_mime()
    run_cmd_raw(
      self.file_image, "fim-desktop", "mimetype", "set", str(self.path_file_mime)
    )
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "mimetype", "clear")
    assert_silent_success(self, out, err, code)

  # ===================================================== icon

  def test_icon_set_silent(self):
    self._write_icon()
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "icon", "set", str(self.path_file_icon)
    )
    assert_silent_success(self, out, err, code)

  def test_icon_show_after_set(self):
    """icon show emits raw stored bytes per R9 (binary blob, no formatting)."""
    self._write_icon()
    run_cmd_raw(
      self.file_image, "fim-desktop", "icon", "set", str(self.path_file_icon)
    )
    out, err, code = run_cmd_bytes(self.file_image, "fim-desktop", "icon", "show")
    self.assertEqual(out, self.path_file_icon.read_bytes())
    self.assertEqual(err, b"")
    self.assertEqual(code, 0)

  def test_icon_clear_silent(self):
    self._write_icon()
    run_cmd_raw(
      self.file_image, "fim-desktop", "icon", "set", str(self.path_file_icon)
    )
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "icon", "clear")
    assert_silent_success(self, out, err, code)

  # ===================================================== error paths

  def test_no_sub_noun(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop")
    assert_parser_error(self, out, err, code,
      "Missing sub-noun for 'fim-desktop' (entry,icon,integrations,manifest,mimetype)")

  def test_invalid_sub_noun(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "garbage")
    assert_parser_error(self, out, err, code, "Invalid desktop sub-noun")

  def test_manifest_no_verb(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "manifest")
    assert_parser_error(self, out, err, code,
      "Missing verb for 'fim-desktop' (set,show,clear)")

  def test_manifest_invalid_verb(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "manifest", "garbage")
    assert_parser_error(self, out, err, code, "Invalid desktop verb")

  def test_manifest_set_no_path(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-desktop", "manifest", "set")
    assert_parser_error(self, out, err, code,
      "Missing path for 'manifest set' (/path/to/file.json)")

  def test_integrations_set_invalid_item(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "integrations", "set", "garbage"
    )
    assert_parser_error(self, out, err, code, "Invalid integration item")

  def test_integrations_set_no_args(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-desktop", "integrations", "set"
    )
    assert_parser_error(self, out, err, code,
      "'integrations set' requires at least one item (entry, mimetype, icon)")
