<#
.SYNOPSIS
  Captures the main states of the Retime window into docs/screenshots/ (PNG).
.DESCRIPTION
  Starts retime.exe with the RETIME_AUTOTEST hook for each state (empty, preview, confirm, progress, result,
  patterns, about), waits until the state is on screen, makes the window topmost and copies its rectangle
  from the screen. Needs an interactive desktop. The data folder is private (RETIME_DATA_DIR). The script warns about any shot over
  300 KB.
.PARAMETER Exe
  The GUI executable. Default target\release\retime.exe.
.PARAMETER Out
  Output folder. Default docs\screenshots.
.PARAMETER Software
  Uses the software renderer (SLINT_BACKEND=winit-software).
#>
[CmdletBinding()]
param(
    [string]$Exe,
    [string]$Out,
    [switch]$Software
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

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Drawing;
public static class RetimeShot {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    // The largest visible top-level window of a process: the app also owns small helper windows.
    public static IntPtr Main(uint pid) {
        IntPtr best = IntPtr.Zero; long bestArea = 0;
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p == pid && IsWindowVisible(h)) {
                RECT r; GetWindowRect(h, out r);
                long a = (long)(r.Right - r.Left) * (r.Bottom - r.Top);
                if (a > bestArea) { bestArea = a; best = h; }
            }
            return true;
        }, IntPtr.Zero);
        return bestArea > 400 * 300 ? best : IntPtr.Zero;
    }
    public static Rectangle Bounds(IntPtr h) {
        RECT r; DwmGetWindowAttribute(h, 9, out r, Marshal.SizeOf(typeof(RECT)));
        return new Rectangle(r.Left, r.Top, r.Right - r.Left, r.Bottom - r.Top);
    }
}
'@
[void][RetimeShot]::SetProcessDPIAware()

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

function Save-Shot([IntPtr]$h, [string]$file) {
    [void][RetimeShot]::ShowWindow($h, 9)
    [void][RetimeShot]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x0041)   # HWND_TOPMOST at the top left, NOSIZE | SHOWWINDOW
    [void][RetimeShot]::SetForegroundWindow($h)
    Start-Sleep -Milliseconds 700
    $b = [RetimeShot]::Bounds($h)
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size)
    $g.Dispose()
    $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Host ("   {0}  {1} x {2}  {3:n0} KB" -f (Split-Path $file -Leaf), $b.Width, $b.Height, ((Get-Item $file).Length / 1KB))
}

function Wait-Window($proc, [int]$sec = 30) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.Elapsed.TotalSeconds -lt $sec) {
        $h = [RetimeShot]::Main([uint32]$proc.Id)
        if ($h -ne [IntPtr]::Zero) { return $h }
        Start-Sleep -Milliseconds 200
    }
    throw 'no window'
}

function Wait-Log([string]$data, [string]$text, [int]$sec = 120) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.Elapsed.TotalSeconds -lt $sec) {
        $log = Get-ChildItem (Join-Path $data 'logs') -Filter *.log -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($log -and (Select-String -Path $log.FullName -Pattern $text -Quiet)) { return }
        Start-Sleep -Milliseconds 200
    }
    throw "log never showed '$text'"
}

function Take([string]$name, [string]$mode, [string]$folder, [scriptblock]$ready) {
    $data = Join-Path $env:TEMP ("retime-shot-data-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Force $data | Out-Null
    $env:RETIME_DATA_DIR = $data
    if ($mode) { $env:RETIME_AUTOTEST = $mode } else { Remove-Item Env:RETIME_AUTOTEST -ErrorAction SilentlyContinue }
    if ($Software) { $env:SLINT_BACKEND = 'winit-software' } else { Remove-Item Env:SLINT_BACKEND -ErrorAction SilentlyContinue }
    $args = if ($folder) { "`"$folder`"" } else { '' }
    $p = if ($args) { Start-Process $Exe -ArgumentList $args -PassThru } else { Start-Process $Exe -PassThru }
    try {
        $h = Wait-Window $p
        & $ready $data
        Save-Shot $h (Join-Path $Out $name)
    } finally {
        if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
        Remove-Item Env:RETIME_AUTOTEST, Env:RETIME_DATA_DIR -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
        Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
    }
}

$show = Join-Path $env:TEMP 'retime-shot-showcase'
$bulk = Join-Path $env:TEMP 'retime-shot-bulk'
Remove-Item -Recurse -Force $show, $bulk -ErrorAction SilentlyContinue
New-Showcase $show
Write-Host '== screenshots'
Take '01-empty.png' '' '' { param($d) Start-Sleep 2 }
Take '02-preview.png' 'preview' $show { param($d) Wait-Log $d 'scan finished'; Start-Sleep 2 }
Take '03-confirm.png' 'confirm' $show { param($d) Wait-Log $d 'scan finished'; Start-Sleep 2 }
Take '04-patterns.png' 'patterns' $show { param($d) Wait-Log $d 'scan finished'; Start-Sleep 2 }
Take '05-about.png' 'about' '' { param($d) Start-Sleep 2 }
New-Bulk $bulk 2500
Take '06-progress.png' 'apply' $bulk { param($d) Wait-Log $d 'apply started'; Start-Sleep 3 }
Remove-Item -Recurse -Force $bulk -ErrorAction SilentlyContinue
New-Bulk $bulk 2500
Take '07-result.png' 'apply' $bulk { param($d) Wait-Log $d 'apply finished' 300; Start-Sleep 2 }
Remove-Item -Recurse -Force $show, $bulk -ErrorAction SilentlyContinue

# Keep every image under 300 KB.
foreach ($f in Get-ChildItem $Out -Filter *.png) {
    if ($f.Length -gt 300KB) { Write-Host "   $($f.Name) is $([int]($f.Length / 1KB)) KB, over the limit" -ForegroundColor Yellow }
}
