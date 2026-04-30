#!/bin/python3

import json
import os
import subprocess
import unittest
import shutil
from pathlib import Path
from cli.test_base import TestBase
from cli.test_helpers import init_debian
from cli.test_runner import run_cmd

class LayerTestBase(TestBase):
  """
  Base class for layer tests providing shared utilities
  """

  @classmethod
  def setUpClass(cls):
    super().setUpClass()
    cls.dir_root = cls.dir_data / "root"

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)

  def tearDown(self):
    super().tearDown()
    shutil.rmtree(self.dir_image, ignore_errors=True)

  def get_active_root_dir(self):
    """Get the upper dir for the active root (debian-bookworm)"""
    return self.dir_image / "roots" / "debian-bookworm"

  def create_script(self, content, dir_root=None):
    """Create a test script in the image directory"""
    if not dir_root:
      dir_root = self.get_active_root_dir()
    shutil.rmtree(dir_root, ignore_errors=True)
    hello_script = dir_root / "usr" / "bin" / "hello-world.sh"
    hello_script.parent.mkdir(parents=True, exist_ok=False)
    with open(hello_script, "w+") as f:
      f.write('echo "{}"\n'.format(content))
    os.chmod(hello_script, 0o755)

  def get_stack(self):
    """Return the layer stack as a list of dicts {index, offset, size, path}.

    Parses the JSON form of `fim-layer stack list`. Returns [] when the stack
    is empty (the empty-tree spec emits `{}` from the JSON formatter).
    """
    out, _, code = run_cmd(self.file_image, "fim-layer", "stack", "list",
                            "--format=json")
    assert code == 0, f"fim-layer stack list failed: code={code}"
    if not out.strip() or out.strip() == "{}":
      return []
    data = json.loads(out)
    return data.get("layer", {}).get("stack", [])