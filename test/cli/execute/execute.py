#!/bin/python3

import os
from .common import ExecTestBase
from cli.test_runner import run_cmd

class TestFimExec(ExecTestBase):
  """Test suite for fim-exec command"""

  def test_exec(self):
    # Simple command
    out,err,code = run_cmd(self.file_image, "fim-exec", "echo", "test")
    self.assertEqual(out, "test")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Check UID
    out,err,code = run_cmd(self.file_image, "fim-exec", "id", "-u")
    self.assertEqual(out, str(os.getuid()))
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_exec_no_arguments(self):
    out,err,code = run_cmd(self.file_image, "fim-exec")
    self.assertEqual(out, "")
    self.assertIn("Incorrect number of arguments for fim-exec", err)
    self.assertEqual(code, 125)

  # ===========================================================================
  # --uid / --gid flag tests
  # ===========================================================================

  def test_exec_with_uid_gid(self):
    """Test fim-exec with --uid and --gid flags"""
    # Run as root (uid=0, gid=0)
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid", "0", "--gid", "0", "id", "-u")
    self.assertEqual(out, "0")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid", "0", "--gid", "0", "id", "-g")
    self.assertEqual(out, "0")
    self.assertEqual(code, 0)

  def test_exec_with_uid_only(self):
    """Test fim-exec with --uid only (gid defaults to host)"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid", "0", "id", "-u")
    self.assertEqual(out, "0")
    self.assertEqual(code, 0)
    # GID should be host's GID (not overridden)
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid", "0", "id", "-g")
    self.assertEqual(out, str(os.getgid()))
    self.assertEqual(code, 0)

  def test_exec_with_gid_only(self):
    """Test fim-exec with --gid only (uid defaults to host)"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "--gid", "0", "id", "-g")
    self.assertEqual(out, "0")
    self.assertEqual(code, 0)
    # UID should be host's UID (not overridden)
    out, err, code = run_cmd(self.file_image, "fim-exec", "--gid", "0", "id", "-u")
    self.assertEqual(out, str(os.getuid()))
    self.assertEqual(code, 0)

  def test_exec_with_custom_uid_gid(self):
    """Test fim-exec with custom non-zero uid/gid"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid", "1234", "--gid", "5678", "id", "-u")
    self.assertEqual(out, "1234")
    self.assertEqual(code, 0)
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid", "1234", "--gid", "5678", "id", "-g")
    self.assertEqual(out, "5678")
    self.assertEqual(code, 0)

  def test_exec_invalid_uid(self):
    """Test fim-exec with invalid uid value"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid", "abc", "id")
    self.assertIn("Invalid UID value", err)
    self.assertEqual(code, 125)

  def test_exec_uid_without_value(self):
    """Test fim-exec with --uid flag but no value"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid")
    self.assertIn("requires a value", err)
    self.assertEqual(code, 125)

  def test_exec_root_whoami(self):
    """Test that --uid 0 results in whoami returning root"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid", "0", "--gid", "0", "whoami")
    self.assertEqual(out, "root")
    self.assertEqual(code, 0)

  def test_exec_root_home(self):
    """Test that --uid 0 sets home to /root"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "--uid", "0", "--gid", "0", "sh", "-c", "echo $HOME")
    self.assertEqual(out, "/root")
    self.assertEqual(code, 0)

  # ===========================================================================
  # UID/GID priority tests
  # ===========================================================================

  def test_exec_stored_env_overrides_host(self):
    """Test that stored UID via fim-env overrides host UID"""
    # Set stored UID
    run_cmd(self.file_image, "fim-env", "add", "UID=5000", "GID=5000")
    # Should use stored value, not host
    out, _, code = run_cmd(self.file_image, "fim-exec", "id", "-u")
    self.assertEqual(out, "5000")
    self.assertEqual(code, 0)
    out, _, code = run_cmd(self.file_image, "fim-exec", "id", "-g")
    self.assertEqual(out, "5000")
    self.assertEqual(code, 0)
    # Clean up
    run_cmd(self.file_image, "fim-env", "del", "UID", "GID")

  def test_exec_flag_overrides_stored_env(self):
    """Test that --uid/--gid flags override stored UID/GID"""
    # Set stored UID to 5000
    run_cmd(self.file_image, "fim-env", "add", "UID=5000", "GID=5000")
    # --uid 0 should override stored 5000
    out, _, code = run_cmd(self.file_image, "fim-exec", "--uid", "0", "--gid", "0", "id", "-u")
    self.assertEqual(out, "0")
    self.assertEqual(code, 0)
    out, _, code = run_cmd(self.file_image, "fim-exec", "--uid", "0", "--gid", "0", "id", "-g")
    self.assertEqual(out, "0")
    self.assertEqual(code, 0)
    # Clean up
    run_cmd(self.file_image, "fim-env", "del", "UID", "GID")
