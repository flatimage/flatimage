#!/bin/python3

import json
import os
import re
import shutil
import subprocess
import unittest


class TestFimBuildInfo(unittest.TestCase):
  """Smoke tests for the build-info channel exposed via fim-version.

  These complement the byte-exact assertions in test/cli/io/version.py — here
  we just sanity-check that the build-time fields (tag, commit, timestamp)
  are present and well-formed under each --format value.
  """

  @classmethod
  def setUpClass(cls):
    cls.file_image = os.environ["FILE_IMAGE"]
    cls.dir_image = os.environ["DIR_IMAGE"]

  def tearDown(self):
    shutil.rmtree(self.dir_image, ignore_errors=True)

  def run_cmd(self, *args, env=None):
    result = subprocess.run(
      [self.file_image] + list(args),
      stdout=subprocess.PIPE,
      stderr=subprocess.STDOUT,
      text=True,
      env=env or os.environ.copy()
    )
    return result.stdout

  def test_default_emits_dotted_tag(self):
    """fim-version (no flag) emits exactly one line: version.tag=<semver>."""
    output = self.run_cmd("fim-version")
    self.assertRegex(output, r"^version\.tag=v\d+\.\d+\.\d+\n$",
      msg=f"Unexpected default output: {output!r}")

  def test_format_short_matches_default(self):
    """--format=short is a redundant alias for the default (both emit the
    dotted `version.tag=<semver>` line)."""
    output = self.run_cmd("fim-version", "--format=short")
    self.assertRegex(output, r"^version\.tag=v\d+\.\d+\.\d+\n$",
      msg=f"Unexpected short output: {output!r}")

  def test_format_plain_emits_full_tree(self):
    """--format=plain emits the full dotted tree with build-time fields."""
    output = self.run_cmd("fim-version", "--format=plain")
    self.assertRegex(output, r"^version\.commit=[0-9a-fA-F]{4,40}$", msg="commit line missing")
    # Field-by-field smoke checks — each line is `version.<field>=<value>`.
    fields = dict(
      line.split("=", 1) for line in output.splitlines() if "=" in line
    )
    self.assertIn("version.tag", fields)
    self.assertIn("version.commit", fields)
    self.assertIn("version.timestamp", fields)
    self.assertIn("version.root", fields)
    self.assertRegex(fields["version.tag"], r"^v\d+\.\d+\.\d+$")
    self.assertRegex(fields["version.commit"], r"^[0-9a-fA-F]{4,40}$")
    self.assertRegex(fields["version.timestamp"], r"^\d{14}$")
    ts = fields["version.timestamp"]
    self.assertTrue(2020 <= int(ts[0:4]) <= 2100)
    self.assertTrue(1 <= int(ts[4:6]) <= 12)
    self.assertTrue(1 <= int(ts[6:8]) <= 31)
    self.assertTrue(0 <= int(ts[8:10]) <= 23)
    self.assertTrue(0 <= int(ts[10:12]) <= 59)
    self.assertTrue(0 <= int(ts[12:14]) <= 59)

  def test_format_json_emits_full_tree(self):
    """--format=json emits the full tree as JSON with the same fields."""
    output = self.run_cmd("fim-version", "--format=json")
    parsed = json.loads(output)
    version = parsed["version"]
    self.assertRegex(version["tag"], r"^v\d+\.\d+\.\d+$")
    self.assertRegex(version["commit"], r"^[0-9a-fA-F]{4,40}$")
    self.assertRegex(version["timestamp"], r"^\d{14}$")
    self.assertIn("root", version)
    self.assertIn("dependencies", version)
    self.assertIsInstance(version["dependencies"], dict)
    self.assertGreater(len(version["dependencies"]), 0)
