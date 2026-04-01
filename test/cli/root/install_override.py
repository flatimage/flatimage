#!/bin/python3

import os
import shutil
from pathlib import Path
from cli.root.common import RootTestBase
from cli.test_runner import run_cmd


class TestFimRootInstallOverride(RootTestBase):
  """Test that -o / --output is rejected on fim-root builder install.

  The whole point of fim-root builder install is to land the root under
  the FlatImage managed data directory so that `system list/set/show`,
  the overlay/layer stack, and the reserved-space root pointer stay
  in sync. `-o` bypasses all of that — reject before spawn.
  """

  EXPECTED_MSG = "--output/-o is not supported"

  def setUp(self):
    super().setUp()
    self.override_path = Path("/tmp/flatimage-override-test")
    if self.override_path.exists():
      shutil.rmtree(self.override_path, ignore_errors=True)

  def tearDown(self):
    super().tearDown()
    if self.override_path.exists():
      shutil.rmtree(self.override_path, ignore_errors=True)

  def _assert_rejected(self, *argv):
    """Assert the full argv is rejected before any install work happens."""
    out, err, code = run_cmd(self.file_image, *argv)
    self.assertNotEqual(code, 0)
    self.assertIn(self.EXPECTED_MSG, err)
    # No rootfs should have been materialized at the override path.
    self.assertFalse(self.override_path.exists())
    # Reserved-space root name must remain empty (no install ran).
    out, err, code = self.show_active()
    self.assertEqual(code, 0)
    self.assertEqual(out, "(none)")

  def test_reject_short_after_install(self):
    self._assert_rejected("fim-root", "builder", "--from", "alpine:v3.21", "install",
                          "-o", str(self.override_path), "busybox")

  def test_reject_long_space_after_install(self):
    self._assert_rejected("fim-root", "builder", "--from", "alpine:v3.21", "install",
                          "--output", str(self.override_path), "busybox")

  def test_reject_long_equals_after_install(self):
    self._assert_rejected("fim-root", "builder", "--from", "alpine:v3.21", "install",
                          f"--output={self.override_path}", "busybox")

  def test_reject_short_before_install(self):
    """Reject -o placed earlier in the builder args, before the install verb."""
    self._assert_rejected("fim-root", "builder", "-o", str(self.override_path),
                          "--from", "alpine:v3.21", "install", "busybox")
