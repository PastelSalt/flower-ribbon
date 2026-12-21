# Flower Ribbon Portable Windows x86_64 Packager (Zero-Install)
param(
    [switch]$WithCascade
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root

try {
    $env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [Environment]::GetEnvironmentVariable("Path", "User")
    $CargoToml = Get-Content (Join-Path $Root "Cargo.toml") -Raw
    if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        $Version = "1.2.0"
    }

    $Suffix = if ($WithCascade) { "-cascade" } else { "" }
    $StageName = "flower-ribbon-v$Version-win64-portable$Suffix"
    $DistRoot = Join-Path $Root "dist"
    $StageDir = Join-Path $DistRoot $StageName
    $ZipPath = Join-Path $DistRoot "$StageName.zip"

    Write-Host "Building hardened portable release binaries for $StageName..."
    if ($WithCascade) {
        cargo build --release -p ribbon-app -p ribbon-cli --features experimental-cascade
    } else {
        cargo build --release -p ribbon-app -p ribbon-cli
    }
    if ($LASTEXITCODE -ne 0) { throw "Release build failed." }

    if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
    if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
    New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

    Copy-Item (Join-Path $Root "target\release\ribbon-app.exe") (Join-Path $StageDir "Flower Ribbon.exe")
    Copy-Item (Join-Path $Root "target\release\ribbon-cli.exe") (Join-Path $StageDir "ribbon-cli.exe")
    Copy-Item (Join-Path $Root "README.md") (Join-Path $StageDir "README.md")
    foreach ($lic in @("LICENSE-MIT", "LICENSE-APACHE", "LICENSE")) {
        $licPath = Join-Path $Root $lic
        if (Test-Path $licPath) {
            Copy-Item $licPath (Join-Path $StageDir $lic)
        }
    }

    @"
Flower Ribbon v$Version — Portable Edition (Windows x86_64)
============================================================
Maintainer: PastelSalt

- Run-and-go: Double-click 'Flower Ribbon.exe' from any folder or USB drive. Needs the Microsoft Edge WebView2 Runtime (built into Windows 11 and current Windows 10).
- Zero installation: Never touches Windows Registry or %AppData% (the web view keeps its temporary profile in the Temp folder and removes it on exit).
- Optional portable config: Saving settings writes ribbon-settings.json
  strictly in this same folder alongside Flower Ribbon.exe.
- Explorer launch trick: Drag any PNG or Baseline JPEG directly onto
  Flower Ribbon.exe to jump straight to the password prompt.
"@ | Set-Content -Encoding UTF8 (Join-Path $StageDir "README-PORTABLE.txt")

    Compress-Archive -Path "$StageDir\*" -DestinationPath $ZipPath -CompressionLevel Optimal

    $Hashes = @(
        (Get-FileHash (Join-Path $StageDir "Flower Ribbon.exe") -Algorithm SHA256),
        (Get-FileHash (Join-Path $StageDir "ribbon-cli.exe") -Algorithm SHA256),
        (Get-FileHash $ZipPath -Algorithm SHA256)
    ) | ForEach-Object {
        $RelName = Split-Path $_.Path -Leaf
        "$($_.Hash.ToLowerInvariant())  $RelName"
    }
    $Hashes | Set-Content -Encoding UTF8 (Join-Path $DistRoot "SHA256SUMS.txt")

    Write-Host "Portable bundle ready:"
    Write-Host "  Folder : $StageDir"
    Write-Host "  Archive: $ZipPath"
    Get-Content (Join-Path $DistRoot "SHA256SUMS.txt")
} finally {
    Pop-Location
}
