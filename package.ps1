# Builds the release exe and packages it as a signed MSIX installer in release\.
# Needs the winapp CLI (winget install microsoft.winappcli), which downloads the SDK build tools.
$ErrorActionPreference = 'Stop'
function Step($what, $block) {
  & $block
  if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" }
}
Set-Location (Split-Path -Parent $MyInvocation.MyCommand.Path)

Step 'cargo build' { cargo build --release }
New-Item -ItemType Directory -Force dist, release | Out-Null
Copy-Item target\release\stem-runer.exe dist\ -Force

# each build needs a higher version, or Windows refuses to update an installed copy
$version = '1.0.1.0'
if (Test-Path dist\Package.appxmanifest) {
  $xml = Get-Content dist\Package.appxmanifest -Raw
  $g = [regex]::Match($xml, '<Identity\s[^>]*Version="(\d+)\.(\d+)\.(\d+)\.(\d+)"').Groups
  $version = "$($g[1].Value).$($g[2].Value).$($g[3].Value).$([int]$g[4].Value + 1)"
}

# manifest generate resolves the entrypoint against the current directory
Push-Location dist
try {
  Step 'manifest generate' { winapp manifest generate . --package-name StemRuner --publisher-name CN=StemRuner `
    --entrypoint stem-runer.exe --version $version --if-exists Overwrite }
} finally { Pop-Location }

# the app tile, Start menu and splash art all come from one source image
Step 'manifest update-assets' { winapp manifest update-assets assets\icon.svg --manifest dist\Package.appxmanifest }

if (-not (Test-Path devcert.pfx)) {
  Step 'cert generate' { winapp cert generate --manifest dist\Package.appxmanifest --output devcert.pfx }
}

Step 'package' { winapp package dist --manifest dist\Package.appxmanifest --cert devcert.pfx `
  --cert-password password --output release\StemRuner.msix }

Write-Host ''
Write-Host "Listo: release\StemRuner.msix (version $version)"
Write-Host 'Para instalarlo: como administrador, winapp cert install devcert.pfx (una vez),'
Write-Host 'y luego doble clic en release\StemRuner.msix o Add-AppxPackage release\StemRuner.msix.'
