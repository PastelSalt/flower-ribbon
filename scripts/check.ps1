<#
.SYNOPSIS
  Local and CI quality gate for Flower Ribbon: build, lint, release-graph guard, tests.

.DESCRIPTION
  Runs, in order: cargo check, cargo clippy (-D warnings), a guard that the weak
  `test-fast-kdf` feature is NOT part of any shipped binary's dependency graph, and the full
  test suite with limited concurrency (this project is developed on a 2-core laptop).

.PARAMETER SkipTests
  Run only check, clippy and the release-graph guard.

.PARAMETER Release
  Additionally run the test suite in release mode (overflow-checks etc.). Slow.

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\check.ps1
#>
param(
    [switch]$SkipTests,
    [switch]$Release
)

$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

function Invoke-Step([string]$Name, [scriptblock]$Body) {
    Write-Host "`n=== $Name ===" -ForegroundColor Cyan
    & $Body
    if ($LASTEXITCODE -ne 0) { throw "$Name failed (exit $LASTEXITCODE)" }
}

Invoke-Step 'cargo check' { cargo check --workspace --all-targets -j 2 }
Invoke-Step 'cargo clippy' { cargo clippy --workspace --all-targets -j 2 -- -D warnings }
Invoke-Step 'theme contrast' { python scripts\contrast-check.py }

Write-Host "`n=== release-graph guard (test-fast-kdf must not ship) ===" -ForegroundColor Cyan
foreach ($pkg in 'ribbon-cli', 'ribbon-app') {
    $tree = cargo tree -p $pkg -e normal,build,features 2>&1 | Out-String
    if ($tree -match 'test-fast-kdf') {
        throw "$pkg's non-dev dependency graph enables the weak test-fast-kdf feature. Remove it before building a release."
    }
}
Write-Host 'ok: test-fast-kdf only appears in dev-dependencies'

if (-not $SkipTests) {
    Invoke-Step 'cargo test' { cargo test --workspace -j 2 -- --test-threads=2 }
    if ($Release) {
        Invoke-Step 'cargo test --release' { cargo test --workspace --release -j 2 -- --test-threads=2 }
    }
}

Write-Host "`nAll checks passed." -ForegroundColor Green
