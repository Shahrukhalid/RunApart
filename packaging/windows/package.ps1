# Builds the per-user installer and a portable zip. Needs Inno Setup 6.
#   powershell -File packaging\windows\package.ps1
# In two steps, so the program can be signed before it is packed: -Stage app, then -Stage pack.
param([ValidateSet('all', 'app', 'pack')][string]$Stage = 'all')
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches.Groups[1].Value

$out = 'dist\windows\RunApart'
if ($Stage -ne 'pack') {
    # The C runtime is linked in, so nothing else has to be installed.
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    cargo build --release --locked -p runapart
    if ($LASTEXITCODE) { exit $LASTEXITCODE }

    if (Test-Path dist) { Remove-Item dist -Recurse -Force }
    New-Item -ItemType Directory -Force $out | Out-Null
    Copy-Item target\release\runapart.exe "$out\RunApart.exe"
    Copy-Item LICENSE "$out\LICENSE.txt"
    cargo run -q --locked -p runapart-tools -- notices | Out-File -Encoding utf8 "$out\THIRD-PARTY.txt"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
if ($Stage -eq 'app') { exit 0 }

Compress-Archive "$out" "dist\RunApart-$version-windows-x64-portable.zip"
$iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 was not found.' }
& $iscc /Q "/DAppVersion=$version" packaging\windows\RunApart.iss
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Get-ChildItem dist -File | ForEach-Object { $_.Name }
