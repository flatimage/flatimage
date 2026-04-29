#!/bin/python3
"""Exact I/O tests for fim-help (stdout / stderr / exit code)."""

from cli.test_base import TestBase
from cli.test_runner import run_cmd_raw
from cli.io.common import assert_parser_error


class TestIoFimHelp(TestBase):
  """Per-spec exact I/O for fim-help."""

  # ----------------------------------------------------------- invalid topic

  def test_invalid_topic(self):
    out, err, code = run_cmd_raw(self.file_image, "fim-help", "garbage")
    assert_parser_error(self, out, err, code,
      "Invalid argument for help command: garbage")
