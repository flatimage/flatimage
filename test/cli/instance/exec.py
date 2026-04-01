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
    # Spawn command as root
    env_root = os.environ.copy()
    env_root["FIM_ROOT"] = "1"
    procs.append(spawn_cmd(self.file_image, "fim-exec", "sleep", "10"))
    time.sleep(2)
    # Spawn command as regular user
    procs.append(spawn_cmd(self.file_image, "fim-exec", "sleep", "10"))
    time.sleep(2)
    # Test instance exec
    out,err,code = run_cmd(self.file_image, "fim-instance", "exec", "0", "id", "-u")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Test second instance
    out,err,code = run_cmd(self.file_image, "fim-instance", "exec", "1", "id", "-u")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    [proc.kill() for proc in procs]
    time.sleep(2)
    del os.environ["FIM_OVERLAY"]