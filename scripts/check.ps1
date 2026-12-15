<#
.SYNOPSIS
  Runs the quality gate: fmt check, clippy with warnings denied, then the tests.
.DESCRIPTION
  Fetches ExifTool into vendor/ first when it is missing (the read fallback tests need it).
  Exits non-zero on the first failing step.
  Run it with `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check.ps1` on a machine
  whose execution policy blocks scripts.
#>
[CmdletBinding()]
param(
    [switch]$SkipFetch
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Invoke-Step([string]$Name, [scriptblock]$Body) {
    Write-Host "== $Name"
    & $Body
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAILED: $Name (exit $LASTEXITCODE)"
        exit $LASTEXITCODE
    }
}

if (-not $SkipFetch -and -not (Test-Path (Join-Path $root 'vendor/exiftool/exiftool.exe'))) {
    Invoke-Step 'fetch exiftool' { & (Join-Path $PSScriptRoot 'fetch-exiftool.ps1') }
}

Invoke-Step 'cargo fmt --check' { cargo fmt --all -- --check }
Invoke-Step 'cargo clippy' { cargo clippy --workspace --all-targets -- -D warnings }
Invoke-Step 'cargo test' { cargo test --workspace }
Write-Host 'All checks passed.'
