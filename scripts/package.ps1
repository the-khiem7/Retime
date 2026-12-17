<#
.SYNOPSIS
  Builds the portable release: dist/Retime-<version>-win-x64/ and the zip with its SHA-256 file.
.DESCRIPTION
  Steps: the quality gate (scripts/check.ps1), the license review (scripts/licenses.ps1 -Mode Check), ExifTool in
  vendor/ (scripts/fetch-exiftool.ps1), release binaries, checks of the executables (GUI uses the Windows
  subsystem, carries an icon and version information, version equals Cargo.toml), assembly of the folder,
  the zip, the SHA-256 file and, unless -SkipVerify is given, scripts/verify-package.ps1 on the zip.
  The version is read from [workspace.package] in Cargo.toml.
  On a machine whose execution policy blocks scripts, start it with `-ExecutionPolicy Bypass`.
.PARAMETER SkipChecks
  Skips fmt, clippy and tests (the license review still runs).
.PARAMETER SkipVerify
  Skips the verification of the finished zip.
#>
[CmdletBinding()]
param(
    [switch]$SkipChecks,
    [switch]$SkipVerify
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Invoke-Step([string]$Name, [scriptblock]$Body) {
    Write-Host "== $Name"
    & $Body
    if ($LASTEXITCODE -ne 0) { throw "FAILED: $Name (exit $LASTEXITCODE)" }
}

# --- version ------------------------------------------------------------------------------------------
$cargo = Get-Content (Join-Path $root 'Cargo.toml') -Raw
$m = [regex]::Match($cargo, '(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"')
if (-not $m.Success) { throw 'no version in [workspace.package] of Cargo.toml' }
$version = $m.Groups[1].Value
$name = "Retime-$version-win-x64"
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist $name
$zip = Join-Path $dist "$name.zip"
Write-Host "Retime $version"

# --- gate, licenses, ExifTool, build ----------------------------------------------------------------------
if (-not $SkipChecks) {
    Invoke-Step 'quality gate' { & (Join-Path $PSScriptRoot 'check.ps1') }
}
Invoke-Step 'license review' { & (Join-Path $PSScriptRoot 'licenses.ps1') -Mode Check }
$exiftoolDir = Join-Path $root 'vendor/exiftool'
if (-not (Test-Path (Join-Path $exiftoolDir 'exiftool.exe'))) {
    Invoke-Step 'fetch exiftool' { & (Join-Path $PSScriptRoot 'fetch-exiftool.ps1') }
}
$exifVer = (& (Join-Path $exiftoolDir 'exiftool.exe') -ver).Trim()
if ($exifVer -ne '13.68') { throw "ExifTool $exifVer found, 13.68 is required" }
# Release binaries must not carry build-machine paths (panic locations, file!() of dependencies, build-script
# output folders, the PDB path). Remap every local root to a neutral prefix and record only the PDB file name.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
$remap = [ordered]@{
    # rustc applies the last matching remapping, so the more specific prefixes come last.
    $root                                 = 'retime'
    $rustupHome                           = 'rustup'
    $cargoHome                            = 'cargo'
    (Join-Path $cargoHome 'git\checkouts') = 'git'
    (Join-Path $cargoHome 'registry\src') = 'crates'
}
$flags = @()
foreach ($k in $remap.Keys) {
    $full = [IO.Path]::GetFullPath($k).TrimEnd('\')
    $flags += "--remap-path-prefix=$full=$($remap[$k])"
}
$flags += '-Clink-arg=/PDBALTPATH:%_PDB%'
$savedFlags = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
try {
    Invoke-Step 'cargo build --release' { cargo build --release -p retime-app -p retime-cli }
}
finally {
    if ($null -eq $savedFlags) { Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue }
    else { $env:CARGO_ENCODED_RUSTFLAGS = $savedFlags }
}

# --- checks of the executables ---------------------------------------------------------------------------
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class RetimePe {
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr LoadLibraryEx(string file, IntPtr h, uint flags);
    [DllImport("kernel32.dll")] static extern bool FreeLibrary(IntPtr m);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern IntPtr FindResource(IntPtr m, IntPtr name, IntPtr type);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool EnumResourceNames(IntPtr m, IntPtr type, EnumProc proc, IntPtr p);
    delegate bool EnumProc(IntPtr m, IntPtr type, IntPtr name, IntPtr p);
    // Number of icon groups (RT_GROUP_ICON = 14) in the file's resources.
    public static int IconGroups(string file) {
        IntPtr m = LoadLibraryEx(file, IntPtr.Zero, 0x2); // LOAD_LIBRARY_AS_DATAFILE
        if (m == IntPtr.Zero) return -1;
        int n = 0;
        EnumResourceNames(m, (IntPtr)14, (mm, t, nm, p) => { n++; return true; }, IntPtr.Zero);
        FreeLibrary(m);
        return n;
    }
}
'@

function Get-Subsystem([string]$path) {
    $b = [IO.File]::ReadAllBytes($path)
    $pe = [BitConverter]::ToInt32($b, 0x3C)
    [BitConverter]::ToUInt16($b, $pe + 24 + 68)   # 2 = Windows GUI, 3 = console
}

$gui = Join-Path $root 'target/release/retime.exe'
$cli = Join-Path $root 'target/release/retime-cli.exe'
if ((Get-Subsystem $gui) -ne 2) { throw 'retime.exe does not use the Windows (GUI) subsystem: a console window would open' }
if ((Get-Subsystem $cli) -ne 3) { throw 'retime-cli.exe does not use the console subsystem' }
$vi = [Diagnostics.FileVersionInfo]::GetVersionInfo($gui)
if ($vi.FileVersion -ne $version -or $vi.ProductName -ne 'Retime') {
    throw "retime.exe version information is '$($vi.ProductName) $($vi.FileVersion)', expected 'Retime $version'"
}
$icons = [RetimePe]::IconGroups($gui)
if ($icons -lt 1) { throw 'retime.exe has no embedded icon' }
$cliVersion = (& $cli --version).Trim()
if ($cliVersion -ne "retime-cli $version") { throw "retime-cli reports '$cliVersion', expected 'retime-cli $version'" }
Write-Host "   retime.exe: GUI subsystem, $icons icon group(s), version $($vi.FileVersion), product $($vi.ProductName)"
Write-Host "   retime-cli.exe: console subsystem, '$cliVersion'"

# --- assemble ------------------------------------------------------------------------------------------
Write-Host '== assemble'
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
if (Test-Path $zip) { Remove-Item $zip -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $gui, $cli $stage
Copy-Item $exiftoolDir (Join-Path $stage 'exiftool') -Recurse
Copy-Item (Join-Path $root 'LICENSE') $stage
Copy-Item (Join-Path $root 'THIRD_PARTY_NOTICES.md') $stage
& (Join-Path $PSScriptRoot 'licenses.ps1') -Mode Texts -Out (Join-Path $stage 'THIRD_PARTY_LICENSES.txt')

$readme = @"
Retime $version for Windows 10 and 11 (64-bit)
=============================================

Retime reads the capture date written in the name of a photo, video or audio file
(IMG_20250105_220723.jpg, VID20250105215316.mp4, ...) and writes it into the file's
embedded metadata and, if you want, the Windows file times, so photo libraries sort
your media by the day it was taken.

Start
-----
  retime.exe              the window: choose or drop a folder, review the table, press Apply
  retime-cli.exe --help   the same engine from a terminal (scan, plan, apply, undo)

Nothing needs installing and nothing is written outside this folder, the folders you
pick and the Retime data folders: %LOCALAPPDATA%\Retime (undo journal, logs) and\n%APPDATA%\Retime (settings).
Retime makes no network calls.

Safety
------
  - Nothing is written until you press "Apply N files" (CLI: apply asks, default No).
  - Every run is journaled; Undo restores the files of a run.
  - A file is written to a temporary copy, checked, then swapped in; a failed write
    leaves the original untouched.

Keep the folder together: the "exiftool" folder is the bundled ExifTool 13.68, which
Retime uses for image formats. Retime does not use an ExifTool from your PATH.

Licenses
--------
Retime is MIT licensed (LICENSE). Made with Slint (https://slint.dev), used under the
Slint Royalty-free license. ExifTool by Phil Harvey (https://exiftool.org). All notices
are in THIRD_PARTY_NOTICES.md and THIRD_PARTY_LICENSES.txt.
"@
[IO.File]::WriteAllText((Join-Path $stage 'README.txt'), ($readme -replace "`r?`n", "`r`n"), [Text.UTF8Encoding]::new($false))

# --- zip and hash ----------------------------------------------------------------------------------------
Write-Host '== zip'
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [IO.Compression.CompressionLevel]::Optimal, $true)
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
$hashFile = "$zip.sha256"
[IO.File]::WriteAllText($hashFile, "$hash *$name.zip`n", [Text.UTF8Encoding]::new($false))
$unpacked = (Get-ChildItem $stage -Recurse -File | Measure-Object Length -Sum).Sum
Write-Host ("   {0}: {1:n0} bytes zipped, {2:n0} bytes unpacked" -f "$name.zip", (Get-Item $zip).Length, $unpacked)
Write-Host "   SHA-256 $hash"

if (-not $SkipVerify) {
    Invoke-Step 'verify the zip' { & (Join-Path $PSScriptRoot 'verify-package.ps1') -Zip $zip }
}
Write-Host "Package ready: dist/$name.zip"
