#!/usr/bin/env bash
# Builds a tiny network-using APK (me.anisabdellatif.dummy) to $1 (default /tmp/nw-dummy.apk). Needs JDK + Android SDK build-tools.
set -euo pipefail
SDK=${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$HOME/Android/Sdk}}
BT=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1); JAR=$(ls -d "$SDK"/platforms/* | sort -V | tail -1)/android.jar
OUT=${1:-/tmp/nw-dummy.apk}; HERE=$(cd "$(dirname "$0")" && pwd); W=$(mktemp -d)
"$BT/aapt2" link --manifest "$HERE/AndroidManifest.xml" -I "$JAR" --min-sdk-version 26 --target-sdk-version 34 -o "$W/u.apk"
javac --release 8 -Xlint:-options -cp "$JAR" -d "$W/cls" "$HERE"/src/me/anisabdellatif/dummy/*.java
"$BT/d8" --min-api 26 --lib "$JAR" --output "$W" "$W"/cls/me/anisabdellatif/dummy/*.class
(cd "$W" && zip -q u.apk classes.dex)
"$BT/zipalign" -f 4 "$W/u.apk" "$W/a.apk"
[ -f "$HOME/.android/debug.keystore" ] || keytool -genkey -keystore "$HOME/.android/debug.keystore" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -dname "CN=Android Debug,O=Android,C=US" -validity 10000 >/dev/null
"$BT/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android --out "$OUT" "$W/a.apk"
rm -rf "$W"; echo "$OUT"
