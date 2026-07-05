#!/bin/python3

import os
import shutil
import subprocess
import time
import unittest
from pathlib import Path
from cli.test_runner import run_cmd
from cli.test_helpers import init_debian


def wait_until(predicate, timeout=15, interval=0.2):
  """Poll `predicate` until it holds or `timeout` seconds elapse."""
  deadline = time.monotonic() + timeout
  while time.monotonic() < deadline:
    if predicate():
      return True
    time.sleep(interval)
  return predicate()


class TestWorkdirCleanup(unittest.TestCase):
  """The work/<pid> registry self-heals and never blocks data-dir removal.

  A launch with the builtin overlay makes the kernel create work/<pid>/work with mode 0000.
  The registration guard removes the entry at clean exit, the janitor retries after the parent
  is gone, and the next launch's sweep removes whatever both missed — so after any sequence of
  runs the registry holds only live instances' entries and the data dir is removable with a
  plain shutil.rmtree (no ignore_errors).
  """

  @classmethod
  def setUpClass(cls):
    cls.file_image = os.environ["FILE_IMAGE"]
    cls.file_image_src = os.environ["FILE_IMAGE_SRC"]
    cls.dir_data = Path(os.environ["DIR_DATA"])
    cls.dir_image = Path(os.environ["DIR_IMAGE"])
    cls.dir_work = cls.dir_image / "work"

  def setUp(self):
    self.dir_data.mkdir(parents=True, exist_ok=True)
    shutil.copy(self.file_image_src, self.file_image)
    os.chmod(self.file_image, 0o755)
    os.environ["FIM_COMPRESSION_LEVEL"] = "0"
    os.environ["FIM_INSTANCE_TIMEOUT"] = "1"
    # Commit a root so the builtin overlay engages at launch — the committed
    # layer is what makes bwrap assemble --overlay and the kernel create the
    # mode-0 work/<pid>/work subdir this suite exercises.
    init_debian(self.file_image)
    run_cmd(self.file_image, "fim-layer", "overlay", "save")

  def tearDown(self):
    shutil.rmtree(self.dir_image, ignore_errors=True)
    if Path(self.file_image).exists():
      os.unlink(self.file_image)

  def _work_entries(self):
    """The pid entries currently present in the work registry."""
    if not self.dir_work.is_dir():
      return []
    return sorted(p.name for p in self.dir_work.iterdir())

  def _plant_stale_entry(self):
    """A stale registry entry as a crashed instance leaves it: a dead pid's
    dir holding the kernel's mode-0 `work` subdir."""
    proc = subprocess.Popen(["true"])
    proc.wait()
    entry = self.dir_work / str(proc.pid)
    inner = entry / "work"
    inner.mkdir(parents=True)
    os.chmod(inner, 0o000)
    return entry

  def test_clean_exit_leaves_no_registry_entries(self):
    """After a clean run, the registration guard (or the janitor moments
    later) removes work/<pid> entirely."""
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo", "ran")
    self.assertEqual(code, 0, "launch failed: {}".format(err))
    self.assertIn("ran", out)
    self.assertTrue(
      wait_until(lambda: not self._work_entries()),
      "registry entries left after a clean exit: {}".format(self._work_entries()))

  def test_stale_entries_are_swept_by_the_next_launch(self):
    """A leftover from a crashed instance — dead pid, kernel-shaped mode-0
    subdir — is removed by the sweep of the next launch."""
    entry = self._plant_stale_entry()
    self.assertTrue(entry.is_dir())
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo", "ran")
    self.assertEqual(code, 0, "launch failed: {}".format(err))
    self.assertFalse(entry.exists(), "stale entry survived the sweep")

  def test_data_dir_is_removable_after_a_run(self):
    """The acceptance criterion: after a run, shutil.rmtree on the data dir
    succeeds WITHOUT ignore_errors — no mode-0 turd blocks it."""
    out, err, code = run_cmd(self.file_image, "fim-exec", "echo", "ran")
    self.assertEqual(code, 0, "launch failed: {}".format(err))
    self.assertTrue(
      wait_until(lambda: not self._work_entries()),
      "registry entries left after a clean exit: {}".format(self._work_entries()))
    shutil.rmtree(self.dir_image)
    self.assertFalse(self.dir_image.exists())

  def test_non_launch_commands_do_not_touch_the_registry(self):
    """fim-version (and every other non-launch command) creates nothing
    under work/ — the registry is created by launches only."""
    shutil.rmtree(self.dir_work, ignore_errors=True)
    out, err, code = run_cmd(self.file_image, "fim-version")
    self.assertEqual(code, 0, "fim-version failed: {}".format(err))
    self.assertFalse(self.dir_work.exists(), "a non-launch command created the work registry")
