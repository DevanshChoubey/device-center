# Builds the Windows installer with Inno Setup from the staged release directory
# (scripts/package-release.sh with a <stage-copy> argument). The release workflow makes the .zip.
#
# Usage: pwsh packaging/windows/package.ps1 -Version 0.1.1 -StageDir <staged dir> -OutDir dist
# Needs Inno Setup's iscc.exe on the PATH (the release job installs it).
param(
  [Parameter(Mandatory = $true)][string]$Version,
  [Parameter(Mandatory = $true)][string]$StageDir,
  [Parameter(Mandatory = $true)][string]$OutDir
)
$ErrorActionPreference = 'Stop'
$Version = $Version.TrimStart('v')
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
# iscc resolves relative paths against the .iss file's folder, so hand it absolute ones.
$OutDir = (Resolve-Path $OutDir).Path
$StageDir = (Resolve-Path $StageDir).Path
foreach ($f in 'device-center.exe', 'dcx.exe', 'LICENSE', 'SOURCE', 'THIRD-PARTY-LICENSES.md') {
  if (-not (Test-Path (Join-Path $StageDir $f))) { throw "missing $f in $StageDir" }
}
# The text shown before installing names the version; written with Windows line ends.
$before = Join-Path ([System.IO.Path]::GetTempPath()) 'device-center-before-install.txt'
$text = (Get-Content -Raw (Join-Path $PSScriptRoot 'before-install.txt')) -replace '__VERSION__', $Version
[System.IO.File]::WriteAllText($before, ($text -replace "`r?`n", "`r`n"))
& iscc.exe "/DAppVersion=$Version" "/DSourceDir=$StageDir" "/DInfoBefore=$before" "/O$OutDir" (Join-Path $PSScriptRoot 'device-center.iss')
if ($LASTEXITCODE -ne 0) { throw "iscc failed with exit code $LASTEXITCODE" }
$setup = Join-Path $OutDir "device-center-$Version-x86_64-pc-windows-msvc-setup.exe"
if (-not (Test-Path $setup)) { throw "iscc wrote no $setup" }
Write-Output "package: wrote $setup"
