#!/bin/sh
# Builds NetWarden.app (Rust app + proxy system extension) and installs it in /Applications,
# the only place macOS activates system extensions from.
set -eu
cd "$(dirname "$0")"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
xcodegen generate --quiet
xcodebuild -quiet -project NetWarden.xcodeproj -scheme NetWarden -configuration Debug \
    -derivedDataPath build -allowProvisioningUpdates -allowProvisioningDeviceRegistration \
    CURRENT_PROJECT_VERSION="$(date +%s)" build  # new build number: macOS replaces the extension
# Quit the running copy, or `open` would just bring the old build to the front.
osascript -e 'quit app "NetWarden"' 2>/dev/null || true
while pgrep -qx NetWarden; do sleep 0.2; done
rm -rf /Applications/NetWarden.app
ditto build/Build/Products/Debug/NetWarden.app /Applications/NetWarden.app
echo "Installed /Applications/NetWarden.app"
