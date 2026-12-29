#!/bin/bash
# Builds RunApart.app and a disk image for this Mac's processor. Run from anywhere:
#   packaging/macos/package.sh
# Set SIGN_IDENTITY to a "Developer ID Application" name to sign for distribution.
set -euo pipefail
cd "$(dirname "$0")/../.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m); [ "$arch" = arm64 ] && label=apple-silicon || label=intel
export MACOSX_DEPLOYMENT_TARGET=12.0
cargo build --release --locked -p runapart -p runapart-core

out=dist/macos; app="$out/RunApart.app"
rm -rf "$out"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/runapart target/release/runapart-cli "$app/Contents/MacOS/"
cp packaging/macos/RunApart.icns "$app/Contents/Resources/"
python3 packaging/notices.py > "$app/Contents/Resources/THIRD-PARTY.txt"
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

if [ -n "${SIGN_IDENTITY:-}" ]; then
  codesign --force --options runtime --timestamp -s "$SIGN_IDENTITY" "$app/Contents/MacOS/runapart-cli"
  codesign --force --options runtime --timestamp -s "$SIGN_IDENTITY" "$app"
else
  # Good enough to run on this Mac and after "Open Anyway" elsewhere. Not notarized.
  codesign --force -s - "$app/Contents/MacOS/runapart-cli"
  codesign --force -s - "$app"
fi
codesign --verify --strict "$app"

staging=$(mktemp -d); cp -R "$app" "$staging/"; ln -s /Applications "$staging/Applications"
image="dist/RunApart-$version-macos-$label.dmg"; rm -f "$image"
# hdiutil sometimes reports "Resource busy" on shared machines; a retry clears it.
for attempt in 1 2 3 4 5; do
  hdiutil create -quiet -volname RunApart -srcfolder "$staging" -format UDZO "$image" && break
  [ "$attempt" = 5 ] && exit 1
  sleep $((attempt * 4))
done
rm -rf "$staging"
echo "$image"
