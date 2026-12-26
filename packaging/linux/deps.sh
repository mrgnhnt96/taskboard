#!/bin/bash
# What building Taskboard's Linux files needs, on Ubuntu 22.04: the oldest system they run on is
# the one they're built on, because a program needs at least the C library it was built with.
# Run as root (package-linux.yml's build container).
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get install -y -q --no-install-recommends \
  build-essential ca-certificates cmake curl git pkg-config python3 zstd \
  libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libfontconfig-dev libssl-dev \
  squashfs-tools dpkg-dev file
