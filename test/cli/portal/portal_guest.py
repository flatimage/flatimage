#!/bin/python3

import os
import time
from .common import PortalTestBase
from cli.test_runner import run_cmd, spawn_cmd
from cli.test_helpers import init_debian

class TestFimPortalGuest(PortalTestBase):
  """Test suite for guest portal (fim-instance exec → GUEST daemon)"""

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)
    # Commit so unionfs is used — bwrap native overlay blocks concurrent instances
    run_cmd(self.file_image, "fim-layer", "commit", "binary")
    os.environ["FIM_OVERLAY"] = "unionfs"
    # Spawn a background instance for the guest portal to target
    self.proc = spawn_cmd(self.file_image, "fim-exec", "sleep", "30")
    time.sleep(2)

  def tearDown(self):
    self.proc.kill()
    self.proc.wait()
    time.sleep(2)
    del os.environ["FIM_OVERLAY"]
    super().tearDown()

  def test_guest_portal_echo(self):
    """Test executing a command inside a running instance via guest portal"""
    out, err, code = run_cmd(self.file_image, "fim-instance", "exec", "0", "echo", "hello")
    self.assertEqual(out, "hello")
    self.assertEqual(code, 0)

  def test_guest_portal_exit_code(self):
    """Test guest portal propagates non-zero exit codes"""
    out, err, code = run_cmd(self.file_image, "fim-instance", "exec", "0", "bash", "-c", "exit 7")
    self.assertEqual(code, 7)

  def test_guest_portal_stderr(self):
    """Test guest portal forwards stderr independently"""
    out, err, code = run_cmd(
      self.file_image, "fim-instance", "exec", "0", "bash", "-c", "echo err >&2"
    )
    self.assertIn("err", err)
    self.assertEqual(code, 0)

  def test_guest_portal_env(self):
    """Test guest command runs inside the container with correct environment"""
    out, err, code = run_cmd(
      self.file_image, "fim-instance", "exec", "0", "printenv", "FIM_ROOT_ACTIVE"
    )
    self.assertIn("debian", out.lower())
    self.assertEqual(code, 0)
