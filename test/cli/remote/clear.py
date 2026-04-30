#!/bin/python3
"""
Test suite for fim-remote clear command.
"""

import os
from .common import RemoteTestBase
from cli.test_runner import run_cmd

class TestFimRemoteClear(RemoteTestBase):
  """
  Tests for fim-remote clear command - removing remote URL configuration.
  """

  # === Clear Operation Tests ===

  def test_remote_clear(self):
    """Test clearing remote URLs."""
    # Clear when no URL is set
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out,err,code = run_cmd(self.file_image, "fim-remote", "clear", env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Cleared remote URL", err)
    self.assertEqual(code, 0)
    
    # Verify it's still empty
    out,err,code = run_cmd(self.file_image, "fim-remote", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    
    # Set a URL
    out,err,code = run_cmd(self.file_image, "fim-remote", "set", "https://repo.example.com/images",
                            env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Set remote URL to 'https://repo.example.com/images'", err)
    self.assertEqual(code, 0)
    
    # Verify it was set
    out,err,code = run_cmd(self.file_image, "fim-remote", "show")
    self.assertEqual(out, "remote=https://repo.example.com/images")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    
    # Clear the URL
    out,err,code = run_cmd(self.file_image, "fim-remote", "clear", env=env_dbg)
    self.assertEqual(out, "")
    self.assertIn("Cleared remote URL", err)
    self.assertEqual(code, 0)
    
    # Verify it was cleared
    out,err,code = run_cmd(self.file_image, "fim-remote", "show")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    
    # Trailing arguments to clear
    out,err,code = run_cmd(self.file_image, "fim-remote", "clear", "hello")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-remote: ['hello',]", err)
    self.assertEqual(code, 125)
