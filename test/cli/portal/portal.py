#!/bin/python3

import signal
import subprocess
import time
from .common import PortalTestBase
from cli.test_runner import run_cmd, spawn_cmd
from cli.test_helpers import init_debian

class TestFimPortal(PortalTestBase):
  """Test suite for Portal IPC system"""

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)

  def run_host_cmd(self, *args):
    """Run a command directly on the host (not through FlatImage)"""
    result = subprocess.run(
      args,
      stdout=subprocess.PIPE,
      stderr=subprocess.PIPE,
      text=True
    )
    return (result.stdout.strip(), result.stderr.strip(), result.returncode)

  def test_portal(self):
    """Test portal command execution from container to host with stdin"""
    # FlatImage should not contain Jq
    out,err,code = run_cmd(self.file_image, "fim-exec", "command", "-v", "jq")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 1)
    # Host should contain Jq
    out,err,code = self.run_host_cmd("which", "jq")
    self.assertEqual(out, "/usr/bin/jq")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    # Execute host Jq through the portal facility
    # -r in jq to avoid double quotes around selected value
    process = subprocess.Popen(
      [self.file_image, "fim-exec", "fim_portal", "jq", "-r", ".key[1]"],
      stdin=subprocess.PIPE,
      stdout=subprocess.PIPE,
      stderr=subprocess.PIPE,
      text=True
    )
    # Feed the JSON through stdin and close stdin to signal EOF
    stdout, stderr = process.communicate('{ "key": ["val1", "val2"] }')
    returncode = process.wait()
    self.assertEqual(stdout.strip(), "val2")
    self.assertEqual(stderr.strip(), "")
    self.assertEqual(returncode, 0)

  def test_portal_nonexistent_process(self):
    """Test portal behavior when process name does not exist"""
    # Try to execute a non-existent command through the portal
    _, err, code = run_cmd(
      self.file_image,
      "fim-exec",
      "fim_portal",
      "this_command_definitely_does_not_exist_12345"
    )
    # Error message should indicate the program was not found
    self.assertIn("program not found", err)
    self.assertEqual(code, 1)

  def test_portal_echo(self):
    """Test portal with a simple command that exits quickly without stdin"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "fim_portal", "echo", "hello")
    self.assertEqual(out, "hello")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_portal_exit_code(self):
    """Test portal propagates non-zero exit codes"""
    out, err, code = run_cmd(self.file_image, "fim-exec", "fim_portal", "bash", "-c", "exit 42")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 42)

  def test_portal_stderr(self):
    """Test portal forwards stdout and stderr independently"""
    out, err, code = run_cmd(
      self.file_image, "fim-exec", "fim_portal", "bash", "-c", "echo out; echo err >&2"
    )
    self.assertIn("out", out)
    self.assertIn("err", err)
    self.assertEqual(code, 0)

  def test_portal_signal(self):
    """Test portal forwards signals to the grandchild via signal FIFO"""
    proc = spawn_cmd(self.file_image, "fim-exec", "fim_portal", "sleep", "60")
    time.sleep(2)
    # Send SIGINT — dispatcher writes to signal FIFO, fork child forwards to grandchild
    proc.send_signal(signal.SIGINT)
    # Should exit within a few seconds, not hang for 60s
    try:
      proc.wait(timeout=10)
    except subprocess.TimeoutExpired:
      proc.kill()
      self.fail("Portal did not exit after SIGINT — signal forwarding failed")

  def test_portal_with_pid_unshare(self):
    """Test portal works with --unshare-pid (sentinel/heartbeat mechanism)"""
    # Enable PID namespace unsharing
    out, err, code = run_cmd(self.file_image, "fim-unshare", "set", "pid")
    self.assertEqual(code, 0)
    # Run a command through the portal — this exercises the sentinel process
    # and per-command heartbeat FIFO across PID namespaces
    out, err, code = run_cmd(self.file_image, "fim-exec", "fim_portal", "echo", "hello")
    self.assertEqual(out, "hello")
    self.assertEqual(code, 0)
    # Clean up
    run_cmd(self.file_image, "fim-unshare", "clear")
