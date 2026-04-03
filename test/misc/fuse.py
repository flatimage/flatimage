#!/bin/python3

import os
import shutil
import subprocess
import unittest
from pathlib import Path

class TestFuseFailure(unittest.TestCase):
  """Test suite for FUSE mount failure handling"""

  @classmethod
  def setUpClass(cls):
    cls.file_image_src = os.environ["FILE_IMAGE_SRC"]
    cls.dir_data = Path(os.environ["DIR_DATA"])

  def test_fuse_mount_failure_exits_cleanly(self):
    """Test that FlatImage exits with error when FUSE is unavailable"""
    # Create a temporary copy with a committed layer
    self.dir_data.mkdir(parents=True, exist_ok=True)
    file_image_tmp = self.dir_data / "fuse-test.flatimage"
    shutil.copy(self.file_image_src, file_image_tmp)
    os.chmod(file_image_tmp, 0o755)
    # Init a root and commit to embed a DwarFS layer
    subprocess.run([file_image_tmp, "fim-root", "builder",
                    "--from", "debian:bookworm", "install", "bash"],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    subprocess.run([file_image_tmp, "fim-layer", "commit", "binary"],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    # Create Docker container (no FUSE device available)
    image_name = file_image_tmp.name
    cid = subprocess.check_output(
        ["docker", "create", "--cap-add", "SYS_ADMIN",
         "--security-opt", "seccomp=unconfined",
         "alpine:latest", "sh", "-c",
         f"apk add fuse3 && FIM_DEBUG=1 /tmp/{image_name}"],
        text=True
    ).strip()
    try:
      # Copy the flatimage binary (with committed layer) into the container
      subprocess.run(["docker", "cp", str(file_image_tmp), f"{cid}:/tmp/"], check=True)
      # Start the container and capture output
      result = subprocess.run(
          ["docker", "start", "-a", cid],
          stdout=subprocess.PIPE,
          stderr=subprocess.PIPE,
          text=True,
          timeout=60
      )
      self.assertNotEqual(result.returncode, 0)
      output = result.stdout + result.stderr
      self.assertRegex(output, r"Could not mount dwarfs filesystem '.+' to '.+'")
    finally:
      subprocess.run(["docker", "rm", "-f", cid], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
      # Cleanup temp files
      if file_image_tmp.exists():
        os.unlink(file_image_tmp)
      data_dir = file_image_tmp.parent / f".{file_image_tmp.name}.data"
      if data_dir.exists():
        shutil.rmtree(data_dir)
