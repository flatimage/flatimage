#!/bin/python3
"""Exact I/O tests for fim-root (stdout / stderr / exit code).

`fim-root builder` delegates to the external flatroot binary (passthrough).
These tests cover only the in-process subcommands (system list/use/show) and
parser error paths. flatroot delegation tests live under test/cli/root/.
"""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error


class TestIoFimRoot(TestBase):
  """Per-spec exact I/O for fim-root (system subcommands + parser errors)."""

  # ----------------------------------------------------------- system list

  def test_system_list_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-root", "system", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_system_list_empty_format_json(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-root", "system", "list", "--format=json"
    )
    self.assertEqual(out, '{\n  "root": []\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- system show

  def test_system_show_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-root", "system", "show")
    self.assertEqual(out, "root=\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_system_show_empty_format_json(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-root", "system", "show", "--format=json"
    )
    self.assertEqual(out, '{\n  "root": ""\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- system use

  def test_system_use_nonexistent(self):
    """Using a non-existent root: runtime error, exact stderr terminator."""
    out, err, code = run_cmd_raw(
      self.file_image, "fim-root", "system", "use", "nonexistent"
    )
    self.assertEqual(out, "")
    self.assertEqual(code, 125)
    self.assertRegex(err,
      r"^C::executor\.hpp::\d+::Root 'nonexistent' does not exist\n"
      r"C::boot\.cpp::\d+::The program exited with an error\n$")

  # ----------------------------------------------------------- error paths

  def test_no_subcommand(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-root")
    assert_parser_error(self, out, err, code,
      "Missing subcommand for fim-root (builder,system). See fim-help root")

  def test_invalid_subcommand(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-root", "garbage")
    assert_parser_error(self, out, err, code, "Invalid root subcommand")

  def test_system_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-root", "system")
    assert_parser_error(self, out, err, code,
      "Missing op for 'fim-root system' (list,use,show)")

  def test_system_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-root", "system", "garbage")
    assert_parser_error(self, out, err, code, "Invalid system operation")

  def test_system_use_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-root", "system", "use")
    assert_parser_error(self, out, err, code,
      "'fim-root system use' takes exactly one argument: <name>")

  def test_system_list_trailing_args(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-root", "system", "list", "garbage"
    )
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-root system list: ['garbage',]")

  def test_system_show_trailing_args(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-root", "system", "show", "garbage"
    )
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-root system show: ['garbage',]")
