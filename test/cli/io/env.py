#!/bin/python3
"""Exact I/O tests for fim-env (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error


class TestIoFimEnv(TestBase):
  """Per-spec exact I/O for fim-env (add / del / set / list / clear).

  Env values containing $VAR references would be expanded by ns_env::expand on
  list — tests use literal values without $ to keep output deterministic.
  """

  # ----------------------------------------------------------- list

  def test_list_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_empty_format_json(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list", "--format=json")
    self.assertEqual(out, "{}\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- add

  def test_add_silent_single(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello")
    assert_silent_success(self, out, err, code)

  def test_add_silent_multi(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-env", "add", "APP_NAME=hello", "FOO=bar"
    )
    assert_silent_success(self, out, err, code)

  def test_list_after_add_single(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.APP_NAME=hello\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_multi(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello", "FOO=bar")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.APP_NAME=hello\nenv.FOO=bar\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_format_json(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello", "FOO=bar")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list", "--format=json")
    self.assertEqual(
      out,
      '{\n  "env": {\n    "APP_NAME": "hello",\n    "FOO": "bar"\n  }\n}\n'
    )
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_value_with_equals(self):
    """Values may contain '=' — only the FIRST '=' separates key from value."""
    run_cmd_raw(self.file_image, "fim-env", "add", "ARGS=--key=value --flag")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.ARGS=--key=value --flag\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_value_with_spaces(self):
    """Values containing spaces survive wordexp's field-splitting on list."""
    run_cmd_raw(self.file_image, "fim-env", "add", "JAVA_OPTS=-Xmx2g -Xms512m")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.JAVA_OPTS=-Xmx2g -Xms512m\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- set

  def test_set_silent(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "set", "X=1")
    assert_silent_success(self, out, err, code)

  def test_set_replaces(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello", "FOO=bar")
    run_cmd_raw(self.file_image, "fim-env", "set", "ONLY=here")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.ONLY=here\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- del

  def test_del_silent_existing(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "del", "APP_NAME")
    assert_silent_success(self, out, err, code)

  def test_del_missing_emits_warning(self):
    """Deleting a key that isn't there is a warning (W::), not silent."""
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "del", "NOT_THERE")
    self.assertEqual(out, "")
    self.assertEqual(code, 0)
    self.assertRegex(err, r"^W::env\.hpp::\d+::Key 'NOT_THERE' not found for deletion\n$")

  def test_list_after_del(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello", "FOO=bar")
    run_cmd_raw(self.file_image, "fim-env", "del", "APP_NAME")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.FOO=bar\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- clear

  def test_clear_silent(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "clear")
    assert_silent_success(self, out, err, code)

  def test_list_after_clear(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello", "FOO=bar")
    run_cmd_raw(self.file_image, "fim-env", "clear")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-env")
    assert_parser_error(self, out, err, code,
      "Missing op for 'fim-env' (add,del,list,set,clear)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "garbage")
    assert_parser_error(self, out, err, code, "Invalid env operation")

  def test_add_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "add")
    assert_parser_error(self, out, err, code, "Missing arguments for 'add'")

  def test_add_invalid_format(self):
    """Entries without '=' are rejected."""
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "add", "no_equals_sign")
    self.assertEqual(out, "")
    self.assertEqual(code, 125)
    self.assertRegex(err,
      r"^C::env\.hpp::\d+::Variable assignment 'no_equals_sign' is invalid\n"
      r"(?:[CE]::[A-Za-z0-9_.]+::\d+::.*\n)*"
      r"C::boot\.cpp::\d+::The program exited with an error\n$")

  def test_list_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-env list: ['garbage',]")
