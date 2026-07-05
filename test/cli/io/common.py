#!/bin/python3
"""
Shared helpers for exact-I/O tests.

Every assertion is byte-exact against the spec. Stdout / stderr are compared
unstripped via run_cmd_raw. Fatal errors are printed once by the boot binary
as the native anyhow rendering: the outermost message first, then the
`Caused by:` list with the originating message innermost (last). Causes are
numbered only when there are two or more; a `.context()` origin may carry
deeper library causes below it; with FIM_DEBUG=1 the rendering ends with a
native `Stack backtrace:` section.
"""

import re


def assert_silent_success(test, out, err, code):
  """Assert the command produced no output and exited 0."""
  test.assertEqual(out, "")
  test.assertEqual(err, "")
  test.assertEqual(code, 0)


def assert_parser_error(test, out, err, code, msg):
  """Assert a parser error: stdout exactly empty; stderr is the boot
  terminator's rendering with the executor's "Could not parse arguments"
  context above the originating message. Exit code 125."""
  test.assertEqual(out, "")
  test.assertEqual(code, 125)
  pattern = (
    r"^Error: The program exited with an error\n\nCaused by:\n"
    r"(?:    (?:\d+: )?.*\n)*"
    r"    (?:\d+: )?Could not parse arguments\n"
    r"(?:    (?:\d+: )?.*\n)*"
    r"    (?:\d+: )?" + re.escape(msg) + r"\n"
    r"(?:    (?:\d+: )?.*\n)*"
    r"(?:\nStack backtrace:\n[\s\S]*)?$"
  )
  test.assertRegex(err, pattern)


def assert_runtime_error(test, out, err, code, msg):
  """Assert a runtime (executor-stage) error: stdout exactly empty; stderr may
  carry log lines from the launch path, then the boot terminator's rendering
  containing the originating message among the causes. Exit code 125."""
  test.assertEqual(out, "")
  test.assertEqual(code, 125)
  pattern = (
    r"^(?:(?:ERROR|WARN|INFO|DEBUG): .*\n)*"
    r"Error: The program exited with an error\n\nCaused by:\n"
    r"(?:    (?:\d+: )?.*\n)*"
    r"    (?:\d+: )?" + re.escape(msg) + r"\n"
    r"(?:    (?:\d+: )?.*\n)*"
    r"(?:\nStack backtrace:\n[\s\S]*)?$"
  )
  test.assertRegex(err, pattern)
