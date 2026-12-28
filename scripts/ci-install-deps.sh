#!/usr/bin/env bash
# Install the system packages needed to build and package Kibo.
# Run as root (for example: sudo bash scripts/ci-install-deps.sh) on Ubuntu
# 24.04 or another Debian/Ubuntu release; also supports Fedora/RHEL, Alpine and
# Arch package managers for native builds.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

if command -v apt-get >/dev/null 2>&1; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y --no-install-recommends \
    build-essential pkg-config libgtk-4-dev libxkbcommon-dev \
    libxkbcommon-x11-dev libwayland-dev libwayland-bin \
    wayland-protocols libxcb1-dev rpm zstd fakeroot dpkg-dev \
    gzip xz-utils ca-certificates curl python3
  if ! pkg-config --exists gtk4-layer-shell-0; then
    bash "$ROOT/scripts/wsl-install-layer-shell.sh"
  fi
elif command -v dnf >/dev/null 2>&1; then
  dnf install -y --setopt=install_weak_deps=False \
    gcc gcc-c++ make pkgconf-pkg-config gtk4-devel gtk4-layer-shell-devel \
    libxkbcommon-devel libxkbcommon-x11-devel wayland-devel wayland-protocols-devel \
    rpm-build zstd tar gzip python3
elif command -v apk >/dev/null 2>&1; then
  apk add --no-cache \
    build-base pkgconf gtk4.0-dev gtk4-layer-shell-dev libxkbcommon-dev \
    libxcb-dev wayland-dev wayland-protocols rust cargo \
    zstd tar gzip python3
elif command -v pacman >/dev/null 2>&1; then
  pacman -Sy --noconfirm --needed base-devel pkgconf gtk4 gtk4-layer-shell \
    libxkbcommon wayland wayland-protocols rust zstd tar gzip python
else
  echo "ci-install-deps.sh: unsupported package manager; install GTK 4.14+, libxkbcommon, Wayland and gtk4-layer-shell development files manually" >&2
  exit 1
fi
