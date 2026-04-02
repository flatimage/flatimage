#!/bin/python3

from cli.test_base import TestBase
from .common import RecipeTestBase
from cli.test_runner import run_cmd

class TestFimRecipeCLINoRoot(TestBase):
  """
  CLI validation tests that run on a fresh image with no root configured.
  Tests root-gate behavior for info/install commands.
  """

  def setUp(self):
    super().setUp()
    run_cmd(self.file_image, "fim-remote", "set",
            "https://github.com/flatimage/recipes/archive/refs/heads/v3.tar.gz")
    run_cmd(self.file_image, "fim-perms", "add", "network")

  def test_recipe_no_subcommand(self):
    """Test fim-recipe with no subcommand"""
    out, err, code = run_cmd(self.file_image, "fim-recipe")
    self.assertEqual(out, "")
    self.assertIn("Missing op for 'fim-recipe'", err)
    self.assertEqual(code, 125)

  def test_recipe_invalid_subcommand(self):
    """Test fim-recipe with invalid subcommand"""
    out, err, code = run_cmd(self.file_image, "fim-recipe", "invalid-cmd")
    self.assertEqual(out, "")
    self.assertIn("Invalid recipe operation", err)
    self.assertEqual(code, 125)

  def test_fetch_trailing_args_rejected(self):
    """Test fim-recipe fetch rejects trailing arguments"""
    out, err, code = run_cmd(self.file_image, "fim-recipe", "fetch", "extra-arg")
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments", err)
    self.assertEqual(code, 125)

  def test_info_missing_recipe_name(self):
    """Test fim-recipe info with no recipe name"""
    out, err, code = run_cmd(self.file_image, "fim-recipe", "info")
    self.assertEqual(out, "")
    self.assertIn("Missing recipe", err)
    self.assertEqual(code, 125)

  def test_install_missing_recipe_name(self):
    """Test fim-recipe install with no recipe name"""
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install")
    self.assertEqual(out, "")
    self.assertIn("Missing recipe", err)
    self.assertEqual(code, 125)

  def test_info_requires_root(self):
    """Test fim-recipe info fails when no root is configured"""
    out, err, code = run_cmd(self.file_image, "fim-recipe", "info", "gpu")
    self.assertEqual(out, "")
    self.assertIn("No root system configured", err)
    self.assertEqual(code, 125)

  def test_install_requires_root(self):
    """Test fim-recipe install fails when no root is configured"""
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "gpu")
    self.assertEqual(out, "")
    self.assertIn("No root system configured", err)
    self.assertEqual(code, 125)

  def test_fetch_no_remote_configured(self):
    """Test fetch when no remote URL is configured"""
    run_cmd(self.file_image, "fim-remote", "clear")
    out, err, code = run_cmd(self.file_image, "fim-recipe", "fetch")
    self.assertEqual(out, "")
    self.assertIn("No remote URL configured", err)
    self.assertEqual(code, 125)


class TestFimRecipeCLI(RecipeTestBase):
  """
  CLI validation tests that require a root to be configured.
  """

  def test_recipe_whitespace_only_name(self):
    """Test recipe commands with whitespace-only name"""
    out, err, code = run_cmd(self.file_image, "fim-recipe", "info", "   ")
    self.assertEqual(out, "")
    self.assertIn("Recipe '   ' not found locally", err)
    self.assertEqual(code, 125)

  def test_recipe_comma_separated_with_spaces(self):
    """Test comma-separated recipes with spaces"""
    mock1 = {"description": "recipe-a", "packages": ["pkg1"]}
    mock2 = {"description": "recipe-b", "packages": ["pkg2"]}
    self.create_mock_recipe("recipe-a", mock1)
    self.create_mock_recipe("recipe-b", mock2)
    # Test with spaces around commas
    out, err, code = run_cmd(self.file_image, "fim-recipe", "info", "recipe-a, recipe-b")
    self.assertIn("Recipe: recipe-a", out)
    self.assertIn("Description: recipe-a", out)
    self.assertIn("Recipe ' recipe-b' not found locally", err)
    self.assertEqual(code, 125)

  def test_recipe_comma_separated_empty_entries(self):
    """Test comma-separated list with empty entries"""
    mock1 = {"description": "foo", "packages": ["pkg1"]}
    mock2 = {"description": "bar", "packages": ["pkg2"]}
    self.create_mock_recipe("recipe-a", mock1)
    self.create_mock_recipe("recipe-b", mock2)
    out, err, code = run_cmd(self.file_image, "fim-recipe", "info", "recipe-a,,recipe-b")
    self.assertIn("Recipe: recipe-a", out)
    self.assertNotIn("Recipe: recipe-b", out)
    self.assertIn("Recipe '' not found locally", err)
    self.assertEqual(code, 125)

  def test_recipe_empty_name_info(self):
    """Test info with empty name"""
    out, err, code = run_cmd(self.file_image, "fim-recipe", "info", "")
    self.assertEqual(out, "")
    self.assertIn("Recipe argument is empty", err)
    self.assertEqual(code, 125)
