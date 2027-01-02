#!/usr/bin/env bash
# Build the Kibo Android keyboard (universal APK, minSdk 21 / targetSdk 35)
# with the Android SDK command-line tools. No Gradle or AndroidX is needed.
#
# Usage: scripts/build-android.sh [--sdk PATH]
# Environment:
#   ANDROID_HOME / ANDROID_SDK_ROOT  Android SDK root
#   KIBO_VERSION, KIBO_VERSION_CODE  override version (default: git tag vX.Y.Z or 0.0.0)
#   KIBO_KEYSTORE_PATH, KIBO_KEYSTORE_PASSWORD, KIBO_KEY_ALIAS, KIBO_KEY_PASSWORD
#                                   optional release signing key; when unset the
#                                   local debug key at build/android-debug.keystore
#                                   is generated and reused across rebuilds.
#   KIBO_ANDROID_KEYSTORE, KIBO_ANDROID_KEY_ALIAS, KIBO_ANDROID_STORE_PASS,
#   KIBO_ANDROID_KEY_PASS           legacy aliases for the same values (still accepted).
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
# Build-tools ship as plain files on Linux/macOS and as .exe/.bat on Windows.
find_tool() {
  for candidate in "$BUILD_TOOLS/$1" "$BUILD_TOOLS/$1.exe" "$BUILD_TOOLS/$1.bat"; do
    if [ -f "$candidate" ]; then
      printf '%s\n' "$candidate"
      return 0
    fi
  done
  return 1
}
AAPT2=$(find_tool aapt2 || true)
D8=$(find_tool d8 || true)
ZIPALIGN=$(find_tool zipalign || true)
APKSIGNER=$(find_tool apksigner || true)
for tool in "$AAPT2" "$D8" "$ZIPALIGN" "$APKSIGNER"; do
  if [ -z "$tool" ]; then
    echo "build-android: missing build-tools binary in $BUILD_TOOLS" >&2
    exit 1
  fi
done
JAVAC="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
if ! command -v "$JAVAC" >/dev/null 2>&1; then
  JAVAC=$(command -v javac || true)
fi
KEYTOOL="${JAVA_HOME:+$JAVA_HOME/bin/}keytool"
if ! command -v "$KEYTOOL" >/dev/null 2>&1; then
  KEYTOOL=$(command -v keytool || true)
fi
JAVA="${JAVA_HOME:+$JAVA_HOME/bin/}java"
if ! command -v "$JAVA" >/dev/null 2>&1; then
  JAVA=$(command -v java || true)
fi
command -v "$JAVAC" >/dev/null 2>&1 || { echo "build-android: javac not found" >&2; exit 1; }
command -v "$KEYTOOL" >/dev/null 2>&1 || { echo "build-android: keytool not found" >&2; exit 1; }
command -v "$JAVA" >/dev/null 2>&1 || { echo "build-android: java not found" >&2; exit 1; }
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
mkdir -p "$OUT/gen" "$OUT/classes" "$OUT/dex" "$OUT/assets" "$ROOT/dist" "$ROOT/build"
# Bundle the emoji and kaomoji data shared with the desktop app as APK assets.
cp data/emoji.json data/kaomoji.json "$OUT/assets/"

"$AAPT2" compile --dir android/res -o "$OUT/res.zip"
"$AAPT2" link \
  -o "$OUT/unsigned.apk" \
  -I "$PLATFORM_JAR" \
  --manifest android/AndroidManifest.xml \
  -A "$OUT/assets" \
  "$OUT/res.zip" \
  --java "$OUT/gen" \
  --min-sdk-version 21 \
  --target-sdk-version 35 \
  --version-code "$VERSION_CODE" \
  --version-name "$VERSION"

# javac/java on Windows use ';' between classpath entries and Windows paths.
OUT_CP="$OUT"
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*)
    CP_SEP=';'
    if command -v cygpath >/dev/null 2>&1; then
      OUT_CP=$(cygpath -w "$OUT")
    fi
    ;;
  *) CP_SEP=':' ;;
esac

SOURCES=$(find android/java "$OUT/gen" -name '*.java' | sort)
# shellcheck disable=SC2086
"$JAVAC" -encoding UTF-8 -source 8 -target 8 -Xlint:all,-options -classpath "$PLATFORM_JAR" -d "$OUT/classes" $SOURCES
# Pure-JVM unit tests under android/test (for example input-type modes and
# privacy field guards). Every *Test.java class needs a main method.
TEST_SOURCES=$(find android/test -name '*.java' 2>/dev/null | sort || true)
if [ -n "$TEST_SOURCES" ]; then
  mkdir -p "$OUT/classes-test"
  # shellcheck disable=SC2086
  "$JAVAC" -encoding UTF-8 -source 8 -target 8 -Xlint:all,-options \
    -classpath "$PLATFORM_JAR${CP_SEP}$OUT_CP/classes" -d "$OUT/classes-test" $TEST_SOURCES
  for test_file in $(find android/test -name '*Test.java' | sort); do
    rel="${test_file#android/test/}"
    test_class="${rel%.java}"
    test_class="${test_class//\//.}"
    "$JAVA" -cp "$OUT_CP/classes-test${CP_SEP}$OUT_CP/classes" "$test_class"
  done
fi
"$D8" --release --min-api 21 --lib "$PLATFORM_JAR" --output "$OUT/dex" $(find "$OUT/classes" -name '*.class' | sort)
(cd "$OUT/dex" && zip -q -X "$OUT/unsigned.apk" classes.dex)
"$ZIPALIGN" -f 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"

KEYSTORE="${KIBO_KEYSTORE_PATH:-${KIBO_ANDROID_KEYSTORE:-}}"
ALIAS="${KIBO_KEY_ALIAS:-${KIBO_ANDROID_KEY_ALIAS:-kibo}}"
STORE_PASS="${KIBO_KEYSTORE_PASSWORD:-${KIBO_ANDROID_STORE_PASS:-android}}"
KEY_PASS="${KIBO_KEY_PASSWORD:-${KIBO_ANDROID_KEY_PASS:-$STORE_PASS}}"
if [ -z "$KEYSTORE" ]; then
  KEYSTORE="$ROOT/build/android-debug.keystore"
fi
if [ ! -f "$KEYSTORE" ]; then
  "$KEYTOOL" -genkeypair -keystore "$KEYSTORE" -storepass "$STORE_PASS" -keypass "$KEY_PASS" \
    -alias "$ALIAS" -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=Kibo, OU=Kibo, O=Kibo, L=Local, S=Local, C=US" >/dev/null 2>&1
fi

APK="$ROOT/dist/kibo-android-universal-$VERSION.apk"
"$APKSIGNER" sign --ks "$KEYSTORE" --ks-key-alias "$ALIAS" \
  --ks-pass "pass:$STORE_PASS" --key-pass "pass:$KEY_PASS" --v4-signing-enabled false \
  --out "$APK" "$OUT/aligned.apk"
"$APKSIGNER" verify --verbose "$APK" >/dev/null
echo "built $APK"
"$APKSIGNER" verify --print-certs "$APK" | sed -n '1,3p'
