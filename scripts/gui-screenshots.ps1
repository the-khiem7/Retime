<#
.SYNOPSIS
  Saves pictures of the main states of the Retime window into docs/screenshots/ (PNG).
.DESCRIPTION
  Starts retime.exe once per state (empty, preview, confirm, patterns, about, progress, result) with the
  test hook RETIME_AUTOTEST and RETIME_SCREENSHOT. The window opens off-screen without taking the focus,
  renders itself with Slint take_snapshot (software renderer), saves the PNG and exits. No screen capture,
  no window in front and no keyboard or mouse input. The data folder is private (RETIME_DATA_DIR). The
  script warns about any picture over 300 KB.
.PARAMETER Exe
  The GUI executable. Default target\release\retime.exe.
.PARAMETER Out
  Output folder. Default docs\screenshots.
#>[CmdletBinding()]
param(
    [string]$Exe,
    [string]$Out
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
if (-not $Exe) { $Exe = Join-Path $root 'target\release\retime.exe' }
if (-not $Out) { $Out = Join-Path $root 'docs\screenshots' }
New-Item -ItemType Directory -Force $Out | Out-Null
$corpus = Join-Path $root 'tests\fixtures\generated\corpus'
if (-not (Test-Path (Join-Path $corpus 'IMG_20250105_220723.jpg'))) {
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    cargo run -q -p retime-fixtures --bin gen-fixtures
}

# A folder with every kind of row: unchanged, flagged, no date, file times only, no match, invalid date,
# out of range, epoch, date only, hidden, and non-ASCII names.
function New-Showcase([string]$dir) {
    $jpg = 'IMG_20250105_220723.jpg'; $mp4 = 'VID_20250105_220723.mp4'
    $t = @(
        @('trip\IMG_20250105_220723.jpg', $jpg), @('trip\VID_20250105_220723.mp4', $mp4),
        @('trip\IMG_20240615_101500.jpg', $jpg), @('trip\IMG_20240615_101612.jpg', $jpg),
        @('trip\PXL_20240616_081500123.jpg', $jpg), @('trip\VID_20240616_093000.mp4', $mp4),
        @('trip\VID_20240617_184512.mov', 'VID_20250105_220724.mov'),
        @('trip\Screenshot_20240618-120105.png', '20250105_220723.png'),
        @('trip\mmexport1736114843000.jpg', $jpg), @('trip\IMG-20250105-WA0001.jpg', $jpg),
        @('trip\._IMG_20240102_030405.jpg', $jpg),
        @('trip\Chuyến đi Đà Lạt 20240715_101010.jpg', $jpg),
        @('trip\Ảnh chụp màn hình 2025-06-29 020900.png', '20250105_220723.png'),
        @('misc\holiday.jpg', $jpg), @('misc\GOPR0001.JPG', $jpg), @('misc\IMG_20251301_000000.jpg', $jpg),
        @('misc\19690101_000000.jpg', $jpg), @('misc\20240611_091500.bmp', '20250105_220727.bmp'),
        @('misc\20240611_091600.gif', '20250105_220726.gif'), @('misc\20240611_091700.avi', '20250105_220727.avi'),
        @('misc\20240611_091800.mkv', '20250105_220728.mkv'), @('misc\20240611_091900.mp3', '20250105_220731.mp3'),
        @('misc\20240611_092000.flac', '20250105_220732.flac'), @('misc\20240611_092100.m4a', '20250105_220736.m4a'),
        @('misc\20240611_092200.wav', '20250105_220734.wav'), @('misc\20240611_092300.webp', '20250105_220725.webp'),
        @('misc\20240611_092400.tiff', '20250105_220724.tiff')
    )
    foreach ($e in $t) { $p = Join-Path $dir $e[0]; New-Item -ItemType Directory -Force (Split-Path $p) | Out-Null; Copy-Item -LiteralPath (Join-Path $corpus $e[1]) -Destination $p }
    $base = [datetime]'2024-03-01T09:00:00'
    foreach ($i in 0..79) {
        $p = Join-Path $dir ('camera\IMG_' + $base.AddMinutes($i * 37).ToString("yyyyMMdd'_'HHmmss") + '.jpg')
        New-Item -ItemType Directory -Force (Split-Path $p) | Out-Null
        Copy-Item (Join-Path $corpus $jpg) $p
    }
    # a file marked hidden
    $h = Join-Path $dir 'trip\._IMG_20240102_030405.jpg'
    (Get-Item -LiteralPath $h -Force).Attributes = 'Hidden'
}

# A folder big enough that the apply progress stays on screen for a few seconds.
function New-Bulk([string]$dir, [int]$n) {
    $src = Join-Path $corpus 'IMG_20250105_220723.jpg'
    $bytes = [IO.File]::ReadAllBytes($src)
    New-Item -ItemType Directory -Force $dir | Out-Null
    $base = [datetime]'2023-01-01T08:00:00'
    for ($i = 0; $i -lt $n; $i++) {
        [IO.File]::WriteAllBytes((Join-Path $dir ('IMG_' + $base.AddSeconds($i * 11).ToString("yyyyMMdd'_'HHmmss") + '.jpg')), $bytes)
    }
}

function Take([string]$name, [string]$mode, [string]$folder, [int]$timeoutSec = 300) {
    $data = Join-Path $env:TEMP ("retime-shot-data-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Force $data | Out-Null
    $file = Join-Path $Out $name
    Remove-Item $file -ErrorAction SilentlyContinue
    $env:RETIME_DATA_DIR = $data
    $env:RETIME_AUTOTEST = $mode
    $env:RETIME_SCREENSHOT = $file
    try {
        # The folder is passed by its relative name from its parent, so no local path shows in a picture.
        if ($folder) {
            $p = Start-Process $Exe -ArgumentList @((Split-Path $folder -Leaf)) -WorkingDirectory (Split-Path $folder) -PassThru
        } else {
            $p = Start-Process $Exe -WorkingDirectory $env:TEMP -PassThru
        }
        if (-not $p.WaitForExit($timeoutSec * 1000)) { Stop-Process -Id $p.Id -Force; throw "$name timed out" }
        if (-not (Test-Path $file)) { throw "$name was not written" }
        Write-Host ("   {0}  {1:n0} KB" -f $name, ((Get-Item $file).Length / 1KB))
    } finally {
        Remove-Item Env:RETIME_AUTOTEST, Env:RETIME_DATA_DIR, Env:RETIME_SCREENSHOT -ErrorAction SilentlyContinue
        Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
    }
}
$show = Join-Path $env:TEMP 'retime-shots\Photos'
$bulk = Join-Path $env:TEMP 'retime-shots\Camera'
Remove-Item -Recurse -Force $show, $bulk -ErrorAction SilentlyContinue
New-Showcase $show
Write-Host '== screenshots'
Take '01-empty.png' 'empty' ''
Take '02-preview.png' 'preview' $show
Take '03-confirm.png' 'confirm' $show
Take '04-patterns.png' 'patterns' $show
Take '05-about.png' 'about' ''
New-Bulk $bulk 2500
Take '06-progress.png' 'progress' $bulk
Remove-Item -Recurse -Force $bulk -ErrorAction SilentlyContinue
New-Bulk $bulk 300
Take '07-result.png' 'apply' $bulk
Remove-Item -Recurse -Force $show, $bulk -ErrorAction SilentlyContinue
# Keep every image under 300 KB.
foreach ($f in Get-ChildItem $Out -Filter *.png) {
    if ($f.Length -gt 300KB) { Write-Host "   $($f.Name) is $([int]($f.Length / 1KB)) KB, over the limit" -ForegroundColor Yellow }
}
