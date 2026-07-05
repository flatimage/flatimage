#!/bin/python3

import os
import time
import signal
import shutil
import subprocess
import unittest
from itertools import product
from pathlib import Path
from cli.test_runner import run_cmd
from cli.test_helpers import init_debian

# The three overlay backends, selected per-launch via FIM_OVERLAY.
BACKENDS = ["builtin", "overlayfs", "unionfs"]


class TestMultipleInstances(unittest.TestCase):
  """One live instance per *data dir*, regardless of overlay backend.

  A second instance that shares a data dir with a live one is refused by the startup busy-check
  (filesystems/registry.rs::Registry::wait_idle scans the per-data-dir work/<pid> registry); on a
  different FIM_DIR_DATA it runs concurrently. Both are verified across the full backend matrix
  (holder backend x launcher backend), since the guard is backend-agnostic.
  """

  @classmethod
  def setUpClass(cls):
    cls.file_image = os.environ["FILE_IMAGE"]
    cls.file_image_src = os.environ["FILE_IMAGE_SRC"]
    cls.dir_data = Path(os.environ["DIR_DATA"])
    cls.dir_image = Path(os.environ["DIR_IMAGE"])
    # Two alternate data dirs for the cross-data-dir case
    cls.dir_data_1 = cls.dir_data / "instance_data_1"
    cls.dir_data_2 = cls.dir_data / "instance_data_2"

  def setUp(self):
    self.dir_data.mkdir(parents=True, exist_ok=True)
    shutil.copy(self.file_image_src, self.file_image)
    os.chmod(self.file_image, 0o755)
    os.environ["FIM_COMPRESSION_LEVEL"] = "0"
    # Shorten the busy-check so the same-data-dir refusal surfaces in ~1s instead of the 60s default
    os.environ["FIM_INSTANCE_TIMEOUT"] = "1"
    # Commit a root to the binary so every data dir (default or FIM_DIR_DATA) has a shell
    init_debian(self.file_image)
    run_cmd(self.file_image, "fim-layer", "overlay", "save")

  def tearDown(self):
    for d in (self.dir_data_1, self.dir_data_2, self.dir_image):
      shutil.rmtree(d, ignore_errors=True)
    if Path(self.file_image).exists():
      os.unlink(self.file_image)

  def _env(self, backend, dir_data=None):
    """A run environment pinned to a backend and (optionally) a data dir."""
    env = os.environ.copy()
    env["FIM_OVERLAY"] = backend
    if dir_data is None:
      env.pop("FIM_DIR_DATA", None)
    else:
      env["FIM_DIR_DATA"] = str(dir_data)
    return env

  def _hold(self, env):
    """Start a background instance that holds its data dir; fail if it does not come up."""
    proc = subprocess.Popen(
      [str(self.file_image), "fim-exec", "sleep", "120"],
      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
      env=env, start_new_session=True)
    time.sleep(5)
    if proc.poll() is not None:
      self.fail("holder instance failed to start")
    return proc

  def _release(self, proc):
    """Kill the held instance's whole process group and wait for it to exit."""
    try:
      os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
      pass
    try:
      proc.wait(timeout=30)
    except subprocess.TimeoutExpired:
      pass
    time.sleep(2)

  def test_same_data_dir_is_refused(self):
    """Every (holder, launcher) backend pair: a second instance on the same data dir is refused
    with the busy-check error and exits non-zero."""
    for backend_holder, backend_launcher in product(BACKENDS, BACKENDS):
      with self.subTest(holder=backend_holder, launcher=backend_launcher):
        holder = self._hold(self._env(backend_holder))
        try:
          out, err, code = run_cmd(self.file_image, "fim-exec", "echo", "ran", env=self._env(backend_launcher))
          self.assertNotEqual(code, 0, "second instance was not refused")
          self.assertIn("Another instance is running", err)
          self.assertNotIn("ran", out)
        finally:
          self._release(holder)

  def test_different_data_dir_runs_concurrently(self):
    """Every (holder, launcher) backend pair: an instance on a different data dir runs
    concurrently with a live holder."""
    for backend_holder, backend_launcher in product(BACKENDS, BACKENDS):
      with self.subTest(holder=backend_holder, launcher=backend_launcher):
        holder = self._hold(self._env(backend_holder, self.dir_data_1))
        try:
          out, err, code = run_cmd(self.file_image, "fim-exec", "echo", "ran", env=self._env(backend_launcher, self.dir_data_2))
          self.assertEqual(code, 0, "concurrent instance failed: {}".format(err))
          self.assertIn("ran", out)
        finally:
          self._release(holder)
          shutil.rmtree(self.dir_data_1, ignore_errors=True)
          shutil.rmtree(self.dir_data_2, ignore_errors=True)
