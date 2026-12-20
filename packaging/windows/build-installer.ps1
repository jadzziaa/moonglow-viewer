# Builds Moonglow Viewer's Windows installer:
# target\dist\MoonglowViewer-<version>-windows-x64-setup.exe.
# Needs Rust, Python 3 and Inno Setup 6 (iscc on PATH, or in its usual folder).
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..\..")
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value

cargo build --profile dist --locked -p moonglow-viewer -p mgv
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& packaging\windows\dxc.ps1 -Destination target\dist -Licenses target\dist\dxc-licenses
python packaging\third_party_licenses.py --target x86_64-pc-windows-msvc `
    --dxc target\dist\dxc-licenses --output target\dist\THIRD-PARTY-LICENSES.txt
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$iscc = (Get-Command iscc -ErrorAction SilentlyContinue).Source
if (-not $iscc) { $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
& $iscc "/DVersion=$version" "/DSource=..\..\target\dist" packaging\windows\moonglow-viewer.iss
exit $LASTEXITCODE
