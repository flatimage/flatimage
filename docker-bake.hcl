# Buildx bake definitions for the flatimage container images.
#
#   docker buildx bake            # build the dev group (default)
#   docker buildx bake --push dev # build + publish the dev images to ghcr
#   docker buildx bake local      # build the host-specific unittest image
#
# The `dev` group is the set of reusable environment images published to the
# GitHub Container Registry. `Dockerfile.rust-build` is intentionally absent:
# it stamps per-commit values and its artifacts are extracted with `docker cp`,
# so `deploy/flatimage.py` owns that build, not bake.

# Registry namespace and tag for the published development images.
variable "REGISTRY" { default = "ghcr.io/flatimage" }
variable "TAG"      { default = "latest" }

# Source URLs default to the public GitHub locations. A gitignored
# docker-bake.override.hcl (auto-loaded by buildx) swaps in the internal
# mirror without ever touching this versioned file.
variable "REMOTE_TOOLS"          { default = "https://github.com/flatimage/tools/releases/download/v3-202607042201" }
variable "FLATIMAGE_RELEASE_URL" { default = "https://github.com/flatimage/flatimage/releases/latest/download" }
variable "FLATIMAGE_REPO_URL"    { default = "https://github.com/flatimage/flatimage" }

# Host identity baked into the acceptance-test image so the in-container user
# matches the host bind mounts. No defaults: a wrong uid/gid is worse than a
# loud failure, so these must be passed explicitly (e.g. USER_UID=$(id -u)).
variable "USER_UID"   { default = "" }
variable "USER_GID"   { default = "" }
variable "DOCKER_GID" { default = "" }

# Published to ghcr: the reusable environment images.
group "default" { targets = ["dev"] }
group "dev"     { targets = ["rust-test", "mkdocs", "rustdoc"] }

# Built locally only — host-specific uid, never pushed.
group "local"   { targets = ["unittest"] }

target "rust-test" {
  context    = "."
  dockerfile = "docker/Dockerfile.rust-test"
  args       = { REMOTE_TOOLS = REMOTE_TOOLS }
  tags       = ["${REGISTRY}/rust-test:${TAG}"]
}

target "mkdocs" {
  context    = "."
  dockerfile = "docker/Dockerfile.mkdocs"
  args = {
    FLATIMAGE_RELEASE_URL = FLATIMAGE_RELEASE_URL
    FLATIMAGE_REPO_URL    = FLATIMAGE_REPO_URL
  }
  tags = ["${REGISTRY}/mkdocs:${TAG}"]
}

target "rustdoc" {
  context    = "."
  dockerfile = "docker/Dockerfile.rustdoc"
  tags       = ["${REGISTRY}/rustdoc:${TAG}"]
}

target "unittest" {
  context    = "."
  dockerfile = "docker/Dockerfile.unittest"
  args = {
    USER_UID   = USER_UID
    USER_GID   = USER_GID
    DOCKER_GID = DOCKER_GID
  }
  tags = ["flatimage-unittest:latest"]
}
