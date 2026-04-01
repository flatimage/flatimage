#!/bin/python3
"""
Shared helper functions for CLI tests.
"""

from cli.test_runner import run_cmd


def init_debian(file_image):
  """Initialize a debian root for tests that need container access"""
  out, err, code = run_cmd(file_image, "fim-root", "builder",
                            "--from", "debian:bookworm", "install", "bash")
  assert code == 0, f"Failed to init debian root: {err}"


def init_alpine(file_image):
  """Initialize an alpine root for tests that need container access"""
  out, err, code = run_cmd(file_image, "fim-root", "builder",
                            "--from", "alpine:v3.21", "install", "busybox", "alpine-release")
  assert code == 0, f"Failed to init alpine root: {err}"
