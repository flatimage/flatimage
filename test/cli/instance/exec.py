#!/bin/python3

import os
import re
import time
from .common import InstanceTestBase
from cli.test_runner import run_cmd, spawn_cmd
from cli.test_helpers import init_debian

class TestFimInstanceExec(InstanceTestBase):
  """Test suite for fim-instance exec command"""

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)
    # Commit so unionfs is used — bwrap native overlay blocks concurrent instances
    run_cmd(self.file_image, "fim-layer", "commit", "binary")

  def test_instances_exec(self):
    """Test executing commands in specific instances"""
    procs = []
    os.environ["FIM_OVERLAY"] = "unionfs"
    # Spawn first instance as root (uid=0)
    procs.append(spawn_cmd(self.file_image, "fim-exec", "--uid", "0", "--gid", "0", "sleep", "10"))
    time.sleep(2)
    # Spawn second instance as regular user
    procs.append(spawn_cmd(self.file_image, "fim-exec", "sleep", "10"))
    time.sleep(2)
    # Verify first instance is running as root
    out,err,code = run_cmd(self.file_image, "fim-instance", "exec", "0", "id", "-u")
    self.assertEqual(out, "0", "First instance should be running as root")
    self.assertEqual(code, 0)
    # Verify second instance is running as regular user
    out,err,code = run_cmd(self.file_image, "fim-instance", "exec", "1", "id", "-u")
    self.assertEqual(out, str(os.getuid()), "Second instance should be running as host user")
    self.assertEqual(code, 0)
    [proc.kill() for proc in procs]
    time.sleep(2)
    del os.environ["FIM_OVERLAY"]