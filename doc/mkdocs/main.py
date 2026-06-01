"""
MkDocs macros module — exposes selected environment variables to templates.
"""
import os

def define_env(env):
    for var in ["FLATIMAGE_RELEASE_URL", "FLATIMAGE_REPO_URL"]:
        env.variables[var] = os.environ.get(var, "")
