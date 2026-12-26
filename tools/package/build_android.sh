#!/usr/bin/env bash
# Build the real DigiLegacy Android APK (arm64-v8a):
#   - Java WebView shell (no third-party SDKs)
#   - embedded Rust digilegacy-server as lib/arm64-v8a/libdigilegacy_server.so
#   - built Web console from web/dist/ inside assets/web/
# Requires: Android SDK build-tools 35.0.0 + platform android-35, JDK (javac/keytool),
# target-android/aarch64-linux-android/release/digilegacy-server, web/dist.
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)
VCODE=${DIGILEGACY_ANDROID_VERSION_CODE:-48}
SDK=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}
BT="$SDK/build-tools/35.0.0"
PLATFORM="$SDK/platforms/android-35/android.jar"
SERVER="$ROOT/target-android/aarch64-linux-android/release/digilegacy-server"
NAME="digilegacy-$VERSION-android-arm64.apk"
OUT="$ROOT/packages/$NAME"
BUILD="$ROOT/build/android"

[[ -f "$SERVER" ]] || { echo "missing $SERVER (cross-compile digilegacy-server for aarch64-linux-android)"; exit 1; }
[[ -f "$ROOT/web/dist/index.html" ]] || { echo "missing web/dist; run cd web && npm run build"; exit 1; }
[[ -x "$BT/aapt2" ]] || { echo "missing Android build-tools at $BT"; exit 1; }
[[ -f "$PLATFORM" ]] || { echo "missing Android platform $PLATFORM"; exit 1; }

rm -rf "$BUILD"
mkdir -p "$BUILD/classes" "$BUILD/gen" "$BUILD/assets/web" "$BUILD/apk/lib/arm64-v8a" "$BUILD/dex" "$ROOT/packages"
cp -R "$ROOT/web/dist/." "$BUILD/assets/web/"
cp "$SERVER" "$BUILD/apk/lib/arm64-v8a/libdigilegacy_server.so"
chmod 0755 "$BUILD/apk/lib/arm64-v8a/libdigilegacy_server.so"

echo "compiling Android resources..."
"$BT/aapt2" compile --dir "$ROOT/platforms/android/res" -o "$BUILD/res.zip"
"$BT/aapt2" link -o "$BUILD/base.apk" -I "$PLATFORM" \
  --manifest "$ROOT/platforms/android/AndroidManifest.xml" \
  -R "$BUILD/res.zip" --java "$BUILD/gen" -A "$BUILD/assets" \
  --min-sdk-version 24 --target-sdk-version 34 \
  --version-code "$VCODE" --version-name "$VERSION" --auto-add-overlay

echo "compiling Java..."
find "$ROOT/platforms/android/src" "$BUILD/gen" -name '*.java' > "$BUILD/sources.list"
javac -encoding UTF-8 --release 8 -classpath "$PLATFORM" -d "$BUILD/classes" @"$BUILD/sources.list"

echo "dexing..."
( cd "$BUILD/classes" && jar cf "$BUILD/classes.jar" . )
"$BT/d8" --lib "$PLATFORM" --min-api 24 --output "$BUILD/dex" "$BUILD/classes.jar"
cp "$BUILD/base.apk" "$BUILD/unaligned.apk"
cp "$BUILD/dex/classes.dex" "$BUILD/apk/classes.dex"
( cd "$BUILD/apk" && zip -q -u "$BUILD/unaligned.apk" classes.dex lib/arm64-v8a/libdigilegacy_server.so )

echo "aligning and signing..."
"$BT/zipalign" -p -f 4 "$BUILD/unaligned.apk" "$BUILD/aligned.apk"
KEYDIR="$ROOT/build/android-signing"
KEYSTORE="$KEYDIR/digilegacy-local.jks"
STOREPASS=${DIGILEGACY_ANDROID_STOREPASS:-digilegacy-local}
mkdir -p "$KEYDIR"
if [[ ! -f "$KEYSTORE" ]]; then
  keytool -genkeypair -keystore "$KEYSTORE" -storepass "$STOREPASS" -keypass "$STOREPASS" \
    -alias digilegacy -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=DigiLegacy Local Build, O=badhope, C=CN" >/dev/null 2>&1
fi
rm -f "$OUT"
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-key-alias digilegacy --ks-pass "pass:$STOREPASS" \
  --key-pass "pass:$STOREPASS" --out "$OUT" "$BUILD/aligned.apk"
"$BT/apksigner" verify --verbose --print-certs "$OUT" > "$ROOT/build/android-signing/verify.txt"
( cd "$ROOT/packages" && sha256sum "$NAME" > "$NAME.sha256" )
echo "APK: $OUT"
du -h "$OUT" | awk '{print "size: "$1}'
"$BT/aapt2" dump badging "$OUT" | grep -E "^package:|^application-label:|^native-code:|^sdkVersion:|^targetSdkVersion:"
