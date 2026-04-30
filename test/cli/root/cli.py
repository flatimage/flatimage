#!/bin/python3

from cli.root.common import RootTestBase
from cli.test_runner import run_cmd


class TestFimRootCli(RootTestBase):
  """Test fim-root CLI parser error paths"""

  def test_no_subcommand_errors(self):
    """'fim-root' alone must error with the missing-subcommand message"""
    out, err, code = run_cmd(self.file_image, "fim-root")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Missing subcommand for fim-root", err)

  def test_unknown_subcommand_errors(self):
    """An unrecognized top-level subcommand must error"""
    out, err, code = run_cmd(self.file_image, "fim-root", "foo")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Invalid root subcommand", err)

  def test_unknown_system_verb_errors(self):
    """An unrecognized system verb must produce an explicit error"""
    out, err, code = run_cmd(self.file_image, "fim-root", "system", "foo")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Invalid system operation", err)

  def test_missing_system_verb_errors(self):
    """'fim-root system' with no verb must error"""
    out, err, code = run_cmd(self.file_image, "fim-root", "system")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Missing op for 'fim-root system'", err)

  def test_system_list_rejects_extra_args(self):
    """'system list' takes no arguments"""
    out, err, code = run_cmd(self.file_image, "fim-root", "system", "list", "extra")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-root system list:", err)

  def test_system_show_rejects_extra_args(self):
    """'system show' takes no arguments"""
    out, err, code = run_cmd(self.file_image, "fim-root", "system", "show", "extra")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("Trailing arguments for fim-root system show:", err)

  def test_system_use_requires_one_argument(self):
    """'system use' takes exactly one argument"""
    out, err, code = run_cmd(self.file_image, "fim-root", "system", "use")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("'fim-root system use' takes exactly one argument", err)

    out, err, code = run_cmd(self.file_image, "fim-root", "system", "use", "a", "b")
    self.assertNotEqual(code, 0)
    self.assertEqual(out, "")
    self.assertIn("'fim-root system use' takes exactly one argument", err)
