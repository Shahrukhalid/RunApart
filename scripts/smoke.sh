#!/bin/bash
# Starts the packaged app with an empty data folder, checks that it stays up, and takes a picture.
set -euo pipefail
export RUNAPART_DATA_DIR="${RUNNER_TEMP:-/tmp}/runapart-smoke"
rm -rf "$RUNAPART_DATA_DIR"
if [ "$(uname)" = Darwin ]; then
  bin=dist/macos/RunApart.app/Contents/MacOS; app="$bin/runapart"; cli="$bin/runapart-cli"
else
  RUNAPART_DATA_DIR=$(cygpath -w "$RUNAPART_DATA_DIR"); app=dist/windows/RunApart/RunApart.exe; cli=dist/windows/RunApart/runapart-cli.exe
fi
"$cli" --version
"$cli" doctor
"$app" & pid=$!
sleep 12
kill -0 $pid || { echo "The app closed by itself."; exit 1; }
if [ "$(uname)" = Darwin ]; then
  ps -o rss=,pcpu= -p $pid
  screencapture -x dist/smoke.png || true
else
  powershell -NoProfile -Command "Get-Process RunApart | Select-Object WorkingSet64, CPU, MainWindowTitle | Format-List; Add-Type -AssemblyName System.Windows.Forms, System.Drawing; \$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; \$i = New-Object System.Drawing.Bitmap \$b.Width, \$b.Height; [System.Drawing.Graphics]::FromImage(\$i).CopyFromScreen(0, 0, 0, 0, \$i.Size); \$i.Save('dist/smoke.png')" || true
fi
kill $pid 2>/dev/null || true
