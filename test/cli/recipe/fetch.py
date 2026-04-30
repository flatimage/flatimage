#!/bin/python3

import json
import os
import shutil
from pathlib import Path
from .common import RecipeTestBase
from cli.test_runner import run_cmd

class TestFimRecipeFetch(RecipeTestBase):
  """
  Test suite for fim-recipe fetch command:
  - Download recipes tarball from remote
  - Handle remote configuration
  - Validate recipe caching behavior
  """

  def test_fetch_downloads_tarball(self):
    """Test fetching recipes downloads and extracts tarball"""
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "fetch", env=env_dbg)
    self.assertIn("Downloading recipes from", err)
    self.assertIn("Recipes fetched successfully", err)
    self.assertEqual(code, 0)
    # Verify recipes directory is populated
    distro, release = self.get_distro_release()
    recipes_dir = self.dir_image / "recipes" / distro / release
    self.assertTrue(recipes_dir.exists(), f"Recipes directory {recipes_dir} should exist")
    # Should contain at least some recipe files
    recipe_files = list(recipes_dir.glob("*.json"))
    self.assertGreater(len(recipe_files), 0, "Should have at least one recipe file")

  def test_fetch_replaces_existing_cache(self):
    """Test that fetch replaces existing cached recipes"""
    # Create a mock cached recipe with known content
    mock_content = {
      "description": "Old cached version",
      "packages": ["old-package"]
    }
    cache_path = self.create_mock_recipe("mock-old", mock_content)
    self.assertTrue(cache_path.exists())
    # Fetch should replace the entire recipes directory
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "fetch", env=env_dbg)
    self.assertIn("Recipes fetched successfully", err)
    self.assertEqual(code, 0)
    # Mock recipe should be gone (replaced by real recipes)
    self.assertFalse(cache_path.exists(), "Mock recipe should have been replaced")

  def test_fetch_creates_recipes_directory(self):
    """Test fetch works when recipes directory doesn't exist yet"""
    # Ensure recipes dir doesn't exist
    recipes_dir = self.dir_image / "recipes"
    if recipes_dir.exists():
      shutil.rmtree(recipes_dir)
    # Fetch should create it
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "fetch", env=env_dbg)
    self.assertIn("Recipes fetched successfully", err)
    self.assertEqual(code, 0)
    self.assertTrue(recipes_dir.exists())

  def test_fetch_no_remote_configured(self):
    """Test fetch when no remote URL is configured"""
    run_cmd(self.file_image, "fim-remote", "clear")
    out, err, code = run_cmd(self.file_image, "fim-recipe", "fetch")
    self.assertEqual(out, "")
    self.assertIn("No remote URL configured", err)
    self.assertEqual(code, 125)
