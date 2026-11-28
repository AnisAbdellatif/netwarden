#!/bin/sh
# Developer ID build for distribution outside the App Store: archive, export, notarize, staple.
# Signs manually with the "Developer ID Application" certificate (must be in the keychain) and the
# Developer ID profiles in profiles/ (made by asc.py; not secret, valid until 2044).
# Notarization: a keychain profile, made once with
#   xcrun notarytool store-credentials netwarden --apple-id <id> --team-id N93HJMG7W4
# or (CI) an App Store Connect API key in ASC_KEY_PATH, ASC_KEY_ID, ASC_ISSUER_ID.
# Output: build/release/NetWarden.app and build/NetWarden.zip.
set -eu
cd "$(dirname "$0")"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
if [ -n "${ASC_KEY_PATH:-}" ]; then
  notary="--key $ASC_KEY_PATH --key-id $ASC_KEY_ID --issuer $ASC_ISSUER_ID"
else
  notary="--keychain-profile ${NOTARY_PROFILE:-netwarden}"
fi
profiles="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
mkdir -p "$profiles"
for p in profiles/*.provisionprofile; do
  uuid=$(security cms -D -i "$p" | plutil -extract UUID raw -)
  cp "$p" "$profiles/$uuid.provisionprofile"
done
xcodegen generate --quiet
rm -rf build/NetWarden.xcarchive build/release
xcodebuild -quiet -project NetWarden.xcodeproj -scheme NetWarden -configuration Release \
  -archivePath build/NetWarden.xcarchive CODE_SIGN_STYLE=Manual \
  CODE_SIGN_IDENTITY="Developer ID Application" PROVISIONING_PROFILE_SPECIFIER='$(PRODUCT_BUNDLE_IDENTIFIER) Developer ID' \
  NE_ENTITLEMENT_SUFFIX=-systemextension \
  CURRENT_PROJECT_VERSION="$(date +%s)" archive
cat > build/export.plist <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>method</key><string>developer-id</string>
  <key>teamID</key><string>N93HJMG7W4</string>
  <key>signingStyle</key><string>manual</string>
  <key>signingCertificate</key><string>Developer ID Application</string>
  <key>provisioningProfiles</key><dict>
    <key>me.anisabdellatif.netwarden</key><string>me.anisabdellatif.netwarden Developer ID</string>
    <key>me.anisabdellatif.netwarden.proxy</key><string>me.anisabdellatif.netwarden.proxy Developer ID</string>
  </dict>
</dict></plist>
PLIST
xcodebuild -quiet -exportArchive -archivePath build/NetWarden.xcarchive -exportPath build/release \
  -exportOptionsPlist build/export.plist
ditto -c -k --keepParent build/release/NetWarden.app build/NetWarden.zip
# shellcheck disable=SC2086 # $notary is a list of options
xcrun notarytool submit build/NetWarden.zip $notary --wait
xcrun stapler staple build/release/NetWarden.app
rm build/NetWarden.zip && ditto -c -k --keepParent build/release/NetWarden.app build/NetWarden.zip
spctl -a -vv build/release/NetWarden.app
