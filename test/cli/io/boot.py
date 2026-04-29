#!/bin/python3
"""Exact I/O tests for fim-boot (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_silent_success, assert_parser_error


class TestIoFimBoot(TestBase):
  """Per-spec exact I/O for fim-boot (set / show / clear).

  Default boot has no program → executor falls back to "bash" with no args.
  """

  # ----------------------------------------------------------- show

  def test_show_default(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "show")
    self.assertEqual(out, "boot.program=bash\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_default_format_plain(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "show", "--format=plain")
    self.assertEqual(out, "boot.program=bash\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_default_format_json(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "show", "--format=json")
    self.assertEqual(out, '{\n  "boot": {\n    "program": "bash"\n  }\n}\n')
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- set

  def test_set_program_only_silent(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "set", "/bin/sh")
    assert_silent_success(self, out, err, code)

  def test_set_with_args_silent(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "set", "/bin/sh", "-c", "echo hi")
    assert_silent_success(self, out, err, code)

  def test_show_after_set_program_only(self):
    run_cmd_raw(self.file_image, "fim-boot", "set", "/bin/sh")
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "show")
    self.assertEqual(out, "boot.program=/bin/sh\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_after_set_with_args(self):
    run_cmd_raw(self.file_image, "fim-boot", "set", "/bin/sh", "-c", "echo hi")
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "show")
    self.assertEqual(out, "boot.args.0=-c\nboot.args.1=echo hi\nboot.program=/bin/sh\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_show_after_set_with_args_json(self):
    run_cmd_raw(self.file_image, "fim-boot", "set", "/bin/sh", "-c", "echo hi")
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "show", "--format=json")
    expected = (
      '{\n'
      '  "boot": {\n'
      '    "args": [\n'
      '      "-c",\n'
      '      "echo hi"\n'
      '    ],\n'
      '    "program": "/bin/sh"\n'
      '  }\n'
      '}\n'
    )
    self.assertEqual(out, expected)
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- clear

  def test_clear_silent(self):
    run_cmd_raw(self.file_image, "fim-boot", "set", "/bin/sh", "-c", "echo hi")
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "clear")
    assert_silent_success(self, out, err, code)

  def test_show_after_clear(self):
    run_cmd_raw(self.file_image, "fim-boot", "set", "/bin/sh", "-c", "echo hi")
    run_cmd_raw(self.file_image, "fim-boot", "clear")
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "show")
    self.assertEqual(out, "boot.program=bash\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  # ----------------------------------------------------------- error paths

  def test_no_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-boot")
    assert_parser_error(self, out, err, code,
      "Missing op for 'fim-boot' (<set|show|clear>)")

  def test_invalid_op(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "garbage")
    assert_parser_error(self, out, err, code, "Invalid boot operation")

  def test_set_no_program(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "set")
    assert_parser_error(self, out, err, code, "Missing program for 'set' operation")

  def test_show_trailing_args(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-boot", "show", "garbage")
    assert_parser_error(self, out, err, code,
      "Trailing arguments for fim-boot show: ['garbage',]")
