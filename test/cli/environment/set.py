#!/bin/python3
"""
Test suite for fim-env set command.
"""

from .common import EnvTestBase
from cli.test_runner import run_cmd

class TestFimEnvSet(EnvTestBase):
  """
  Tests for fim-env set command - replacing all environment variables.
  """

  # === Set Operation Tests ===

  def test_variable_set(self):
    """Test replacing all environment variables."""
    # No variables
    out,err,code = run_cmd(self.file_image, "fim-env", "set")
    self.assertEqual(out, "")
    self.assertIn("Missing arguments for 'set'", err)
    self.assertEqual(code, 125)
    # Multiple variables
    run_cmd(self.file_image, "fim-env", "add", "HELLO=WORLD", "TEST=ME")
    run_cmd(self.file_image, "fim-env", "set", "IMADE=THIS", "NO=IDID")
    out,err,code = run_cmd(self.file_image, "fim-env", "list")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    lines = out.splitlines()
    self.assertEqual(len(lines), 4)
    self.assertEqual(lines[0], "env.list.0.name=IMADE")
    self.assertEqual(lines[1], "env.list.0.value=THIS")
    self.assertEqual(lines[2], "env.list.1.name=NO")
    self.assertEqual(lines[3], "env.list.1.value=IDID")

  def test_invalid_set_keeps_the_stored_variables(self):
    """A set carrying a token with no '=' fails without touching the stored set."""
    run_cmd(self.file_image, "fim-env", "add", "HELLO=WORLD", "TEST=ME")
    # One token lacks '=', so the whole set is refused.
    out,err,code = run_cmd(self.file_image, "fim-env", "set", "KEEP=THIS", "BADTOKEN")
    self.assertEqual(out, "")
    self.assertIn("Variable assignment 'BADTOKEN' is invalid", err)
    self.assertEqual(code, 125)
    # The variables from before the failed set are still there, unchanged.
    out,err,code = run_cmd(self.file_image, "fim-env", "list")
    self.assertEqual(code, 0)
    lines = out.splitlines()
    self.assertEqual(lines, [
      "env.list.0.name=HELLO",
      "env.list.0.value=WORLD",
      "env.list.1.name=TEST",
      "env.list.1.value=ME",
    ])
