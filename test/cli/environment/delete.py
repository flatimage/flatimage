#!/bin/python3
"""
Test suite for fim-env del command.
"""

import os
from .common import EnvTestBase
from cli.test_runner import run_cmd

class TestFimEnvDel(EnvTestBase):
  """
  Tests for fim-env del command - deleting specific environment variables.
  """

  # === Delete Operation Tests ===

  def test_variable_deletion(self):
    """Test deleting environment variables."""
    # No variables
    out,err,code = run_cmd(self.file_image, "fim-env", "del")
    self.assertEqual(out, "")
    self.assertIn("Missing arguments for 'del'", err)
    self.assertEqual(code, 125)
    # Multiple variables
    out,err,code = run_cmd(self.file_image, "fim-env", "set", "IMADE=THIS", "NO=IDID", "TEST=ME")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    out,err,code = run_cmd(self.file_image, "fim-env", "list")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    lines = out.splitlines()
    self.assertEqual(len(lines), 6)
    # Deleted 2 variables
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out,err,code = run_cmd(self.file_image, "fim-env", "del", "IMADE", "NO", env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Erase key 'IMADE'", err)
    self.assertIn("Erase key 'NO'", err)
    self.assertEqual(code, 0)
    out,err,code = run_cmd(self.file_image, "fim-env", "list")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    lines = out.splitlines()
    self.assertEqual(len(lines), 2)
    self.assertEqual(lines[0], "env.list.0.name=TEST")
    self.assertEqual(lines[1], "env.list.0.value=ME")
    # Deleted all variables
    out,err,code = run_cmd(self.file_image, "fim-env", "del", "TEST", env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Erase key 'TEST'", err)
    self.assertEqual(code, 0)
    out,err,code = run_cmd(self.file_image, "fim-env", "list")
    lines = out.splitlines()
    self.assertEqual(len(lines), 0)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
