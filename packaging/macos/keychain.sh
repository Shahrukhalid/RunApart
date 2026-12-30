#!/bin/bash
# Puts the signing certificate into a keychain of its own on a build machine and names it for
# package.sh. Reads MACOS_CERTIFICATE (the .p12 file as base64) and MACOS_CERTIFICATE_PASSWORD.
#   packaging/macos/keychain.sh           before packaging
#   packaging/macos/keychain.sh remove    afterwards, also if something failed
set -euo pipefail
keychain="${RUNNER_TEMP:?Only for build machines}/signing.keychain-db"
if [ "${1:-}" = remove ]; then
  security delete-keychain "$keychain" 2>/dev/null || true
  rm -f "$RUNNER_TEMP/certificate.p12" "$RUNNER_TEMP/notary.p8"
  exit 0
fi
: "${MACOS_CERTIFICATE:?}" "${MACOS_CERTIFICATE_PASSWORD:?}"
umask 077
secret=$(uuidgen)
printf %s "$MACOS_CERTIFICATE" | base64 --decode > "$RUNNER_TEMP/certificate.p12"
security create-keychain -p "$secret" "$keychain"
security set-keychain-settings -lut 7200 "$keychain"
security unlock-keychain -p "$secret" "$keychain"
security import "$RUNNER_TEMP/certificate.p12" -k "$keychain" -P "$MACOS_CERTIFICATE_PASSWORD" -T /usr/bin/codesign >/dev/null
rm "$RUNNER_TEMP/certificate.p12"
# Without this, codesign would open a window and wait for an answer.
security set-key-partition-list -S apple-tool:,apple: -s -k "$secret" "$keychain" >/dev/null
security list-keychains -d user | tr -d '"' | xargs security list-keychains -d user -s "$keychain"
identity=$(security find-identity -p codesigning "$keychain" | sed -n 's/^ *[0-9]*) \([0-9A-F]*\) "Developer ID Application: .*/\1/p' | head -1)
[ -n "$identity" ] || { echo "The certificate is not a 'Developer ID Application' one, or its private key is missing."; exit 1; }
echo "SIGN_IDENTITY=$identity" >> "$GITHUB_ENV"
if [ -n "${NOTARY_KEY:-}" ]; then
  printf %s "$NOTARY_KEY" | base64 --decode > "$RUNNER_TEMP/notary.p8"
  echo "NOTARY_KEY_FILE=$RUNNER_TEMP/notary.p8" >> "$GITHUB_ENV"
fi
echo "The signing certificate is ready."
