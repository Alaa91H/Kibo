#!/usr/bin/env bash
# Build an RPM package for Fedora, RHEL-compatible distributions and openSUSE.
# Usage: scripts/build-rpm.sh [--binary PATH]
# Needs rpmbuild; runs as a normal user. The binary must come from
# scripts/build-release.sh so its private layer-shell library is found.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/package-common.sh"

usage() {
  cat <<'EOF'
Usage: scripts/build-rpm.sh [--binary PATH]
Builds dist/kibo-<version>-1.<arch>.rpm. Set VERSION or create an exact v* tag
to set the version; otherwise 0.0.0 is used. Needs rpmbuild and a release binary
built with scripts/build-release.sh.
EOF
}

parse_binary_arg "$@"
require_binary
command -v rpmbuild >/dev/null 2>&1 || die "rpmbuild is required (install rpm-build or rpm)"
command -v gzip >/dev/null 2>&1 || die "gzip is required"

VERSION="$(resolve_version)"
RPM_VERSION="${VERSION//-/\~}"
ARCH="$(resolve_arch)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
TOP="$WORK/rpmbuild"
STAGE="$WORK/stage"
mkdir -p "$TOP/BUILD" "$TOP/RPMS" "$TOP/SOURCES" "$TOP/SPECS" "$TOP/SRPMS"
stage_kibo_tree "$STAGE"

cat > "$TOP/SPECS/kibo.spec" <<EOF
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none

Name: kibo
Version: ${RPM_VERSION}
Release: 1
Summary: Virtual keyboard, writing assistant and online translator
License: GPL-3.0-only
URL: ${PKG_HOMEPAGE}
Packager: ${PKG_MAINTAINER}
BuildArch: ${ARCH}
AutoReqProv: no
Requires: libgtk-4.so.1()(64bit)
Requires: libpango-1.0.so.0()(64bit)
Requires: libcairo.so.2()(64bit)
Requires: libgraphene-1.0.so.0()(64bit)
Requires: libgio-2.0.so.0()(64bit)
Requires: libgobject-2.0.so.0()(64bit)
Requires: libglib-2.0.so.0()(64bit)
Requires: libxkbcommon.so.0()(64bit)
Recommends: wl-clipboard
Recommends: xclip
Recommends: xdotool

%description
Kibo is a virtual keyboard, writing assistant and online translator for Linux
desktops. It types into the focused application without taking keyboard focus
on wlroots Wayland and X11. Features include 76 writing layouts and a custom
layout editor, English and Arabic typing aids with bundled Hunspell
dictionaries, emoji and kaomoji browsers, encrypted clipboard history, 12 online
translation providers, offline voice transcription through external whisper-cli,
75 interface languages and focusable settings, clipboard manager and layout
editor windows.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
cp -a "${STAGE}/." %{buildroot}/

%files
/usr/bin/kibo
/usr/lib/kibo/libgtk4-layer-shell.so.0
/usr/share/applications/io.github.alaa91h.Kibo.desktop
/usr/share/icons/hicolor/scalable/apps/io.github.alaa91h.Kibo.svg
/usr/share/metainfo/io.github.alaa91h.Kibo.metainfo.xml
/usr/share/man/man1/kibo.1.gz
/usr/share/kibo/data
/usr/share/doc/kibo
EOF

rpmbuild --define "_topdir $TOP" --target "$ARCH" -bb "$TOP/SPECS/kibo.spec" >/dev/null
RPM_FILE="$(find "$TOP/RPMS" -type f -name '*.rpm' | head -n 1)"
[[ -n "$RPM_FILE" ]] || die "rpmbuild did not produce an RPM"

OUT_DIR="${OUT_DIR:-$PKG_ROOT/dist}"
mkdir -p "$OUT_DIR"
OUT="$OUT_DIR/kibo-${RPM_VERSION}-1.${ARCH}.rpm"
cp "$RPM_FILE" "$OUT"
write_checksum "$OUT"
echo "built $OUT"
