#!/usr/bin/env bash
# Build an Alpine Linux .apk package (v2 format) for Kibo.
# Usage: scripts/build-apk.sh [--binary PATH]
# Runs as a normal user; build on Alpine so the binary links musl and the
# package dependencies match Alpine repositories. Needs python3, tar, gzip and
# a release binary built with scripts/build-release.sh.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/package-common.sh"

usage() {
  cat <<'EOF'
Usage: scripts/build-apk.sh [--binary PATH]
Builds dist/kibo-linux-alpine-<arch>-<version>.apk. Set VERSION or create an
exact v* tag to set the version; otherwise 0.0.0 is used. Needs python3, tar,
gzip, sha256sum and a musl release binary built with scripts/build-release.sh
on Alpine.
EOF
}

parse_binary_arg "$@"
require_binary
command -v python3 >/dev/null 2>&1 || die "python3 is required"
command -v sha256sum >/dev/null 2>&1 || die "sha256sum is required"

VERSION="$(resolve_version)"
APK_VERSION="${VERSION//-/_}"
ARCH="$(resolve_arch)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
DATA="$WORK/data"
stage_kibo_tree "$DATA"

SIZE="$(du -sb "$DATA/usr" | cut -f1)"
BUILDDATE="$(date +%s)"
OUT_DIR="${OUT_DIR:-$PKG_ROOT/dist}"
mkdir -p "$OUT_DIR"
OUT="$OUT_DIR/$(linux_asset_name alpine "$ARCH" "$VERSION" apk)"

python3 - "$DATA" "$OUT" "$APK_VERSION" "$ARCH" "$BUILDDATE" "$SIZE" "$PKG_MAINTAINER" "$PKG_HOMEPAGE" <<'PY'
import gzip
import hashlib
import io
import os
import stat
import sys
import tarfile

data_dir, out_path, version, arch, builddate_s, size_s, maintainer, homepage = sys.argv[1:]
builddate = int(builddate_s)
size = int(size_s)


def gzip_bytes(raw: bytes) -> bytes:
    buffer = io.BytesIO()
    with gzip.GzipFile(filename="", mode="wb", compresslevel=9, fileobj=buffer, mtime=0) as stream:
        stream.write(raw)
    return buffer.getvalue()


# Data segment: a full tar (with end-of-archive blocks) whose regular files
# carry APK-TOOLS.checksum.SHA1 PAX records.
data_tar = io.BytesIO()
with tarfile.open(fileobj=data_tar, mode="w", format=tarfile.PAX_FORMAT) as tar:
    for root, dirs, files in os.walk(data_dir):
        dirs.sort()
        files.sort()
        rel_root = os.path.relpath(root, data_dir)
        if rel_root != ".":
            info = tarfile.TarInfo(rel_root.replace(os.sep, "/") + "/")
            info.type = tarfile.DIRTYPE
            info.mode = 0o755
            info.uid = info.gid = 0
            info.uname = info.gname = "root"
            info.mtime = builddate
            tar.addfile(info)
        for name in files:
            path = os.path.join(root, name)
            rel = os.path.relpath(path, data_dir).replace(os.sep, "/")
            with open(path, "rb") as handle:
                content = handle.read()
            mode = os.stat(path).st_mode
            info = tarfile.TarInfo(rel)
            info.size = len(content)
            info.mode = 0o755 if mode & stat.S_IXUSR else 0o644
            info.uid = info.gid = 0
            info.uname = info.gname = "root"
            info.mtime = builddate
            info.pax_headers["APK-TOOLS.checksum.SHA1"] = hashlib.sha1(content).hexdigest()
            tar.addfile(info, io.BytesIO(content))

data_gz = gzip_bytes(data_tar.getvalue())
datahash = hashlib.sha256(data_gz).hexdigest()

pkginfo = f"""pkgname = kibo
pkgver = {version}-r0
pkgdesc = Virtual keyboard, writing assistant and online translator
url = {homepage}
builddate = {builddate}
packager = {maintainer}
maintainer = {maintainer}
size = {size}
arch = {arch}
origin = kibo
license = GPL-3.0-only
depend = so:libgtk-4.so.1
depend = so:libpango-1.0.so.0
depend = so:libcairo.so.2
depend = so:libgraphene-1.0.so.0
depend = so:libgio-2.0.so.0
depend = so:libgobject-2.0.so.0
depend = so:libglib-2.0.so.0
depend = so:libxkbcommon.so.0
depend = so:libwayland-client.so.0
datahash = {datahash}
""".encode("utf-8")

# Control segment: a cut tar.gz holding only .PKGINFO, without end-of-archive
# blocks, so the concatenated streams form one tar archive.
control_tar = io.BytesIO()
with tarfile.open(fileobj=control_tar, mode="w", format=tarfile.PAX_FORMAT) as tar:
    info = tarfile.TarInfo(".PKGINFO")
    info.size = len(pkginfo)
    info.mode = 0o644
    info.uid = info.gid = 0
    info.uname = info.gname = "root"
    info.mtime = builddate
    tar.addfile(info, io.BytesIO(pkginfo))
raw_control = control_tar.getvalue()

with tarfile.open(fileobj=io.BytesIO(raw_control), mode="r:") as reader:
    meaningful = 0
    for member in reader:
        meaningful = max(
            meaningful,
            member.offset + 512,
            member.offset_data + ((member.size + 511) // 512) * 512,
        )
control_gz = gzip_bytes(raw_control[:meaningful])

with open(out_path, "wb") as output:
    output.write(control_gz)
    output.write(data_gz)
PY

echo "built $OUT"
