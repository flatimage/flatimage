#!/bin/python3

import os

from cli.io.common import assert_runtime_error
from cli.root.common import RootTestBase
from cli.test_runner import run_cmd, run_cmd_raw


class TestFimRootOverride(RootTestBase):
  """Test `FIM_ROOT` as an override for the active root"""

  def env_with_root(self, value):
    """A copy of the environment carrying `FIM_ROOT`"""
    env = os.environ.copy()
    env["FIM_ROOT"] = value
    return env

  def test_override_selects_the_root_for_one_launch(self):
    """A launch carrying `FIM_ROOT` runs on that root"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.use_root("debian-bookworm")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    # The container runs on the root the variable names
    out, err, code = run_cmd(
      self.file_image, "fim-exec", "cat", "/etc/alpine-release",
      env=self.env_with_root("alpine-v3.21")
    )
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("3.21", out)
    # The instance's record follows the override
    out, err, code = run_cmd(
      self.file_image, "fim-exec", "sh", "-c", "echo $FIM_ROOT_ACTIVE",
      env=self.env_with_root("alpine-v3.21")
    )
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "alpine-v3.21")

  def test_override_leaves_the_stored_active_root(self):
    """The stored active root is unchanged by a launch's override"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.use_root("debian-bookworm")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(
      self.file_image, "fim-exec", "true",
      env=self.env_with_root("alpine-v3.21")
    )
    self.assertEqual(code, 0)
    # `show` and `list` still report the stored root
    out, err, code = self.show_active()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "root.system.show=debian-bookworm")
    roots = self.get_roots()
    self.assertTrue(roots["debian-bookworm"])
    self.assertFalse(roots["alpine-v3.21"])

  def test_precedence_across_the_three_sources(self):
    """The three sources resolve in order: process environment, stored entry, active root"""
    self.init_root("debian:bookworm", "bash")
    self.init_root("alpine:v3.21", "busybox", "alpine-release")
    out, err, code = self.use_root("debian-bookworm")
    self.assertEqual(code, 0)
    # The active root alone decides
    out, err, code = self.exec_cmd("cat", "/etc/os-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("ID=debian", out)
    # The stored entry outranks the active root
    out, err, code = run_cmd(self.file_image, "fim-env", "add", "FIM_ROOT=alpine-v3.21")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = self.exec_cmd("cat", "/etc/alpine-release")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("3.21", out)
    # The process environment outranks the stored entry
    out, err, code = run_cmd(
      self.file_image, "fim-exec", "cat", "/etc/os-release",
      env=self.env_with_root("debian-bookworm")
    )
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("ID=debian", out)
    # Neither the stored entry nor the active root was overwritten
    out, err, code = self.show_active()
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertEqual(out, "root.system.show=debian-bookworm")
    out, err, code = run_cmd(self.file_image, "fim-env", "list")
    self.assertEqual(code, 0)
    self.assertIn("env.list.0.value=alpine-v3.21", out)

  def test_resolved_root_is_reported(self):
    """`version.root` reports the root the instance resolved"""
    out, err, code = run_cmd(
      self.file_image, "fim-version", "--format=plain",
      env=self.env_with_root("alpine-v3.21")
    )
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    self.assertIn("version.root=alpine-v3.21", out)

  def test_empty_environment_variable_is_refused(self):
    """An empty `FIM_ROOT` in the process environment is refused"""
    out, err, code = run_cmd_raw(
      self.file_image, "fim-version",
      env=self.env_with_root("")
    )
    assert_runtime_error(self, out, err, code, "FIM_ROOT is set but empty")

  def test_empty_stored_entry_is_refused(self):
    """An empty stored `FIM_ROOT` entry is refused"""
    out, err, code = run_cmd(self.file_image, "fim-env", "add", "FIM_ROOT=")
    self.assertEqual(code, 0)
    self.assertEqual(err, "")
    out, err, code = run_cmd_raw(self.file_image, "fim-version")
    assert_runtime_error(self, out, err, code, "Stored FIM_ROOT is set but empty")
