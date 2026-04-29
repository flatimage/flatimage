#!/bin/python3
"""Exact I/O tests for fim-recipe (stdout / stderr / exit code).

Happy-path verbs (fetch, info, install) require a configured root and network
access. These tests cover only the no-root paths and parser error paths;
end-to-end behavior is covered by test/cli/recipe/.
"""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_parser_error


class TestIoFimRecipe(TestBase):
  """Per-spec exact I/O for fim-recipe parser errors and no-root runtime errors."""

  # ----------------------------------------------------------- no-root

  def test_info_no_root(self):
    """fim-recipe info requires a configured root system."""
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "info", "gpu")
    self.assertEqual(out, "")
    self.assertEqual(code, 125)
    self.assertRegex(err,
      r"^C::executor\.hpp::\d+::No root system configured\. Use 'fim-root init' first\.\n"
      r"C::boot\.cpp::\d+::The program exited with an error\n$")

  def test_install_no_root(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "install", "gpu")
    self.assertEqual(out, "")
    self.assertEqual(code, 125)
    self.assertRegex(err,
      r"^C::executor\.hpp::\d+::No root system configured for recipe install\n"
      r"C::boot\.cpp::\d+::The program exited with an error\n$")

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe")
    assert_parser_error(self, out, err, code,
      "Missing op for 'fim-recipe' (<fetch|info|install|list>)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "garbage")
    assert_parser_error(self, out, err, code, "Invalid recipe operation")

  def test_info_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "info")
    assert_parser_error(self, out, err, code, "Missing recipes for 'info'")

  def test_install_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "install")
    assert_parser_error(self, out, err, code, "Missing recipes for 'install'")

  def test_list_empty_default(self):
    """fim-recipe list on a fresh image (no recipes cached) is silent."""
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_empty_format_json(self):
    """fim-recipe list with --format=json on a fresh image emits an empty object."""
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "list", "--format=json")
    self.assertEqual(out, "{}\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "list", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-recipe list: ['garbage',]")
