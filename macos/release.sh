#!/bin/sh
# Developer ID build for distribution outside the App Store: archive, export, notarize, staple.
# Needs, once: a "Developer ID Application" certificate (Xcode → Settings → Accounts → Manage
# Certificates; account holder only) and notary credentials in the keychain:
#   xcrun notarytool store-credentials netwarden --apple-id <id> --team-id N93HJMG7W4
# Output: build/release/NetWarden.app and build/NetWarden.zip.
set -eu
cd "$(dirname "$0")"
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
xcodegen generate --quiet
rm -rf build/NetWarden.xcarchive build/release
xcodebuild -quiet -project NetWarden.xcodeproj -scheme NetWarden -configuration Release \
  -archivePath build/NetWarden.xcarchive -allowProvisioningUpdates \
  CODE_SIGN_IDENTITY="Developer ID Application" NE_ENTITLEMENT_SUFFIX=-systemextension \
  CURRENT_PROJECT_VERSION="$(date +%s)" archive
cat > build/export.plist <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>method</key><string>developer-id</string>
  <key>teamID</key><string>N93HJMG7W4</string>
  <key>signingStyle</key><string>automatic</string>
</dict></plist>
PLIST
xcodebuild -quiet -exportArchive -archivePath build/NetWarden.xcarchive -exportPath build/release \
  -exportOptionsPlist build/export.plist -allowProvisioningUpdates
ditto -c -k --keepParent build/release/NetWarden.app build/NetWarden.zip
xcrun notarytool submit build/NetWarden.zip --keychain-profile "${NOTARY_PROFILE:-netwarden}" --wait
xcrun stapler staple build/release/NetWarden.app
rm build/NetWarden.zip && ditto -c -k --keepParent build/release/NetWarden.app build/NetWarden.zip
spctl -a -vv build/release/NetWarden.app
