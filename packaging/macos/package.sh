#!/bin/bash
# Builds RunApart.app and a disk image for this Mac's processor. Run from anywhere:
#   packaging/macos/package.sh
# Set SIGN_IDENTITY to a "Developer ID Application" name to sign for distribution, and
# NOTARY_KEY_FILE, NOTARY_KEY_ID and NOTARY_ISSUER to have Apple check it. See docs/SIGNING.md.
set -euo pipefail
cd "$(dirname "$0")/../.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m); [ "$arch" = arm64 ] && label=apple-silicon || label=intel
export MACOSX_DEPLOYMENT_TARGET=12.0
cargo build --release --locked -p runapart

out=dist/macos; app="$out/RunApart.app"
rm -rf "$out"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/runapart "$app/Contents/MacOS/"
cp packaging/macos/RunApart.icns "$app/Contents/Resources/"
cp LICENSE "$app/Contents/Resources/LICENSE.txt"
cargo run -q --locked -p runapart-tools -- notices > "$app/Contents/Resources/THIRD-PARTY.txt"
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

if [ -n "${SIGN_IDENTITY:-}" ]; then
  codesign --force --options runtime --timestamp -s "$SIGN_IDENTITY" "$app"
else
  # Good enough to run on this Mac and after "Open Anyway" elsewhere. Not notarized.
  codesign --force -s - "$app"
fi
codesign --verify --strict "$app"

# Sends a file to Apple and waits. Apple's reasons are printed if it says no.
notarize() {
  local access=(--key "$NOTARY_KEY_FILE" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER") answer
  answer=$(xcrun notarytool submit "$1" "${access[@]}" --wait --timeout 45m --output-format json) || true
  echo "$answer"
  if ! grep -q '"status" *: *"Accepted"' <<< "$answer"; then
    local id; id=$(sed -n 's/.*"id" *: *"\([^"]*\)".*/\1/p' <<< "$answer" | head -1)
    [ -z "$id" ] || xcrun notarytool log "$id" "${access[@]}" || true
    echo "Apple did not accept $1."; return 1
  fi
}
if [ -n "${NOTARY_KEY_FILE:-}" ]; then
  # The app carries its own ticket, so it also opens without a network after it was copied.
  ditto -c -k --keepParent "$app" "$out/notarize.zip"
  notarize "$out/notarize.zip"; rm "$out/notarize.zip"
  xcrun stapler staple "$app"
fi

staging=$(mktemp -d); cp -R "$app" "$staging/"; ln -s /Applications "$staging/Applications"
image="dist/RunApart-$version-macos-$label.dmg"; rm -f "$image"
# hdiutil sometimes reports "Resource busy" on shared machines; a retry clears it.
for attempt in 1 2 3 4 5; do
  hdiutil create -quiet -volname RunApart -srcfolder "$staging" -format UDZO "$image" && break
  [ "$attempt" = 5 ] && exit 1
  sleep $((attempt * 4))
done
rm -rf "$staging"
if [ -n "${SIGN_IDENTITY:-}" ]; then codesign --force --timestamp -s "$SIGN_IDENTITY" "$image"; fi
if [ -n "${NOTARY_KEY_FILE:-}" ]; then
  notarize "$image"; xcrun stapler staple "$image"
  # What a Mac asks before it opens a download.
  spctl --assess --type execute --verbose=2 "$app"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$image"
fi
echo "$image"
