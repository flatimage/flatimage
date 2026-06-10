#!/bin/python3

from cli.root.common import RootTestBase


class TestFimRootIncremental(RootTestBase):
  """Installs after a commit are incremental: the merged build view exposes the
  committed record and base files, so flatroot skips what the layers carry."""

  def upper_root(self, name):
    return self.dir_image / "roots" / name

  def test_install_commit_reinstall_writes_nothing(self):
    """Init A → commit → identical init A → upper stays empty (no re-extraction)"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    # The commit pruned the upper; the record now lives in the layer
    out, err, code = self.init_root("debian:bookworm", "bash")
    self.assertEqual(code, 0)
    upper = self.upper_root("debian-bookworm")
    self.assertFalse((upper / "usr" / "bin" / "bash").exists())

  def test_install_commit_extend_extracts_only_delta(self):
    """Init A → commit → init A + extra package → upper holds only the delta"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    out, err, code = self.init_root("debian:bookworm", "bash", "jq")
    self.assertEqual(code, 0)
    upper = self.upper_root("debian-bookworm")
    self.assertTrue((upper / "usr" / "bin" / "jq").exists())
    self.assertFalse((upper / "usr" / "bin" / "bash").exists())
    # Both the layered base and the delta work in the container
    out, err, code = self.exec_cmd("bash", "-c", "echo ok")
    self.assertEqual(code, 0)
    self.assertEqual(out, "ok")
    out, err, code = self.exec_cmd("jq", "--version")
    self.assertEqual(code, 0)

  def test_postinstall_runs_against_merged_tree(self):
    """Init A → commit → install a package whose maintainer script runs base
    binaries living in the layer (bash, sed, find) — the merged view makes the
    replay succeed and its output lands in the upper.
    The assertion matches the layerless baseline: ca-certificates' postinst
    generates /etc/ca-certificates.conf (the cert bundle itself is not produced
    by flatroot's replay even on a fresh layerless install)."""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    out, err, code = self.init_root("debian:bookworm", "ca-certificates")
    self.assertEqual(code, 0)
    # The postinst ran through the merge and wrote its output into the upper
    conf = self.upper_root("debian-bookworm") / "etc" / "ca-certificates.conf"
    self.assertTrue(conf.exists())
    self.assertGreater(conf.stat().st_size, 0)
    self.assertIn("update-ca-certificates(8)", conf.read_text())
    # And the runtime view agrees
    out, err, code = self.exec_cmd("bash", "-c",
      "grep -c 'update-ca-certificates(8)' /etc/ca-certificates.conf")
    self.assertEqual(code, 0)
    self.assertGreater(int(out), 0)

  def test_record_recommits_cumulatively(self):
    """Delta install → second commit → third install is again a no-op:
    the freshest record always rides the topmost layer"""
    self.init_root("debian:bookworm", "bash")
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    out, err, code = self.init_root("debian:bookworm", "bash", "jq")
    self.assertEqual(code, 0)
    out, err, code = self.commit_binary()
    self.assertEqual(code, 0)
    out, err, code = self.init_root("debian:bookworm", "bash", "jq")
    self.assertEqual(code, 0)
    upper = self.upper_root("debian-bookworm")
    self.assertFalse((upper / "usr" / "bin" / "jq").exists())
    self.assertFalse((upper / "usr" / "bin" / "bash").exists())
