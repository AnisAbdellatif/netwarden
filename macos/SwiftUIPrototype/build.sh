#!/bin/sh
set -eu
[ "$(uname -s)" = Darwin ] || { printf '%s\n' 'This prototype builds on macOS only.' >&2; exit 1; }
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
PACKAGE="$ROOT/macos/SwiftUIPrototype"
BUILD="$ROOT/macos/build/swiftui"
APP="$BUILD/NetWarden Prototype.app"
cd "$ROOT"
cargo build --release -p netcli --bin netwarden-swiftui-feed --target-dir "$BUILD/cargo"
swift build --package-path "$PACKAGE" --scratch-path "$BUILD/swift" -c release
BIN=$(swift build --package-path "$PACKAGE" --scratch-path "$BUILD/swift" -c release --show-bin-path)
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN/NetWardenPrototype" "$APP/Contents/MacOS/NetWardenPrototype"
cp "$BUILD/cargo/release/netwarden-swiftui-feed" "$APP/Contents/MacOS/netwarden-swiftui-feed"
cp "$ROOT/macos/NetWarden/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
printf '%s\n' '<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>me.anisabdellatif.netwarden.swiftui-prototype</string>
<key>CFBundleName</key><string>NetWarden Prototype</string>
<key>CFBundleExecutable</key><string>NetWardenPrototype</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundleShortVersionString</key><string>0.1</string>
<key>CFBundleVersion</key><string>1</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>' > "$APP/Contents/Info.plist"
codesign --force --sign - "$APP/Contents/MacOS/netwarden-swiftui-feed"
codesign --force --sign - "$APP"
printf 'Built %s\n' "$APP"
printf 'Open: open "%s"\n' "$APP"
