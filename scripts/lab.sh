#!/bin/bash
# Used by the desktop app lab. Only for throwaway computers: it installs apps.
set -uo pipefail
step=$1; app=$2; cli=target/release/runapart-cli
if [ "$(uname)" = Darwin ]; then
  case $app in vs-code) cask=visual-studio-code; name="Visual Studio Code" ;; claude-desktop) cask=claude; name=Claude ;; cursor) cask=cursor; name=Cursor ;; esac
  if [ "$step" = install ]; then brew install --cask "$cask"; exit $?; fi
  path="/Applications/$name.app"; watch="$HOME/Library"
  # Apps get renamed; the identifier stays.
  if [ ! -d "$path" ]; then
    for found in /Applications/*.app; do
      [ "$(defaults read "$found/Contents/Info" CFBundleIdentifier 2>/dev/null)" = com.todesktop.230313mzl4w4u92 ] && path=$found
    done
  fi
  codesign -dv --verbose=2 "$path" 2>&1 | grep -E 'Identifier|Authority|TeamIdentifier'
else
  case $app in vs-code) id=Microsoft.VisualStudioCode ;; claude-desktop) id=Anthropic.Claude ;; cursor) id=Anysphere.Cursor ;; esac
  if [ "$step" = install ]; then
    winget install --id "$id" --exact --silent --accept-source-agreements --accept-package-agreements --disable-interactivity
    exit $?
  fi
  path=$(powershell -NoProfile -Command "Get-ChildItem \"\$env:LOCALAPPDATA\Programs\",\"\$env:LOCALAPPDATA\AnthropicClaude\",\"\$env:ProgramFiles\" -Recurse -Depth 3 -Include Code.exe,claude.exe,Cursor.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName" | tr -d '\r')
  watch="$APPDATA"
fi
echo "Path: $path"
# A fresh download makes macOS ask before the first start, and nobody is here to answer.
[ "$(uname)" = Darwin ] && xattr -dr com.apple.quarantine "$path"
"$cli" inspect "$path"
# Some installers start the app. The check needs it closed.
sleep 5
if [ "$(uname)" = Darwin ]; then pkill -f "$path" ; else powershell -NoProfile -Command "Get-Process Code,claude,Cursor -ErrorAction SilentlyContinue | Stop-Process -Force"; fi
sleep 5
mark=$(mktemp); sleep 1
"$cli" check "$app"; code=$?
echo "--- Changed outside the test folders:"
find "$watch" -newer "$mark" -type f -not -path '*RunApart*' 2>/dev/null | grep -vE 'com\.apple|/Biome/|/Metadata/|DuetExpert|CloudKit|/bazel/|/Suggestions/|/Safari/|homeenergyd|/Accounts/|AddressBook|Trial|/IdentityServices' | sed "s#$HOME#~#" | head -60
[ "$(uname)" = Darwin ] && find "$HOME" -maxdepth 2 -newer "$mark" -name '.*' -not -path "$HOME/Library/*" 2>/dev/null | head -20
"$cli" doctor
exit $code
