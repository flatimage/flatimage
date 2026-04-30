#!/bin/python3

import os
import shutil
from .common import RecipeTestBase
from cli.test_runner import run_cmd

class TestFimRecipeInstall(RecipeTestBase):
  """
  Test suite for fim-recipe install command:
  - Install packages from recipes via flatroot
  - Handle cached and uncached recipes
  - Process recipe dependencies
  - Desktop integration
  """

  # ===========================================================================
  # fim-recipe install Tests
  # ===========================================================================

  def test_install_auto_fetches_when_not_cached(self):
    """Test install triggers tarball fetch when recipes dir is missing"""
    # Ensure recipes dir doesn't exist
    recipes_dir = self.dir_image / "recipes"
    if recipes_dir.exists():
      shutil.rmtree(recipes_dir)
    # Install should auto-fetch and then install
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "xorg", env=env_dbg)
    self.assertIn("Downloading recipes from", err)
    self.assertIn("Recipes fetched successfully", err)
    self.assertIn("Installing", err)
    self.assertEqual(code, 0)
    # Verify xorg packages were installed (libx11 is a core xorg package)
    out, _, code = run_cmd(self.file_image, "fim-exec", "sh", "-c", "find /usr/lib -name 'libX11.so*'")
    self.assertEqual(code, 0)
    self.assertNotEqual(out, "", "libX11 should be present after xorg install")

  def test_install_skips_fetch_when_cached(self):
    """Test no fetch happens if recipes are already cached"""
    # First fetch to populate cache
    run_cmd(self.file_image, "fim-recipe", "fetch")
    # Install should not fetch again
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "xorg", env=env_dbg)
    self.assertNotIn("Downloading recipes from", err)
    self.assertIn("Installing", err)
    self.assertEqual(code, 0)
    # Verify xorg packages were installed (libx11 is a core xorg package)
    out, _, code = run_cmd(self.file_image, "fim-exec", "sh", "-c", "find /usr/lib -name 'libX11.so*'")
    self.assertEqual(code, 0)
    self.assertNotEqual(out, "", "libX11 should be present after xorg install")

  def test_install_recipe_cached(self):
    """Test install with a locally cached mock recipe"""
    mock_content = {"description": "mock", "packages": ["htop"]}
    self.create_mock_recipe("htop", mock_content)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "htop", env=env_dbg)
    self.assertIn("Installing", err)
    self.assertNotIn("E::", err)
    self.assertEqual(code, 0)
    # Verify package was actually installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "htop")
    self.assertEqual(code, 0, "htop should be installed")

  def test_install_multiple_recipes(self):
    """Test installing multiple recipes"""
    mock1 = {"description": "htop", "packages": ["htop"]}
    mock2 = {"description": "bmon", "packages": ["bmon"]}
    self.create_mock_recipe("htop", mock1)
    self.create_mock_recipe("bmon", mock2)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "htop", "bmon", env=env_dbg)
    self.assertIn("Installing", err)
    self.assertNotIn("E::", err)
    self.assertEqual(code, 0)
    # Verify both packages were actually installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "htop")
    self.assertEqual(code, 0, "htop should be installed")
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "bmon")
    self.assertEqual(code, 0, "bmon should be installed")

  def test_install_invalid_recipe_name(self):
    """Test install with non-existent recipe in cache"""
    # Fetch to populate cache, then try a recipe that doesn't exist
    run_cmd(self.file_image, "fim-recipe", "fetch")
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "nonexistent-install")
    self.assertIn("not found locally", err)
    self.assertEqual(code, 125)

  # ===========================================================================
  # Dependencies Tests
  # ===========================================================================

  def test_install_dependency_packages_included(self):
    """Test that dependency recipe packages are collected for install"""
    dep_recipe = {
      "description": "Dependency",
      "packages": ["firefox-esr"]
    }
    main_recipe = {
      "description": "Main app",
      "packages": ["gimp"],
      "dependencies": ["dep-recipe"]
    }
    self.create_mock_recipe("dep-recipe", dep_recipe)
    self.create_mock_recipe("main-with-dep", main_recipe)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "main-with-dep", env=env_dbg)
    self.assertIn("Installing", err)
    self.assertEqual(code, 0)
    # Verify both packages were actually installed
    out, _, code = run_cmd(self.file_image, "fim-exec", "which", "firefox-esr")
    self.assertEqual(code, 0, "firefox-esr should be installed from dependency recipe")
    out, _, code = run_cmd(self.file_image, "fim-exec", "which", "gimp")
    self.assertEqual(code, 0, "gimp should be installed from main recipe")

  def test_install_with_missing_dependency(self):
    """Test install fails when dependency recipe is missing from cache"""
    recipe = {
      "description": "foo",
      "dependencies": ["nonexistent-dep"],
      "packages": ["pkg"]
    }
    self.create_mock_recipe("foo", recipe)
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "foo")
    self.assertIn("Could not load dependency recipe", err)
    self.assertEqual(code, 125)

  def test_recipe_only_dependencies_no_packages(self):
    """Test recipe with only dependencies but missing description"""
    foo = {"dependencies": ["xorg"]}
    self.create_mock_recipe("foo", foo)
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "foo")
    self.assertIn("Missing 'description' field", err)
    self.assertEqual(code, 125)

  def test_install_fetch_recipe_with_dependencies(self):
    """Test install with real recipe that has dependencies"""
    # Fetch all recipes first
    run_cmd(self.file_image, "fim-recipe", "fetch")
    # Install a recipe with known dependencies
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "supertuxkart", env=env_dbg)
    self.assertIn("Installing", err)
    self.assertEqual(code, 0)
    # Verify supertuxkart was installed (/usr/games is not in default PATH)
    _, _, code = run_cmd(self.file_image, "fim-exec", "test", "-x", "/usr/games/supertuxkart")
    self.assertEqual(code, 0, "supertuxkart should be installed")

  # ===========================================================================
  # Desktop Integration Tests
  # ===========================================================================

  def test_install_recipe_with_desktop_integration(self):
    """Test that desktop integration is applied when recipe contains desktop field"""
    recipe = {
      "description": "Test app with desktop integration",
      "packages": ["htop"],
      "desktop": {
        "name": "Test App",
        "icon": "https://upload.wikimedia.org/wikipedia/commons/5/5d/Breezeicons-apps-48-htop.svg",
        "categories": ["Utility", "System"]
      }
    }
    self.create_mock_recipe("test-desktop", recipe)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "test-desktop", env=env_dbg)
    self.assertIn("Found desktop integration in recipe 'test-desktop'", err)
    self.assertIn("Setting up desktop integration from recipe", err)
    self.assertIn("Desktop manifest applied successfully", err)
    self.assertNotIn("E::", err)
    self.assertEqual(code, 0)
    # Verify package was installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "htop")
    self.assertEqual(code, 0, "htop should be installed")

  def test_install_recipe_without_desktop_integration(self):
    """Test that install works normally when recipe has no desktop field"""
    recipe = {
      "description": "Test app without desktop integration",
      "packages": ["htop"]
    }
    self.create_mock_recipe("test-no-desktop", recipe)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "test-no-desktop", env=env_dbg)
    self.assertNotIn("Found desktop integration", err)
    self.assertNotIn("Setting up desktop integration", err)
    self.assertNotIn("E::", err)
    self.assertEqual(code, 0)
    # Verify package was installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "htop")
    self.assertEqual(code, 0, "htop should be installed")

  def test_install_multiple_recipes_last_desktop_wins(self):
    """Test that when installing multiple recipes, the last desktop integration is used"""
    recipe1 = {
      "description": "First app",
      "packages": ["htop"],
      "desktop": {
        "name": "First App",
        "icon": "https://upload.wikimedia.org/wikipedia/commons/8/83/Steam_icon_logo.svg",
        "categories": ["Utility"]
      }
    }
    recipe2 = {
      "description": "Second app",
      "packages": ["htop"],
      "desktop": {
        "name": "Second App",
        "icon": "https://upload.wikimedia.org/wikipedia/commons/3/37/Logo_de_SuperTuxKart.png",
        "categories": ["System"]
      }
    }
    self.create_mock_recipe("first-app", recipe1)
    self.create_mock_recipe("second-app", recipe2)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "first-app", "second-app",
                              env=env_dbg)
    self.assertIn("Found desktop integration in recipe 'first-app'", err)
    self.assertIn("Found desktop integration in recipe 'second-app'", err)
    self.assertIn("Setting up desktop integration from recipe", err)
    self.assertNotIn("E::", err)
    self.assertEqual(code, 0)
    # Verify package was installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "htop")
    self.assertEqual(code, 0, "htop should be installed")

  def test_install_desktop_integration_with_url_icon_svg(self):
    """Test desktop integration with a URL SVG icon"""
    recipe = {
      "description": "App with SVG URL icon",
      "packages": ["htop"],
      "desktop": {
        "name": "Steam Test",
        "icon": "https://upload.wikimedia.org/wikipedia/commons/8/83/Steam_icon_logo.svg",
        "categories": ["Game"]
      }
    }
    self.create_mock_recipe("url-icon-svg", recipe)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "url-icon-svg", env=env_dbg)
    self.assertIn("Found desktop integration in recipe 'url-icon-svg'", err)
    self.assertIn("Setting up desktop integration from recipe", err)
    self.assertEqual(code, 0)
    # Verify package was installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "htop")
    self.assertEqual(code, 0, "htop should be installed")

  def test_install_desktop_integration_with_url_icon_png(self):
    """Test desktop integration with a URL PNG icon"""
    recipe = {
      "description": "App with PNG URL icon",
      "packages": ["htop"],
      "desktop": {
        "name": "SuperTuxKart Test",
        "icon": "https://upload.wikimedia.org/wikipedia/commons/3/37/Logo_de_SuperTuxKart.png",
        "categories": ["Game"]
      }
    }
    self.create_mock_recipe("url-icon-png", recipe)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "url-icon-png", env=env_dbg)
    self.assertIn("Found desktop integration in recipe 'url-icon-png'", err)
    self.assertIn("Setting up desktop integration from recipe", err)
    self.assertIn("Desktop manifest applied successfully", err)
    self.assertEqual(code, 0)
    # Verify package was installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "htop")
    self.assertEqual(code, 0, "htop should be installed")

  def test_install_desktop_integration_with_integrations_field(self):
    """Test desktop integration with explicit integrations field"""
    recipe = {
      "description": "App with integrations",
      "packages": ["htop"],
      "desktop": {
        "name": "Integration Test",
        "icon": "https://upload.wikimedia.org/wikipedia/commons/5/5d/Breezeicons-apps-48-htop.svg",
        "integrations": ["ENTRY", "ICON"],
        "categories": ["Development"]
      }
    }
    self.create_mock_recipe("integrations", recipe)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "integrations", env=env_dbg)
    self.assertIn("Found desktop integration in recipe 'integrations'", err)
    self.assertIn("Setting up desktop integration from recipe", err)
    self.assertIn("Desktop manifest applied successfully", err)
    self.assertEqual(code, 0)
    # Verify package was installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "htop")
    self.assertEqual(code, 0, "htop should be installed")

  def test_install_recipe_with_dependencies_and_desktop(self):
    """Test that desktop integration works with recipe dependencies"""
    dep_recipe = {
      "description": "Dependency",
      "packages": ["htop"]
    }
    main_recipe = {
      "description": "Main app with desktop",
      "packages": ["htop"],
      "dependencies": ["dep-recipe"],
      "desktop": {
        "name": "Main App",
        "icon": "https://upload.wikimedia.org/wikipedia/commons/5/5d/Breezeicons-apps-48-htop.svg",
        "categories": ["Utility"]
      }
    }
    self.create_mock_recipe("dep-recipe", dep_recipe)
    self.create_mock_recipe("main-with-desktop", main_recipe)
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "main-with-desktop", env=env_dbg)
    self.assertIn("Found desktop integration in recipe 'main-with-desktop'", err)
    self.assertIn("Setting up desktop integration from recipe", err)
    self.assertEqual(code, 0)
    # Verify package was installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "htop")
    self.assertEqual(code, 0, "htop should be installed")

  def test_install_real_recipe_firefox_desktop(self):
    """Test installing real Firefox recipe which includes desktop integration"""
    # Fetch all recipes
    run_cmd(self.file_image, "fim-recipe", "fetch")
    env_dbg = {**os.environ, "FIM_DEBUG": "1"}
    out, err, code = run_cmd(self.file_image, "fim-recipe", "install", "firefox", env=env_dbg)
    self.assertIn("Found desktop integration in recipe 'firefox'", err)
    self.assertIn("Setting up desktop integration from recipe", err)
    self.assertEqual(code, 0)
    # Verify firefox was installed
    _, _, code = run_cmd(self.file_image, "fim-exec", "which", "firefox-esr")
    self.assertEqual(code, 0, "firefox-esr should be installed")
