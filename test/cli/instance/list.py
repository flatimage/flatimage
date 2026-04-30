#!/bin/python3

import os
import json
import time
from .common import InstanceTestBase
from cli.test_runner import run_cmd, spawn_cmd
from cli.test_helpers import init_debian

class TestFimInstanceList(InstanceTestBase):
  """Test suite for fim-instance list command"""

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)
    # Commit so unionfs is used — builtin overlay blocks concurrent instances
    run_cmd(self.file_image, "fim-layer", "overlay", "save")

  def test_instances_list(self):
    """Test listing active instances"""
    os.environ["FIM_OVERLAY"] = "unionfs"
    procs = []
    # Extra argument
    out,err,code = run_cmd(self.file_image, "fim-instance", "list", "foo")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-instance list: ['foo',]", err)
    self.assertEqual(code, 125)
    # Check for the instance value
    out,err,code = run_cmd(self.file_image, "fim-instance", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Spawn two instances as regular user
    procs.append(spawn_cmd(self.file_image, "fim-exec", "sleep", "10"))
    time.sleep(1)
    procs.append(spawn_cmd(self.file_image, "fim-exec", "sleep", "10"))
    time.sleep(1)
    # Check for multiple instances
    out,err,code = run_cmd(self.file_image, "fim-instance", "list", "--format=json")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    instances = json.loads(out)["instance"]
    self.assertEqual(len(instances), 2)
    for inst in instances:
      self.assertIn("id", inst)
      self.assertIn("name", inst)
    [proc.kill() for proc in procs]
    time.sleep(1)
    del os.environ["FIM_OVERLAY"]
