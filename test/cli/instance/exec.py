#!/bin/python3

import os
import time
import shutil
from .common import InstanceTestBase
from cli.test_runner import run_cmd, spawn_cmd
from cli.test_helpers import init_debian

class TestFimInstanceExec(InstanceTestBase):
  """Test suite for fim-instance exec command"""

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)
    # Commit the root into the binary so a second data dir also resolves a shell
    run_cmd(self.file_image, "fim-layer", "overlay", "save")

  def test_instance_exec(self):
    """fim-instance exec runs in the single instance bound to the current data dir."""
    proc = spawn_cmd(self.file_image, "fim-exec", "--uid", "0", "--gid", "0", "sleep", "10")
    time.sleep(2)
    out, err, code = run_cmd(self.file_image, "fim-instance", "exec", "id", "-u")
    self.assertEqual(code, 0, err)
    self.assertEqual(out, "0", "exec should run in the running instance (root)")
    proc.kill()
    time.sleep(2)

  def test_instance_exec_no_instance(self):
    """fim-instance exec fails when no instance is running for this data dir."""
    out, err, code = run_cmd(self.file_image, "fim-instance", "exec", "echo", "hi")
    self.assertNotEqual(code, 0)
    self.assertIn("No instance is running", err)
    self.assertNotIn("hi", out)

  def test_instance_exec_scoped_to_data_dir(self):
    """fim-instance exec resolves the instance of the *invoking* data dir, not another one."""
    dir_data_2 = self.dir_data / "instance_data_2"
    env2 = os.environ.copy()
    env2["FIM_DIR_DATA"] = str(dir_data_2)
    # Instance A on the default data dir (root); instance B on a second data dir (host user)
    proc_a = spawn_cmd(self.file_image, "fim-exec", "--uid", "0", "--gid", "0", "sleep", "10")
    proc_b = spawn_cmd(self.file_image, "fim-exec", "sleep", "10", env=env2)
    time.sleep(2)
    try:
      # Default data dir resolves instance A (root)
      out, err, code = run_cmd(self.file_image, "fim-instance", "exec", "id", "-u")
      self.assertEqual(code, 0, err)
      self.assertEqual(out, "0", "default data dir should resolve instance A (root)")
      # The second data dir resolves instance B (host user)
      out, err, code = run_cmd(self.file_image, "fim-instance", "exec", "id", "-u", env=env2)
      self.assertEqual(code, 0, err)
      self.assertEqual(out, str(os.getuid()), "second data dir should resolve instance B (host user)")
    finally:
      proc_a.kill()
      proc_b.kill()
      time.sleep(2)
      shutil.rmtree(dir_data_2, ignore_errors=True)
