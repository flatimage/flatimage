#!/bin/python3

from .common import RecipeTestBase
from cli.test_runner import run_cmd, run_cmd_raw


class TestFimRecipeList(RecipeTestBase):
  """
  Test suite for fim-recipe list command:
  - List cached recipes grouped by distribution and release
  - Plain (dotted KEY=VALUE) and JSON formats
  - Empty cache case
  """

  def test_list_empty_cache(self):
    """List on a populated root but no cached recipes is silent."""
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "list")
    self.assertEqual(out, "")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_empty_cache_json(self):
    """List with --format=json on empty cache emits an empty JSON object."""
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "list", "--format=json")
    self.assertEqual(out, "{}\n")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)

  def test_list_single_recipe_plain(self):
    """List shows a single cached recipe in dotted form."""
    self.create_mock_recipe("audio", {"description": "audio", "packages": ["alsa"]})
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "list")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    distro, release = self.get_distro_release()
    self.assertEqual(out, f"recipe.{distro}.{release}.0=audio\n")

  def test_list_multiple_recipes_sorted(self):
    """List sorts recipes alphabetically within a release group."""
    self.create_mock_recipe("xorg", {"description": "x", "packages": ["xorg"]})
    self.create_mock_recipe("audio", {"description": "a", "packages": ["alsa"]})
    self.create_mock_recipe("gpu", {"description": "g", "packages": ["mesa"]})
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "list")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    distro, release = self.get_distro_release()
    expected = (
      f"recipe.{distro}.{release}.0=audio\n"
      f"recipe.{distro}.{release}.1=gpu\n"
      f"recipe.{distro}.{release}.2=xorg\n"
    )
    self.assertEqual(out, expected)

  def test_list_format_json(self):
    """JSON output preserves the nested object/array structure."""
    self.create_mock_recipe("audio", {"description": "a", "packages": ["alsa"]})
    self.create_mock_recipe("gpu", {"description": "g", "packages": ["mesa"]})
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "list", "--format=json")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    distro, release = self.get_distro_release()
    expected = (
      "{\n"
      "  \"recipe\": {\n"
      f"    \"{distro}\": {{\n"
      f"      \"{release}\": [\n"
      "        \"audio\",\n"
      "        \"gpu\"\n"
      "      ]\n"
      "    }\n"
      "  }\n"
      "}\n"
    )
    self.assertEqual(out, expected)

  def test_list_skips_non_json_files(self):
    """Files without a .json extension are ignored."""
    distro, release = self.get_distro_release()
    cache_dir = self.dir_image / "recipes" / distro / release
    cache_dir.mkdir(parents=True, exist_ok=True)
    (cache_dir / "README.txt").write_text("not a recipe\n")
    self.create_mock_recipe("real", {"description": "r", "packages": ["pkg"]})
    out, err, code = run_cmd_raw(self.file_image, "fim-recipe", "list")
    self.assertEqual(err, "")
    self.assertEqual(code, 0)
    self.assertEqual(out, f"recipe.{distro}.{release}.0=real\n")
