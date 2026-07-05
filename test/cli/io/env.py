#!/bin/python3
"""Exact I/O tests for fim-env (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error, assert_runtime_error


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
    self.assertEqual(out, "[]\n")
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
    self.assertEqual(out, "env.list.0.name=APP_NAME\nenv.list.0.value=hello\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_multi(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello", "FOO=bar")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(
      out,
      "env.list.0.name=APP_NAME\nenv.list.0.value=hello\nenv.list.1.name=FOO\nenv.list.1.value=bar\n"
    )
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_format_json(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello", "FOO=bar")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list", "--format=json")
    self.assertEqual(
      out,
      '[\n  {\n    "name": "APP_NAME",\n    "value": "hello"\n  },\n'
      '  {\n    "name": "FOO",\n    "value": "bar"\n  }\n]\n'
    )
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_value_with_equals(self):
    """Values may contain '=' — only the FIRST '=' separates key from value."""
    run_cmd_raw(self.file_image, "fim-env", "add", "ARGS=--key=value --flag")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.list.0.name=ARGS\nenv.list.0.value=--key=value --flag\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_value_with_spaces(self):
    """Values containing spaces survive wordexp's field-splitting on list."""
    run_cmd_raw(self.file_image, "fim-env", "add", "JAVA_OPTS=-Xmx2g -Xms512m")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.list.0.name=JAVA_OPTS\nenv.list.0.value=-Xmx2g -Xms512m\n")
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
    self.assertEqual(out, "env.list.0.name=ONLY\nenv.list.0.value=here\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- del

  def test_del_silent_existing(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "del", "APP_NAME")
    assert_silent_success(self, out, err, code)

  def test_del_missing_is_a_runtime_error(self):
    """Deleting a key that isn't there is an error; the store stays intact."""
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "del", "NOT_THERE")
    assert_runtime_error(self, out, err, code, "Key 'NOT_THERE' not found for deletion")

  def test_del_is_atomic_when_any_key_is_missing(self):
    """A variadic del with one missing key deletes nothing."""
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "del", "APP_NAME", "NOT_THERE")
    assert_runtime_error(self, out, err, code, "Key 'NOT_THERE' not found for deletion")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.list.0.name=APP_NAME\nenv.list.0.value=hello\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_del(self):
    run_cmd_raw(self.file_image, "fim-env", "add", "APP_NAME=hello", "FOO=bar")
    run_cmd_raw(self.file_image, "fim-env", "del", "APP_NAME")
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list")
    self.assertEqual(out, "env.list.0.name=FOO\nenv.list.0.value=bar\n")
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
    assert_runtime_error(self, out, err, code,
      "Variable assignment 'no_equals_sign' is invalid")

  def test_list_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-env", "list", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-env list: ['garbage',]")
