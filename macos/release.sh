#!/bin/sh
# Developer ID build for distribution outside the App Store: archive, export, notarize, staple.
# Needs, once: a "Developer ID Application" certificate (Xcode → Settings → Accounts → Manage
# Certificates; account holder only) and notary credentials in the keychain:
#   xcrun notarytool store-credentials netwarden --apple-id <id> --team-id N93HJMG7W4
# CI instead sets ASC_KEY_PATH, ASC_KEY_ID, ASC_ISSUER_ID (App Store Connect API key, Admin):
# xcodebuild uses it to create the Developer ID provisioning profiles, notarytool to notarize.
# Output: build/release/NetWarden.app and build/NetWarden.zip.
set -eu
cd "$(dirname "$0")"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
if [ -n "${ASC_KEY_PATH:-}" ]; then
  set -- -authenticationKeyPath "$ASC_KEY_PATH" -authenticationKeyID "$ASC_KEY_ID" -authenticationKeyIssuerID "$ASC_ISSUER_ID"
  notary="--key $ASC_KEY_PATH --key-id $ASC_KEY_ID --issuer $ASC_ISSUER_ID"
else
  notary="--keychain-profile ${NOTARY_PROFILE:-netwarden}"
fi
xcodegen generate --quiet
rm -rf build/NetWarden.xcarchive build/release
xcodebuild -quiet -project NetWarden.xcodeproj -scheme NetWarden -configuration Release \
  -archivePath build/NetWarden.xcarchive -allowProvisioningUpdates "$@" \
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
  -exportOptionsPlist build/export.plist -allowProvisioningUpdates "$@"
ditto -c -k --keepParent build/release/NetWarden.app build/NetWarden.zip
# shellcheck disable=SC2086 # $notary is a list of options
xcrun notarytool submit build/NetWarden.zip $notary --wait
xcrun stapler staple build/release/NetWarden.app
rm build/NetWarden.zip && ditto -c -k --keepParent build/release/NetWarden.app build/NetWarden.zip
spctl -a -vv build/release/NetWarden.app
