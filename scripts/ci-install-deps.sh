#!/usr/bin/env bash
# Install the system packages needed to build Kibo on Ubuntu 24.04 (CI and WSL2).
# Run as root: sudo bash scripts/ci-install-deps.sh
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
export DEBIAN_FRONTEND=noninteractive

apt-get update -qq
apt-get install -y --no-install-recommends \
  build-essential pkg-config libgtk-4-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libwayland-bin \
  wayland-protocols libxcb1-dev

if ! pkg-config --exists gtk4-layer-shell-0; then
  bash "$ROOT/scripts/wsl-install-layer-shell.sh"
fi
