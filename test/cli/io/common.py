#!/bin/python3
"""
Shared helpers for exact-I/O tests.

Every assertion is byte-exact against the spec. Stdout / stderr are compared
unstripped via run_cmd_raw. Errors that include a source-line number are matched
with a single regex pattern (file::line wildcarded, message literal) so that
tests stay stable across refactors that shift line numbers.
"""

import re


def assert_silent_success(test, out, err, code):
  """Assert the command produced no output and exited 0."""
  test.assertEqual(out, "")
  test.assertEqual(err, "")
  test.assertEqual(code, 0)


def assert_parser_error(test, out, err, code, msg):
  """Assert a parser error: stdout exactly empty, stderr is the originating
  message followed by any number of Pop-propagated intermediate lines, then
  the executor's "Could not parse arguments" line and the boot terminator.
  Exit code 125."""
  test.assertEqual(out, "")
  test.assertEqual(code, 125)
  pattern = (
    r"^C::[A-Za-z0-9_.]+::\d+::" + re.escape(msg) + r"\n"
    r"(?:[CE]::[A-Za-z0-9_.]+::\d+::.*\n)*"
    r"C::executor\.hpp::\d+::Could not parse arguments\n"
    r"C::boot\.cpp::\d+::The program exited with an error\n$"
  )
  test.assertRegex(err, pattern)


def assert_runtime_error(test, out, err, code, msg):
  """Assert a runtime (executor-stage) error: stdout exactly empty, stderr
  matches the error chain originating from anywhere except the parser, with
  the given originating message; exit code 125."""
  test.assertEqual(out, "")
  test.assertEqual(code, 125)
  pattern = (
    r"^(?:[DIWEC]::[A-Za-z0-9_.]+::\d+::.*\n)*"
    r"C::[A-Za-z0-9_.]+::\d+::" + re.escape(msg) + r"\n"
    r"(?:[CE]::[A-Za-z0-9_.]+::\d+::.*\n)*"
    r"C::boot\.cpp::\d+::The program exited with an error\n$"
  )
  test.assertRegex(err, pattern)
