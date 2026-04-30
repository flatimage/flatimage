#!/bin/python3

import json
import shutil
from pathlib import Path
from cli.test_base import TestBase
from cli.test_runner import run_cmd
from cli.test_helpers import init_debian

class RecipeTestBase(TestBase):
  """
  Base class for recipe tests providing shared utilities.
  Initializes a debian root once for all tests in the class.
  """

  @classmethod
  def setUpClass(cls):
    super().setUpClass()
    cls.remote_url = "https://github.com/flatimage/recipes/archive/refs/heads/v3.tar.gz"

  def setUp(self):
    super().setUp()
    # Initialize debian root (needed for info/install to derive distro/release)
    init_debian(self.file_image)
    # Set up remote URL for recipe tests
    run_cmd(self.file_image, "fim-remote", "set", self.remote_url)
    run_cmd(self.file_image, "fim-perms", "add", "network")

  def get_active_root(self):
    """Get the active root name from the image (e.g., 'debian-bookworm')"""
    out, _, code = run_cmd(self.file_image, "fim-root", "system", "show",
                            "--format=json")
    if code != 0 or not out.strip() or out.strip() == "{}":
      return ""
    return json.loads(out)["root"]

  def get_distro_release(self):
    """Get (distro, release) tuple from the active root name"""
    root = self.get_active_root()
    pos = root.index('-')
    return (root[:pos], root[pos+1:])

  def get_recipe_cache_path(self, recipe_name):
    """Construct expected path for cached recipe file"""
    distro, release = self.get_distro_release()
    return self.dir_image / "recipes" / distro / release / f"{recipe_name}.json"

  def create_mock_recipe(self, recipe_name, content):
    """Create a mock recipe file in the cache directory"""
    cache_path = self.get_recipe_cache_path(recipe_name)
    cache_path.parent.mkdir(parents=True, exist_ok=True)
    with open(cache_path, 'w') as f:
      json.dump(content, f)
    return cache_path
