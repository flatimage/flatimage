#!/bin/python3
"""Exact I/O tests for fim-version (stdout / stderr / exit code).

The default form is the dotted short (`version.tag=<tag>`); explicit
`--format=plain` requests the full tree (tag + commit + timestamp + root +
dependencies). `commit` and `timestamp` vary build-to-build so they are
regex-extracted from the live output and substituted into the expected string
before exact comparison. `dependencies` are read from the build-time
meta.json and folded into the expected output.
"""

import json
import re
import subprocess
from pathlib import Path

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_parser_error


# The tag this checkout carries: what deploy stamps into the binary, or
# `continuous` for an untagged commit.
TAG = subprocess.run(
  ["git", "tag", "--points-at", "HEAD", "--list", "v*"],
  capture_output=True, text=True, check=True,
).stdout.strip() or "continuous"

# Path to the build-time dependency metadata, resolved relative to this test
# tree (test/cli/io/ -> project root). The test container shares the workspace
# via --volumes-from, so the host path is visible unchanged.
PATH_FILE_META = Path(__file__).resolve().parents[3] / "build" / "meta.json"


def _build_deps_records():
  """The dependency records the command emits: meta.json keyed by tool name,
  each name lifted into a `name` field, sorted by name."""
  meta = json.loads(PATH_FILE_META.read_text())
  records = []
  for tool in sorted(meta.keys()):
    record = dict(meta[tool])
    record["name"] = tool
    records.append(record)
  return records


def _build_deps_plain():
  """The expected `version.dependencies.*` plain lines, walked the same way
  the Shout encoder walks the records: array indices and object keys extend
  the dotted prefix; string leaves emit `prefix=value`."""
  lines = []
  for index, record in enumerate(_build_deps_records()):
    for field in sorted(record.keys()):
      value = record[field]
      if isinstance(value, list):
        for i, item in enumerate(value):
          for k in sorted(item.keys()):
            lines.append(f"version.dependencies.{index}.{field}.{i}.{k}={item[k]}")
      else:
        lines.append(f"version.dependencies.{index}.{field}={value}")
  return "".join(line + "\n" for line in lines)


class TestIoFimVersion(TestBase):
  """Per-spec exact I/O for fim-version."""

  # ----------------------------------------------------------- default

  def test_default(self):
    """Default (no --format) emits the dotted short form."""
    out, err, code = run_cmd_raw(self.file_image, "fim-version")
    self.assertEqual(out, f"version.tag={TAG}\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- short

  def test_format_short(self):
    """--format=short is a redundant alias for the default — both emit the
    dotted short form (`version.tag=<tag>`). The bare-value form was rejected
    on convention grounds: every read verb in the project emits dotted
    KEY=VALUE, and fim-version is no exception."""
    out, err, code = run_cmd_raw(self.file_image, "fim-version", "--format=short")
    self.assertEqual(out, f"version.tag={TAG}\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_default_and_short_match(self):
    """Default and --format=short produce byte-identical output."""
    out_default, err_default, code_default = run_cmd_raw(self.file_image, "fim-version")
    out_short, err_short, code_short = run_cmd_raw(self.file_image, "fim-version", "--format=short")
    self.assertEqual(out_default, out_short)
    self.assertEqual(err_default, err_short)
    self.assertEqual(code_default, code_short)

  # ----------------------------------------------------------- plain

  def test_format_plain(self):
    """--format=plain emits the full tree (tag + commit + timestamp + root + deps)."""
    out, err, code = run_cmd_raw(self.file_image, "fim-version", "--format=plain")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    m_commit = re.search(r"^version\.commit=([0-9a-f]{4,40})$", out, re.MULTILINE)
    m_ts = re.search(r"^version\.timestamp=(\d{14})$", out, re.MULTILINE)
    self.assertIsNotNone(m_commit, "version.commit line missing or malformed")
    self.assertIsNotNone(m_ts, "version.timestamp line missing or malformed")
    expected = (
      f"version.commit={m_commit.group(1)}\n"
      f"{_build_deps_plain()}"
      f"version.root=\n"
      f"version.tag={TAG}\n"
      f"version.timestamp={m_ts.group(1)}\n"
    )
    self.assertEqual(out, expected)

  # ----------------------------------------------------------- json

  def test_format_json(self):
    """--format=json emits the full tree as pretty-printed JSON."""
    out, err, code = run_cmd_raw(self.file_image, "fim-version", "--format=json")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    version = json.loads(out)
    self.assertEqual(version["tag"], TAG)
    self.assertEqual(version["root"], "")
    self.assertRegex(version["commit"], r"^[0-9a-f]{4,40}$")
    self.assertRegex(version["timestamp"], r"^\d{14}$")
    self.assertEqual(version["dependencies"], _build_deps_records())
    # Reconstruct the expected JSON byte-for-byte and compare.
    expected_obj = {
      "commit": version["commit"],
      "dependencies": _build_deps_records(),
      "root": "",
      "tag": TAG,
      "timestamp": version["timestamp"],
    }
    expected = json.dumps(expected_obj, indent=2, sort_keys=True) + "\n"
    self.assertEqual(out, expected)

  # ----------------------------------------------------------- error paths

  def test_invalid_format(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-version", "--format=garbage")
    assert_parser_error(self, out, err, code, "Invalid format")

  def test_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-version", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-version: ['garbage',]")
