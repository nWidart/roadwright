#!/usr/bin/env bash
# Run only on a Mac that is thrown away after the job: GitHub's, or the
# owner's virtual machine.
set -euo pipefail
umask 077
: "${IOS_TEAM_ID:?}" "${IOS_CERTIFICATE_PASSWORD:?}" "${IOS_CERTIFICATE_BASE64:?}" "${IOS_PROFILE_BASE64:?}"
[[ "$IOS_TEAM_ID" =~ ^[A-Z0-9]{10}$ ]]
bundle=com.playroadwright.ios
temp=$(mktemp -d "$RUNNER_TEMP/sign.XXXXXX")
keychain="$temp/signing.keychain-db"
profile=
cleanup() {
  security delete-keychain "$keychain" || true
  if [[ -n "$profile" ]]; then rm -f "$profile"; fi
  rm -rf "$temp"
}
trap cleanup EXIT

printf %s "$IOS_PROFILE_BASE64" | base64 -D > "$temp/profile.mobileprovision"
security cms -D -i "$temp/profile.mobileprovision" -o "$temp/profile.plist"
uuid=$(plutil -extract UUID raw "$temp/profile.plist")
[[ "$uuid" =~ ^[A-Fa-f0-9-]{36}$ ]]
[[ $(plutil -extract Entitlements.application-identifier raw "$temp/profile.plist") == "$IOS_TEAM_ID.$bundle" ]]
profiles="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
mkdir -p "$profiles"
profile="$profiles/$uuid.mobileprovision"
cp "$temp/profile.mobileprovision" "$profile"

password=$(openssl rand -hex 32)
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 7200 "$keychain"
security unlock-keychain -p "$password" "$keychain"
printf %s "$IOS_CERTIFICATE_BASE64" | base64 -D > "$temp/signing.p12"
security import "$temp/signing.p12" -k "$keychain" -P "$IOS_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
unset IOS_CERTIFICATE_BASE64 IOS_CERTIFICATE_PASSWORD IOS_PROFILE_BASE64
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
security list-keychains -d user -s "$keychain"

version=$(cat target/version)
build=$(cat target/build)
xcodebuild -quiet -project ios/Roadwright.xcodeproj -scheme Roadwright \
  -configuration Release -destination generic/platform=iOS -archivePath "$temp/Roadwright.xcarchive" \
  PRODUCT_BUNDLE_IDENTIFIER="$bundle" MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="$build" \
  DEVELOPMENT_TEAM="$IOS_TEAM_ID" CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY="Apple Distribution" \
  PROVISIONING_PROFILE_SPECIFIER="$uuid" archive

cat > "$temp/export.plist" <<PLIST
<plist version="1.0"><dict>
  <key>method</key><string>app-store-connect</string>
  <key>signingStyle</key><string>manual</string>
  <key>teamID</key><string>$IOS_TEAM_ID</string>
  <key>manageAppVersionAndBuildNumber</key><false/>
  <key>provisioningProfiles</key><dict><key>$bundle</key><string>$uuid</string></dict>
</dict></plist>
PLIST
xcodebuild -quiet -exportArchive -archivePath "$temp/Roadwright.xcarchive" \
  -exportOptionsPlist "$temp/export.plist" -exportPath target/export
unzip -q target/export/Roadwright.ipa -d "$temp/ipa"
app="$temp/ipa/Payload/Roadwright.app"
codesign --verify --deep --strict "$app"
bash ios/release/check-manifest.sh "$app/PrivacyInfo.xcprivacy"
[[ $(plutil -extract CFBundleIdentifier raw "$app/Info.plist") == "$bundle" ]]
[[ $(plutil -extract CFBundleShortVersionString raw "$app/Info.plist") == "$version" ]]
[[ $(plutil -extract CFBundleVersion raw "$app/Info.plist") == "$build" ]]
