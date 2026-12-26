#!/bin/bash
# What packaging/linux/install-check.sh uses, on Ubuntu or Fedora: virtual screens, the software Vulkan
# driver and a few tools. Nothing here is for building, so a library Taskboard needs and doesn't bring
# shows up missing. Run as root.
set -euo pipefail
if command -v apt-get >/dev/null; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -q
  apt-get install -y -q --no-install-recommends \
    xvfb openbox xdotool imagemagick sway grim mesa-vulkan-drivers fonts-dejavu-core \
    libglib2.0-bin desktop-file-utils curl git python3 procps fuse3 dbus-user-session
else
  dnf install -y -q --setopt=install_weak_deps=False \
    xorg-x11-server-Xvfb openbox xdotool ImageMagick sway grim mesa-vulkan-drivers dejavu-sans-fonts \
    glib2 desktop-file-utils curl git python3 procps-ng fuse3 dbus-daemon findutils
fi
