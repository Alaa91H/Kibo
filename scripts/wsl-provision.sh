#!/usr/bin/env bash
# Provision the WSL Ubuntu 24.04 environment used for Kibo Phase 0 spikes.
# Run as root inside WSL:  wsl -d Ubuntu-24.04 -u root -- bash scripts/wsl-provision.sh
set -u

export DEBIAN_FRONTEND=noninteractive

PKGS=(
  # Toolchain / build
  build-essential pkg-config clang libclang-dev
  # GTK4 stack (prompt section 5)
  libgtk-4-dev libadwaita-1-dev libgtk4-layer-shell-dev
  # Wayland / XKB
  libxkbcommon-dev libxkbcommon-tools libwayland-dev wayland-protocols wayland-utils
  # Data / audio
  libsqlite3-dev libpipewire-0.3-dev
  # Compositor + tools for headless wlroots tests
  sway grim wl-clipboard
  # X11 test environment
  xvfb openbox xdotool x11-utils xclip
  # Accessibility / test helpers
  at-spi2-core dbus-x11 python3-gi gir1.2-gtk-4.0 fonts-noto-core fonts-noto-color-emoji
)

apt-get update -qq || exit 1

AVAILABLE=()
MISSING=()
for p in "${PKGS[@]}"; do
  if apt-cache show "$p" >/dev/null 2>&1; then
    AVAILABLE+=("$p")
  else
    MISSING+=("$p")
  fi
done

echo "Installing ${#AVAILABLE[@]} packages..."
apt-get install -y --no-install-recommends "${AVAILABLE[@]}" || exit 1

echo "Missing package names (not in this Ubuntu release): ${MISSING[*]:-none}"
sway --version 2>&1 | head -1
