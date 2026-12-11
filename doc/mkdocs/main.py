"""
MkDocs macros module — exposes selected environment variables to templates.

Falls back to the public GitHub URLs when a variable is unset or empty, so a
build with no environment still produces working links.
"""
import os

DEFAULTS = {
    "FLATIMAGE_RELEASE_URL": "https://github.com/flatimage/flatimage/releases/latest/download",
    "FLATIMAGE_REPO_URL": "https://github.com/flatimage/flatimage",
}


def define_env(env):
    for var, default in DEFAULTS.items():
        env.variables[var] = os.environ.get(var) or default
