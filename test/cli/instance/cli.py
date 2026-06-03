#!/bin/python3

import time
from .common import InstanceTestBase
from cli.test_runner import run_cmd, spawn_cmd
from cli.test_helpers import init_debian

class TestFimInstanceCli(InstanceTestBase):
  """Test suite for fim-instance CLI argument validation"""

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)

  def test_cli(self):
    """Test CLI argument validation"""
    # Missing op
    out,err,code = run_cmd(self.file_image, "fim-instance")
    self.assertEqual(out, "")
    self.assertIn("Missing op for 'fim-instance' (<exec>)", err)
    self.assertEqual(code, 125)
    # Invalid op
    out,err,code = run_cmd(self.file_image, "fim-instance", "bogus")
    self.assertEqual(out, "")
    self.assertIn("Invalid instance operation", err)
    self.assertEqual(code, 125)
    # Missing command for exec
    out,err,code = run_cmd(self.file_image, "fim-instance", "exec")
    self.assertEqual(out, "")
    self.assertIn("Missing 'cmd' argument for 'fim-instance'", err)
    self.assertEqual(code, 125)
    # No instance running on this data dir
    out,err,code = run_cmd(self.file_image, "fim-instance", "exec", "echo", "hello")
    self.assertEqual(out, "")
    self.assertIn("No instance is running", err)
    self.assertEqual(code, 125)