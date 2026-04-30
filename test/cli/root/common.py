#!/bin/python3

import json
import shutil
from pathlib import Path
from cli.test_base import TestBase
from cli.test_runner import run_cmd


class RootTestBase(TestBase):
  """
  Base class for multi-root tests providing shared utilities
  """

  def setUp(self):
    super().setUp()

  def tearDown(self):
    super().tearDown()
    # Clean up data directory
    if self.dir_image.exists():
      shutil.rmtree(self.dir_image, ignore_errors=True)

  def init_root(self, remote, *packages):
    """Initialize a root system via the underlying package resolver"""
    args = ["fim-root", "builder", "--from", remote, "install"] + list(packages)
    return run_cmd(self.file_image, *args)

  def list_roots(self):
    """List all installed root systems"""
    return run_cmd(self.file_image, "fim-root", "system", "list")

  def use_root(self, name):
    """Select the active root system"""
    return run_cmd(self.file_image, "fim-root", "system", "use", name)

  def show_active(self):
    """Show the currently active root system"""
    return run_cmd(self.file_image, "fim-root", "system", "show")

  def get_roots(self):
    """Return dict {root_name: is_active} parsed from `fim-root system list`."""
    out, _, code = run_cmd(self.file_image, "fim-root", "system", "list",
                            "--format=json")
    if code != 0 or not out.strip() or out.strip() == "{}":
      return {}
    data = json.loads(out)
    return {r["name"]: r["active"] == "true" for r in data.get("root", [])}

  def get_active_root_name(self):
    """Return the active root name (string) or '' if none configured."""
    out, _, code = run_cmd(self.file_image, "fim-root", "system", "show",
                            "--format=json")
    if code != 0 or not out.strip() or out.strip() == "{}":
      return ""
    return json.loads(out)["root"]

  def commit_binary(self):
    """Commit current overlay to binary"""
    return run_cmd(self.file_image, "fim-layer", "overlay", "save")

  def commit_layer(self):
    """Commit current overlay to layer directory"""
    return run_cmd(self.file_image, "fim-layer", "overlay", "save", f"--to={self.dir_image}/layers")

  def commit_file(self, path):
    """Commit current overlay to a specific file"""
    return run_cmd(self.file_image, "fim-layer", "overlay", "save", f"--to={path}")

  def exec_cmd(self, *args):
    """Execute a command inside the container"""
    return run_cmd(self.file_image, "fim-exec", *args)

  def wipe_upper(self):
    """Delete the upper directory (roots/) to test layer-only recovery"""
    roots_dir = self.dir_image / "roots"
    if roots_dir.exists():
      shutil.rmtree(roots_dir, ignore_errors=True)

  def wipe_data(self):
    """Delete the entire data directory"""
    if self.dir_image.exists():
      shutil.rmtree(self.dir_image, ignore_errors=True)
