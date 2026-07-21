#!/bin/python3

import os
import unittest
from .common import OptionsTestBase
from cli.test_runner import run_cmd
from cli.test_helpers import init_debian


class TestFimOptionsEnv(OptionsTestBase):
  """Test FIM_OPTIONS env-var override behavior.

  The env var overrides the persistent slot per invocation.
  Format: colon-separated option names, e.g. FIM_OPTIONS=casefold:notify.
  Empty string ("FIM_OPTIONS=") is an explicit empty active set.
  An unknown token aborts the invocation.
  """

  # Lightweight: env-var parsing and persistent-state isolation

  def test_env_does_not_modify_persistent(self):
    """Env override must not write to the persistent slot"""
    env = {**os.environ, "FIM_OPTIONS": "casefold:notify"}
    out, err, code = run_cmd(self.file_image, "fim-options", "list", env=env)
    self.assertEqual(code, 0)
    self.assertEqual(out, "")
    out, _, _ = run_cmd(self.file_image, "fim-options", "list")
    self.assertEqual(out, "")

  def test_env_colon_separator(self):
    """FIM_OPTIONS=casefold:notify must parse without error"""
    env = {**os.environ, "FIM_OPTIONS": "casefold:notify"}
    _, err, code = run_cmd(self.file_image, "fim-options", "list", env=env)
    self.assertEqual(code, 0)
    self.assertEqual(err, "")

  def test_env_empty_string(self):
    """FIM_OPTIONS='' (explicit empty) must parse without error"""
    env = {**os.environ, "FIM_OPTIONS": ""}
    _, err, code = run_cmd(self.file_image, "fim-options", "list", env=env)
    self.assertEqual(code, 0)
    self.assertEqual(err, "")

  def test_env_unknown_token_rejected(self):
    """An unknown token in FIM_OPTIONS aborts with an error"""
    env = {**os.environ, "FIM_OPTIONS": "foo:casefold:bar"}
    out, err, code = run_cmd(self.file_image, "fim-options", "list", env=env)
    self.assertEqual(out, "")
    self.assertIn('invalid FIM_OPTIONS token "foo"', err)
    self.assertEqual(code, 125)

  # Functional: env override changes runtime casefold behavior

  def test_env_enables_casefold_with_empty_persistent(self):
    """FIM_OPTIONS=casefold enables casefold even when persistent is empty"""
    init_debian(self.file_image)
    env = {**os.environ, "FIM_OPTIONS": "casefold"}
    _, _, code = run_cmd(self.file_image, "fim-exec", "mkdir", "-p", "/casefold-test/foo", env=env)
    self.assertEqual(code, 0)
    out, _, code = run_cmd(self.file_image, "fim-exec", "stat", "/casefold-test/FOO", env=env)
    self.assertEqual(code, 0)
    self.assertIn("FOO", out)

  def test_env_disables_casefold_with_persistent_set(self):
    """FIM_OPTIONS='' (empty) disables casefold even when persistent has it"""
    init_debian(self.file_image)
    _, _, code = run_cmd(self.file_image, "fim-options", "set", "casefold")
    self.assertEqual(code, 0)
    env = {**os.environ, "FIM_OPTIONS": ""}
    _, _, code = run_cmd(self.file_image, "fim-exec", "mkdir", "-p", "/casefold-test/foo", env=env)
    self.assertEqual(code, 0)
    _, err, code = run_cmd(self.file_image, "fim-exec", "stat", "/casefold-test/FOO", env=env)
    self.assertNotEqual(code, 0)
    self.assertIn("No such file or directory", err)

  def test_unset_env_uses_persistent(self):
    """Without FIM_OPTIONS set, persistent slot dictates behavior"""
    init_debian(self.file_image)
    _, _, code = run_cmd(self.file_image, "fim-options", "set", "casefold")
    self.assertEqual(code, 0)
    _, _, code = run_cmd(self.file_image, "fim-exec", "mkdir", "-p", "/casefold-test/foo")
    self.assertEqual(code, 0)
    out, _, code = run_cmd(self.file_image, "fim-exec", "stat", "/casefold-test/FOO")
    self.assertEqual(code, 0)
    self.assertIn("FOO", out)
