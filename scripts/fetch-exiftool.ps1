<#
.SYNOPSIS
  Fetches the pinned ExifTool 13.68 Windows 64-bit package into vendor/exiftool/.

.DESCRIPTION
  Downloads exiftool-13.68_64.zip, verifies its pinned SHA-256, extracts it so that
  vendor/exiftool/ holds exiftool.exe and exiftool_files/, then runs `exiftool.exe -ver`
  and expects 13.68. Idempotent: when vendor/exiftool/exiftool.exe already reports 13.68
  nothing is downloaded. Exits non-zero on any mismatch.

  The hash below is taken from the checksum list that exiftool.org publishes
  (https://exiftool.org/checksums.txt, "SHA2-256(exiftool-13.68_64.zip)") and was
  confirmed against a download from the SourceForge mirror.
#>
[CmdletBinding()]
param(
    [switch]$Force
)

$ErrorActionPreference = 'Stop'

$Version   = '13.68'
$ZipName   = "exiftool-${Version}_64.zip"
$Sha256    = '5A8826D52ECBF52147AD97326B00B35E00168B83FA068931F11BE3984295B7BF'
# The main site serves only the latest release; the mirror keeps every release.
$Urls      = @(
    "https://exiftool.org/$ZipName",
    "https://downloads.sourceforge.net/project/exiftool/$ZipName"
)

$RepoRoot  = Split-Path -Parent $PSScriptRoot
$Vendor    = Join-Path $RepoRoot 'vendor'
$Target    = Join-Path $Vendor 'exiftool'
$Exe       = Join-Path $Target 'exiftool.exe'

function Get-InstalledVersion {
    if (-not (Test-Path -LiteralPath $Exe)) { return $null }
    try { return ((& $Exe -ver) | Out-String).Trim() } catch { return $null }
}

if (-not $Force -and (Get-InstalledVersion) -eq $Version) {
    Write-Host "ExifTool $Version already present at vendor/exiftool/exiftool.exe"
    exit 0
}

$Tmp = Join-Path ([IO.Path]::GetTempPath()) ("retime-exiftool-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $Tmp | Out-Null
try {
    $Zip = Join-Path $Tmp $ZipName
    $ok = $false
    foreach ($url in $Urls) {
        try {
            Write-Host "Downloading $url"
            # A curl-like agent keeps the SourceForge redirect to the file instead of an HTML page.
            Invoke-WebRequest -Uri $url -OutFile $Zip -UseBasicParsing -UserAgent 'curl/8.0' -MaximumRedirection 10
            $actual = (Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash
            if ($actual -eq $Sha256) { $ok = $true; break }
            Write-Warning "SHA-256 mismatch from ${url}: $actual"
        } catch {
            Write-Warning "Download failed from ${url}: $($_.Exception.Message)"
        }
        Remove-Item -LiteralPath $Zip -Force -ErrorAction SilentlyContinue
    }
    if (-not $ok) {
        Write-Error "Could not obtain $ZipName with SHA-256 $Sha256"
        exit 1
    }
    Write-Host "SHA-256 verified: $Sha256"

    $Extract = Join-Path $Tmp 'x'
    Expand-Archive -LiteralPath $Zip -DestinationPath $Extract -Force
    $Inner = Join-Path $Extract "exiftool-${Version}_64"
    $InnerExe = Join-Path $Inner 'exiftool(-k).exe'
    if (-not (Test-Path -LiteralPath $InnerExe) -or -not (Test-Path -LiteralPath (Join-Path $Inner 'exiftool_files'))) {
        Write-Error 'Unexpected archive layout: exiftool(-k).exe or exiftool_files/ missing'
        exit 1
    }

    if (Test-Path -LiteralPath $Target) { Remove-Item -LiteralPath $Target -Recurse -Force }
    New-Item -ItemType Directory -Path $Target -Force | Out-Null
    # The archive ships exiftool(-k).exe (waits for a key press when started without arguments);
    # it is renamed to exiftool.exe, which is the layout the product expects.
    Copy-Item -LiteralPath $InnerExe -Destination $Exe
    Copy-Item -LiteralPath (Join-Path $Inner 'exiftool_files') -Destination (Join-Path $Target 'exiftool_files') -Recurse
    $Readme = Join-Path $Inner 'README.txt'
    if (Test-Path -LiteralPath $Readme) { Copy-Item -LiteralPath $Readme -Destination $Target }
} finally {
    Remove-Item -LiteralPath $Tmp -Recurse -Force -ErrorAction SilentlyContinue
}

$got = Get-InstalledVersion
if ($got -ne $Version) {
    Write-Error "exiftool -ver printed '$got', expected '$Version'"
    exit 1
}
Write-Host "OK: vendor/exiftool/exiftool.exe reports $got"
exit 0
