#!/bin/python3
"""Exact I/O tests for fim-bind (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error


class TestIoFimBind(TestBase):
  """Per-spec exact I/O for fim-bind (add / del / set / list / clear)."""

  # ----------------------------------------------------------- list

  def test_list_empty_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_empty_format_json(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "list", "--format=json")
    self.assertEqual(out, '{\n  "bind": []\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- add

  def test_add_silent_single(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "add", "/tmp:/host_tmp:rw")
    assert_silent_success(self, out, err, code)

  def test_add_silent_multi(self):
    out, err, code = run_cmd_raw(
      self.file_image, "fim-bind", "add", "/tmp:/host_tmp:rw", "/etc:/host_etc:ro"
    )
    assert_silent_success(self, out, err, code)

  def test_list_after_add_single(self):
    run_cmd_raw(self.file_image, "fim-bind", "add", "/tmp:/host_tmp:rw")
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "list")
    self.assertEqual(out, "bind.0.dst=/host_tmp\nbind.0.src=/tmp\nbind.0.type=rw\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_multi(self):
    run_cmd_raw(
      self.file_image, "fim-bind", "add", "/tmp:/host_tmp:rw", "/etc:/host_etc:ro"
    )
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "list")
    expected = (
      "bind.0.dst=/host_tmp\nbind.0.src=/tmp\nbind.0.type=rw\n"
      "bind.1.dst=/host_etc\nbind.1.src=/etc\nbind.1.type=ro\n"
    )
    self.assertEqual(out, expected)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_after_add_format_json(self):
    run_cmd_raw(self.file_image, "fim-bind", "add", "/tmp:/host_tmp:rw")
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "list", "--format=json")
    expected = (
      '{\n'
      '  "bind": [\n'
      '    {\n'
      '      "dst": "/host_tmp",\n'
      '      "src": "/tmp",\n'
      '      "type": "rw"\n'
      '    }\n'
      '  ]\n'
      '}\n'
    )
    self.assertEqual(out, expected)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- set

  def test_set_silent(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "set", "/tmp:/host_tmp:rw")
    assert_silent_success(self, out, err, code)

  def test_set_replaces(self):
    run_cmd_raw(
      self.file_image, "fim-bind", "add", "/tmp:/host_tmp:rw", "/etc:/host_etc:ro"
    )
    run_cmd_raw(self.file_image, "fim-bind", "set", "/var:/host_var:dev")
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "list")
    self.assertEqual(out, "bind.0.dst=/host_var\nbind.0.src=/var\nbind.0.type=dev\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- del

  def test_del_silent_existing(self):
    run_cmd_raw(self.file_image, "fim-bind", "add", "/tmp:/host_tmp:rw")
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "del", "0")
    assert_silent_success(self, out, err, code)

  def test_del_missing_emits_warning(self):
    """Deleting a missing index is a warning (W::), not silent."""
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "del", "0")
    self.assertEqual(out, "")
    self.assertEqual(code, 0)
    self.assertRegex(err, r"^W::bind\.hpp::\d+::No element with index '0' found\n$")

  def test_list_after_del_reindexes(self):
    """After del, remaining binds get reindexed contiguously from 0."""
    run_cmd_raw(
      self.file_image, "fim-bind", "add",
      "/tmp:/host_tmp:rw", "/etc:/host_etc:ro", "/var:/host_var:dev"
    )
    run_cmd_raw(self.file_image, "fim-bind", "del", "1")
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "list")
    expected = (
      "bind.0.dst=/host_tmp\nbind.0.src=/tmp\nbind.0.type=rw\n"
      "bind.1.dst=/host_var\nbind.1.src=/var\nbind.1.type=dev\n"
    )
    self.assertEqual(out, expected)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- clear

  def test_clear_silent(self):
    run_cmd_raw(self.file_image, "fim-bind", "add", "/tmp:/host_tmp:rw")
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "clear")
    assert_silent_success(self, out, err, code)

  def test_list_after_clear(self):
    run_cmd_raw(
      self.file_image, "fim-bind", "add", "/tmp:/host_tmp:rw", "/etc:/host_etc:ro"
    )
    run_cmd_raw(self.file_image, "fim-bind", "clear")
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind")
    assert_parser_error(self, out, err, code,
      "Missing op for 'fim-bind' command (add,clear,del,list,set)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "garbage")
    assert_parser_error(self, out, err, code, "Invalid bind operation")

  def test_add_no_arg(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "add")
    assert_parser_error(self, out, err, code,
      "'add' requires at least one binding (<src>:<dst>:<mode>)")

  def test_add_invalid_token_one_colon(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "add", "/tmp:/host_tmp")
    assert_parser_error(self, out, err, code,
      "Invalid binding '/tmp:/host_tmp' — expected <src>:<dst>:<mode>")

  def test_add_invalid_mode(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "add", "/tmp:/host_tmp:garbage")
    assert_parser_error(self, out, err, code, "Invalid bind type")

  def test_del_non_numeric(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "del", "abc")
    assert_parser_error(self, out, err, code, "Index argument for 'del' is not a number")

  def test_list_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-bind", "list", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-bind list: ['garbage',]")
