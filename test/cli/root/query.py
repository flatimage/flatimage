#!/bin/python3

import subprocess
import os
from cli.root.common import RootTestBase


class TestFimRootQuery(RootTestBase):
  """Test fim-root query command (passthrough to package resolver)"""

  def test_query_count_from_stdin(self):
    """Test that query reads SQL from stdin via '-' and returns a numeric line (network-dependent)"""
    result = subprocess.run(
        [self.file_image, "fim-root", "builder", "--from", "alpine:v3.21", "query", "-"]
      , input="SELECT count(*) FROM packages"
      , stdout=subprocess.PIPE
      , stderr=subprocess.PIPE
      , text=True
      , env=os.environ.copy()
    )
    self.assertEqual(result.returncode, 0, f"stderr: {result.stderr}")
    # Output is the dotted KEY=VALUE plain form, e.g. 'query.0.count(*)=25397';
    # the count is the value after '='. Expect at least one numeric value.
    values = [line.split("=", 1)[1].strip() for line in result.stdout.splitlines() if "=" in line]
    self.assertTrue(any(v.isdigit() for v in values),
                    f"no numeric count value found in: {result.stdout!r}")

  def test_query_requires_from(self):
    """Test that query without --from fails"""
    result = subprocess.run(
        [self.file_image, "fim-root", "builder", "query", "-"]
      , input="SELECT 1"
      , stdout=subprocess.PIPE
      , stderr=subprocess.PIPE
      , text=True
      , env=os.environ.copy()
    )
    self.assertNotEqual(result.returncode, 0)
