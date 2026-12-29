#!/usr/bin/env bash
# Build the Kibo Android keyboard (universal APK, minSdk 21 / targetSdk 35)
# with the Android SDK command-line tools. No Gradle or AndroidX is needed.
#
# Usage: scripts/build-android.sh [--sdk PATH]
# Environment:
#   ANDROID_HOME / ANDROID_SDK_ROOT  Android SDK root
#   KIBO_VERSION, KIBO_VERSION_CODE  override version (default: git tag vX.Y.Z or 0.0.0)
#   KIBO_ANDROID_KEYSTORE, KIBO_ANDROID_KEY_ALIAS, KIBO_ANDROID_STORE_PASS,
#   KIBO_ANDROID_KEY_PASS           release signing key (default: local debug key at
#                                   build/android-debug.keystore, kept across rebuilds)
set -euo pipefail

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
while [ $# -gt 0 ]; do
  case "$1" in
    --sdk) SDK="${2:-}"; shift 2 ;;
    *) echo "build-android: unknown argument: $1" >&2; exit 2 ;;
  esac
done
if [ -z "$SDK" ]; then
  for candidate in "$HOME/Android/Sdk" /usr/local/lib/android/sdk /opt/android-sdk /opt/android; do
    if [ -d "$candidate/build-tools" ]; then SDK="$candidate"; break; fi
  done
fi
if [ -z "$SDK" ] || [ ! -d "$SDK/build-tools" ]; then
  echo "build-android: Android SDK not found; set ANDROID_HOME or pass --sdk PATH" >&2
  exit 1
fi

BUILD_TOOLS=$(ls -d "$SDK"/build-tools/* 2>/dev/null | sort -V | tail -n 1)
if [ -z "$BUILD_TOOLS" ]; then
  echo "build-android: no build-tools in $SDK" >&2
  exit 1
fi
PLATFORM_JAR=""
for api in $(seq 35 40); do
  if [ -f "$SDK/platforms/android-$api/android.jar" ]; then PLATFORM_JAR="$SDK/platforms/android-$api/android.jar"; fi
done
if [ -z "$PLATFORM_JAR" ]; then
  PLATFORM_JAR=$(ls "$SDK"/platforms/android-*/android.jar 2>/dev/null | sort -V | tail -n 1 || true)
fi
if [ -z "$PLATFORM_JAR" ] || [ ! -f "$PLATFORM_JAR" ]; then
  echo "build-android: android.jar not found in $SDK/platforms (install platform android-35)" >&2
  exit 1
fi
for tool in "$BUILD_TOOLS/aapt2" "$BUILD_TOOLS/d8" "$BUILD_TOOLS/zipalign" "$BUILD_TOOLS/apksigner"; do
  if [ ! -x "$tool" ]; then
    echo "build-android: missing tool $tool" >&2
    exit 1
  fi
done
JAVAC="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
KEYTOOL="${JAVA_HOME:+$JAVA_HOME/bin/}keytool"
command -v "$JAVAC" >/dev/null 2>&1 || { echo "build-android: javac not found" >&2; exit 1; }
command -v zip >/dev/null 2>&1 || { echo "build-android: zip not found" >&2; exit 1; }

TAG=$(git describe --tags --exact-match 2>/dev/null || true)
VERSION="${KIBO_VERSION:-${TAG#v}}"
if [ -z "$VERSION" ]; then VERSION="0.0.0"; fi
BASE_VERSION=$(printf '%s' "$VERSION" | sed -E 's/^v//; s/[^0-9.].*$//')
MAJOR=$(printf '%s' "$BASE_VERSION" | cut -d. -f1); MAJOR=${MAJOR:-0}
MINOR=$(printf '%s' "$BASE_VERSION" | cut -d. -f2); MINOR=${MINOR:-0}
PATCH=$(printf '%s' "$BASE_VERSION" | cut -d. -f3); PATCH=${PATCH:-0}
VERSION_CODE="${KIBO_VERSION_CODE:-$((10#$MAJOR * 10000 + 10#$MINOR * 100 + 10#$PATCH))}"
if [ "$VERSION_CODE" -le 0 ]; then VERSION_CODE=1; fi

OUT="$ROOT/build/android"
rm -rf "$OUT"
mkdir -p "$OUT/gen" "$OUT/classes" "$OUT/dex" "$ROOT/dist" "$ROOT/build"

"$BUILD_TOOLS/aapt2" compile --dir android/res -o "$OUT/res.zip"
"$BUILD_TOOLS/aapt2" link \
  -o "$OUT/unsigned.apk" \
  -I "$PLATFORM_JAR" \
  --manifest android/AndroidManifest.xml \
  "$OUT/res.zip" \
  --java "$OUT/gen" \
  --min-sdk-version 21 \
  --target-sdk-version 35 \
  --version-code "$VERSION_CODE" \
  --version-name "$VERSION"

SOURCES=$(find android/java "$OUT/gen" -name '*.java' | sort)
# shellcheck disable=SC2086
"$JAVAC" -encoding UTF-8 -source 8 -target 8 -Xlint:-options -classpath "$PLATFORM_JAR" -d "$OUT/classes" $SOURCES
"$BUILD_TOOLS/d8" --release --min-api 21 --lib "$PLATFORM_JAR" --output "$OUT/dex" $(find "$OUT/classes" -name '*.class' | sort)
(cd "$OUT/dex" && zip -q -X "$OUT/unsigned.apk" classes.dex)
"$BUILD_TOOLS/zipalign" -f 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"

KEYSTORE="${KIBO_ANDROID_KEYSTORE:-$ROOT/build/android-debug.keystore}"
ALIAS="${KIBO_ANDROID_KEY_ALIAS:-kibo}"
STORE_PASS="${KIBO_ANDROID_STORE_PASS:-android}"
KEY_PASS="${KIBO_ANDROID_KEY_PASS:-android}"
if [ ! -f "$KEYSTORE" ]; then
  "$KEYTOOL" -genkeypair -keystore "$KEYSTORE" -storepass "$STORE_PASS" -keypass "$KEY_PASS" \
    -alias "$ALIAS" -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=Kibo, OU=Kibo, O=Kibo, L=Local, S=Local, C=US" >/dev/null 2>&1
fi

APK="$ROOT/dist/kibo-android-universal-$VERSION.apk"
"$BUILD_TOOLS/apksigner" sign --ks "$KEYSTORE" --ks-key-alias "$ALIAS" \
  --ks-pass "pass:$STORE_PASS" --key-pass "pass:$KEY_PASS" --v4-signing-enabled false \
  --out "$APK" "$OUT/aligned.apk"
"$BUILD_TOOLS/apksigner" verify --verbose "$APK" >/dev/null
echo "built $APK"
