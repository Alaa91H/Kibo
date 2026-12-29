#!/usr/bin/env bash
# Shared helpers for Kibo packaging scripts. Source this file from scripts
# under scripts/; it derives the repository root from its own location.

PKG_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PKG_MAINTAINER="Alaa Hussein <143001551+Alaa91H@users.noreply.github.com>"
PKG_HOMEPAGE="https://github.com/Alaa91H/Kibo"

info() { printf '%s\n' "$*" >&2; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

resolve_arch() {
  local raw="${ARCH:-$(uname -m)}"
  case "$raw" in
    x86_64|amd64|x64) printf 'x86_64\n' ;;
    aarch64|arm64) printf 'aarch64\n' ;;
    *) die "unsupported architecture '$raw' (supported: x86_64, aarch64)" ;;
  esac
}

deb_arch() {
  case "$(resolve_arch)" in
    x86_64) printf 'amd64\n' ;;
    aarch64) printf 'arm64\n' ;;
    *) die "unsupported Debian architecture" ;;
  esac
}

resolve_version() {
  local value="${VERSION:-}"
  if [[ -z "$value" && -n "${GITHUB_REF_NAME:-}" && "${GITHUB_REF_NAME}" == v* ]]; then
    value="$GITHUB_REF_NAME"
  fi
  if [[ -z "$value" ]]; then
    value="$(git -C "$PKG_ROOT" describe --tags --exact-match --match 'v*' 2>/dev/null || true)"
  fi
  value="${value#v}"
  [[ -n "$value" ]] || value="0.0.0"
  if ! [[ "$value" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$ ]]; then
    die "invalid version '$value'"
  fi
  printf '%s\n' "$value"
}

linux_asset_name() {
  local distro="$1" arch="$2" version="$3" extension="$4"
  [[ -n "$distro" && -n "$arch" && -n "$version" && -n "$extension" ]] \
    || die "linux_asset_name needs distribution, architecture, version and extension"
  printf 'kibo-linux-%s-%s-%s.%s\n' "$distro" "$arch" "$version" "$extension"
}

parse_binary_arg() {
  PKG_BIN="${KIBO_BIN:-$PKG_ROOT/target/release/kibo}"
  while (($# > 0)); do
    case "$1" in
      --binary)
        [[ $# -ge 2 ]] || die "--binary needs a path"
        PKG_BIN="$2"
        shift 2
        ;;
      -h|--help)
        usage
        exit 0
        ;;
      *) die "unknown argument: $1 (try --help)" ;;
    esac
  done
}

require_binary() {
  [[ -x "$PKG_BIN" ]] || die "binary not found or not executable: $PKG_BIN (build with scripts/build-release.sh)"
}

find_layer_shell_lib() {
  if [[ -n "${KIBO_LAYER_SHELL_LIB:-}" ]]; then
    [[ -f "$KIBO_LAYER_SHELL_LIB" ]] || die "KIBO_LAYER_SHELL_LIB is not a file: $KIBO_LAYER_SHELL_LIB"
    printf '%s\n' "$KIBO_LAYER_SHELL_LIB"
    return
  fi

  local machine candidate libdir
  machine="$(uname -m)"

  if command -v pkg-config >/dev/null 2>&1; then
    libdir="$(pkg-config --variable=libdir gtk4-layer-shell-0 2>/dev/null || true)"
    if [[ -n "$libdir" && -f "$libdir/libgtk4-layer-shell.so.0" ]]; then
      printf '%s\n' "$libdir/libgtk4-layer-shell.so.0"
      return
    fi
  fi

  if command -v ldconfig >/dev/null 2>&1; then
    candidate="$(ldconfig -p 2>/dev/null | awk '/libgtk4-layer-shell\.so\.0[[:space:]]/{print $NF; exit}')"
    if [[ -n "$candidate" && -f "$candidate" ]]; then
      printf '%s\n' "$candidate"
      return
    fi
  fi

  for candidate in \
    "$PKG_ROOT/target/release/libgtk4-layer-shell.so.0" \
    "${KIBO_SYSROOT:-}/usr/lib/$machine-linux-gnu/libgtk4-layer-shell.so.0" \
    "$HOME/sysroot/usr/lib/$machine-linux-gnu/libgtk4-layer-shell.so.0" \
    "/usr/lib/$machine-linux-gnu/libgtk4-layer-shell.so.0" \
    "/usr/lib64/libgtk4-layer-shell.so.0" \
    "/usr/lib/libgtk4-layer-shell.so.0" \
    "/usr/local/lib/libgtk4-layer-shell.so.0" \
    "/usr/local/lib/$machine-linux-gnu/libgtk4-layer-shell.so.0"; do
    if [[ -n "$candidate" && -f "$candidate" ]]; then
      printf '%s\n' "$candidate"
      return
    fi
  done

  die "libgtk4-layer-shell.so.0 not found; set KIBO_LAYER_SHELL_LIB or build the library with scripts/wsl-install-layer-shell.sh"
}

check_runpath() {
  local binary="$1"
  if command -v readelf >/dev/null 2>&1; then
    if ! readelf -d "$binary" 2>/dev/null | grep -Fq '$ORIGIN/../lib/kibo'; then
      die "binary $binary lacks the \$ORIGIN/../lib/kibo runpath; build it with scripts/build-release.sh"
    fi
  fi
}

stage_kibo_tree() {
  local dest="$1" lib file
  require_binary
  check_runpath "$PKG_BIN"
  lib="$(find_layer_shell_lib)"

  install -d \
    "$dest/usr/bin" \
    "$dest/usr/lib/kibo" \
    "$dest/usr/share/applications" \
    "$dest/usr/share/icons/hicolor/scalable/apps" \
    "$dest/usr/share/metainfo" \
    "$dest/usr/share/man/man1" \
    "$dest/usr/share/kibo/data/dictionaries" \
    "$dest/usr/share/kibo/data/sounds" \
    "$dest/usr/share/kibo/data/fonts" \
    "$dest/usr/share/doc/kibo"

  install -m 0755 "$PKG_BIN" "$dest/usr/bin/kibo"
  install -m 0644 "$lib" "$dest/usr/lib/kibo/libgtk4-layer-shell.so.0"
  install -m 0644 "$PKG_ROOT/packaging/io.github.alaa91h.Kibo.desktop" \
    "$dest/usr/share/applications/io.github.alaa91h.Kibo.desktop"
  install -m 0644 "$PKG_ROOT/packaging/io.github.alaa91h.Kibo.svg" \
    "$dest/usr/share/icons/hicolor/scalable/apps/io.github.alaa91h.Kibo.svg"
  install -m 0644 "$PKG_ROOT/packaging/io.github.alaa91h.Kibo.metainfo.xml" \
    "$dest/usr/share/metainfo/io.github.alaa91h.Kibo.metainfo.xml"
  gzip -9n -c "$PKG_ROOT/packaging/kibo.1" > "$dest/usr/share/man/man1/kibo.1.gz"
  chmod 0644 "$dest/usr/share/man/man1/kibo.1.gz"

  for file in en_words.txt ar_words.txt emoji.json kaomoji.json; do
    install -m 0644 "$PKG_ROOT/data/$file" "$dest/usr/share/kibo/data/$file"
  done
  for file in en.freq en.ngram ar.freq ar.ngram; do
    install -m 0644 "$PKG_ROOT/data/dictionaries/$file" \
      "$dest/usr/share/kibo/data/dictionaries/$file"
  done
  for file in click.wav README.md; do
    install -m 0644 "$PKG_ROOT/data/sounds/$file" "$dest/usr/share/kibo/data/sounds/$file"
  done
  for file in ColorEmojiFont-Regular.ttf OFL.txt; do
    install -m 0644 "$PKG_ROOT/data/fonts/$file" "$dest/usr/share/kibo/data/fonts/$file"
  done
  install -m 0644 "$PKG_ROOT/README.md" "$PKG_ROOT/CHANGELOG.md" \
    "$PKG_ROOT/THIRD_PARTY_NOTICES.md" "$PKG_ROOT/LICENSE" \
    "$dest/usr/share/doc/kibo/"
}
