#!/usr/bin/env python3

import os
import sys
import shutil
import unittest
import importlib
from pathlib import Path
import inspect
import pytest

# Bindings tests
from cli.bindings.add import TestFimBindAdd
from cli.bindings.list import TestFimBindList
from cli.bindings.delete import TestFimBindDel
from cli.bindings.clear import TestFimBindClear
from cli.bindings.set import TestFimBindSet

# Boot tests
from cli.boot.set import TestFimBootSet
from cli.boot.show import TestFimBootShow
from cli.boot.clear import TestFimBootClear
from cli.boot.cli import TestFimBootCLI

# Capsule tests
from cli.capsule.add import TestFimCapsuleAdd
from cli.capsule.delete import TestFimCapsuleDel
from cli.capsule.set import TestFimCapsuleSet
from cli.capsule.list import TestFimCapsuleList
from cli.capsule.clear import TestFimCapsuleClear

# Options tests
from cli.options.add import TestFimOptionsAdd
from cli.options.delete import TestFimOptionsDel
from cli.options.set import TestFimOptionsSet
from cli.options.list import TestFimOptionsList
from cli.options.clear import TestFimOptionsClear
from cli.options.env import TestFimOptionsEnv

# Desktop tests
from cli.desktop.manifest import TestFimDesktopManifest
from cli.desktop.integrations import TestFimDesktopIntegrations
from cli.desktop.entry import TestFimDesktopEntry
from cli.desktop.mimetype import TestFimDesktopMimetype
from cli.desktop.icon import TestFimDesktopIcon

# Environment tests
from cli.environment.add import TestFimEnvAdd
from cli.environment.delete import TestFimEnvDel
from cli.environment.list import TestFimEnvList
from cli.environment.clear import TestFimEnvClear
from cli.environment.set import TestFimEnvSet
from cli.environment.cli import TestFimEnvCli
from cli.environment.identity import TestFimEnvIdentity

# Exec tests
from cli.execute.execute import TestFimExec

# # Instance tests
from cli.instance.cli import TestFimInstanceCli
from cli.instance.exec import TestFimInstanceExec
from cli.instance.list import TestFimInstanceList

# Layer tests
from cli.layer.overlay_save import TestFimLayerOverlaySave
from cli.layer.stack_add import TestFimLayerStackAdd
from cli.layer.stack_list import TestFimLayerStackList

# Overlay tests
from cli.overlay.set import TestFimOverlaySet
from cli.overlay.show import TestFimOverlayShow
from cli.overlay.clear import TestFimOverlayClear

# Permissions tests
from cli.permissions.add import TestFimPermsAdd
from cli.permissions.delete import TestFimPermsDel
from cli.permissions.list import TestFimPermsList
from cli.permissions.clear import TestFimPermsClear
from cli.permissions.set import TestFimPermsSet

# Portal tests
from cli.portal.portal import TestFimPortal
from cli.portal.portal_guest import TestFimPortalGuest

# Recipe tests
from cli.recipe.cli import TestFimRecipeCLI, TestFimRecipeCLINoRoot
from cli.recipe.fetch import TestFimRecipeFetch
from cli.recipe.info import TestFimRecipeInfo
from cli.recipe.install import TestFimRecipeInstall
from cli.recipe.list import TestFimRecipeList

# Remote tests
from cli.remote.cli import TestFimRemoteCli
from cli.remote.set import TestFimRemoteSet
from cli.remote.show import TestFimRemoteShow
from cli.remote.clear import TestFimRemoteClear
from cli.remote.workflow import TestFimRemoteWorkflow

# Root tests (multi-root)
from cli.root.cli import TestFimRootCli
from cli.root.install import TestFimRootInstall
from cli.root.install_override import TestFimRootInstallOverride
from cli.root.system_list import TestFimRootSystemList
from cli.root.system_use import TestFimRootSystemUse
from cli.root.system_show import TestFimRootSystemShow
from cli.root.remote_list import TestFimRootRemoteList
from cli.root.release_list import TestFimRootReleaseList
from cli.root.search import TestFimRootSearch
from cli.root.query import TestFimRootQuery
from cli.root.workflow import TestFimRootWorkflow
from cli.root.recovery import TestFimRootRecovery
from cli.root.idempotency import TestFimRootIdempotency
from cli.root.multi_commit import TestFimRootMultiCommit

# Unshare tests
from cli.unshare.add import TestFimUnshareAdd
from cli.unshare.set import TestFimUnshareSet
from cli.unshare.delete import TestFimUnshareDel
from cli.unshare.clear import TestFimUnshareClear
from cli.unshare.list import TestFimUnshareList

# IO tests (exact stdout / stderr / exit code per OUTPUT_DESIGN_PROPOSAL.md)
from cli.io.overlay import TestIoFimOverlay
from cli.io.remote import TestIoFimRemote
from cli.io.boot import TestIoFimBoot
from cli.io.perms import TestIoFimPerms
from cli.io.options import TestIoFimOptions
from cli.io.unshare import TestIoFimUnshare
from cli.io.env import TestIoFimEnv
from cli.io.bind import TestIoFimBind
from cli.io.version import TestIoFimVersion
from cli.io.instance import TestIoFimInstance
from cli.io.layer import TestIoFimLayer
from cli.io.root import TestIoFimRoot
from cli.io.help import TestIoFimHelp
from cli.io.exec import TestIoFimExec
from cli.io.recipe import TestIoFimRecipe
from cli.io.desktop import TestIoFimDesktop

# Misc tests
from misc.fim_dir_data import TestFimDirData
from misc.fim_layers import TestFimLayers
from misc.fuse import TestFuseFailure

def suite():
  suite = unittest.TestSuite()
  # Bindings tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimBindAdd))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimBindList))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimBindDel))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimBindClear))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimBindSet))
  # Boot tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimBootSet))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimBootShow))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimBootClear))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimBootCLI))
  # Capsule tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimCapsuleAdd))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimCapsuleDel))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimCapsuleSet))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimCapsuleList))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimCapsuleClear))
  # Options tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimOptionsAdd))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimOptionsDel))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimOptionsSet))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimOptionsList))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimOptionsClear))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimOptionsEnv))
  # Desktop tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimDesktopManifest))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimDesktopIntegrations))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimDesktopEntry))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimDesktopMimetype))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimDesktopIcon))
  # Environment tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimEnvAdd))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimEnvDel))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimEnvList))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimEnvClear))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimEnvSet))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimEnvCli))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimEnvIdentity))
  # Exec tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimExec))
  # Instance tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimInstanceCli))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimInstanceExec))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimInstanceList))
  # Layer tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimLayerOverlaySave))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimLayerStackAdd))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimLayerStackList))
  # Overlay tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimOverlaySet))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimOverlayShow))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimOverlayClear))
  # Permissions tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimPermsAdd))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimPermsDel))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimPermsList))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimPermsClear))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimPermsSet))
  # Portal tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimPortal))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimPortalGuest))
  # Recipe tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRecipeCLINoRoot))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRecipeCLI))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRecipeFetch))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRecipeInfo))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRecipeInstall))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRecipeList))
  # Remote tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRemoteCli))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRemoteSet))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRemoteShow))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRemoteClear))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRemoteWorkflow))
  # Root tests (multi-root)
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootCli))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootInstall))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootInstallOverride))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootSystemList))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootSystemUse))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootSystemShow))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootRemoteList))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootReleaseList))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootSearch))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootQuery))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootWorkflow))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootRecovery))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootIdempotency))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimRootMultiCommit))
  # Unshare tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimUnshareAdd))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimUnshareSet))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimUnshareDel))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimUnshareClear))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimUnshareList))
  # IO tests (exact stdout / stderr / exit code)
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimOverlay))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimRemote))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimBoot))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimPerms))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimOptions))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimUnshare))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimEnv))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimBind))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimVersion))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimInstance))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimLayer))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimRoot))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimHelp))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimExec))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimRecipe))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestIoFimDesktop))
  # Misc tests
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimDirData))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFimLayers))
  suite.addTest(unittest.TestLoader().loadTestsFromTestCase(TestFuseFailure))
  return suite

if __name__ == '__main__':
  # Resolve script directory
  DIR_SCRIPT = Path(os.path.dirname(__file__))
  # Get input argument
  if len(sys.argv) < 2:
    print("Input image is missing", file=sys.stderr)
    sys.exit(1)
  os.environ["FILE_IMAGE_SRC"] = sys.argv[1]
  os.environ["DIR_DATA"] = str(DIR_SCRIPT / "data")
  os.environ["FILE_IMAGE"] = str(DIR_SCRIPT / "data" / "app.flatimage")
  os.environ["DIR_IMAGE"] = str(DIR_SCRIPT / "data" / ".app.flatimage.data")
  # Collect test modules and class names from suite
  def collect_info(s):
    classes, modules = set(), set()
    for item in s:
      if isinstance(item, unittest.TestSuite):
        c, m = collect_info(item)
        classes.update(c)
        modules.update(m)
      else:
        cls = type(item)
        classes.add(cls.__name__)
        modules.add(cls.__module__)
    return classes, modules
  classes, modules = collect_info(suite())
  sys.exit(pytest.main([
    "-v",
    "--tb=long",
    "--showlocals",
    "--durations=0",
    "--pyargs",
    "--import-mode=importlib",
    "--rootdir", str(DIR_SCRIPT),
    "-p", "no:cacheprovider",
    "-k", " or ".join(classes),
  ] + list(modules)))
