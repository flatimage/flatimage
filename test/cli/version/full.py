#!/bin/python3

import re
import json
from .common import VersionTestBase
from cli.test_runner import run_cmd

class TestFimVersionFull(VersionTestBase):
  """Test suite for fim-version full command"""

  def test_version_full(self):
    """Test full version output with JSON metadata"""
    re_commit = re.compile("""[A-Za-z0-9]+""")
    re_version = re.compile(r"""v\d+\.\d+\.\d+|continuous""")
    out,err,code = run_cmd(self.file_image, "fim-version", "full")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    parsed = json.loads(out)
    self.assertEqual(len(re_commit.findall(parsed["COMMIT"])), 1)
    self.assertIn("ROOT_ACTIVE", parsed)
    timestamp = parsed["TIMESTAMP"]
    self.assertEqual(len(timestamp), 14)
    self.assertTrue(2020 <= int(timestamp[0:4]) <= 2100)
    self.assertTrue(1 <= int(timestamp[4:6]) <= 12)
    self.assertTrue(1 <= int(timestamp[6:8]) <= 31)
    self.assertTrue(0 <= int(timestamp[8:10]) <= 23)
    self.assertTrue(0 <= int(timestamp[10:12]) <= 59)
    self.assertTrue(0 <= int(timestamp[12:14]) <= 59)
    self.assertEqual(len(re_version.findall(parsed["VERSION"])), 1)
