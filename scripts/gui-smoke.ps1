<#
.SYNOPSIS
  Smoke test of the Retime window on a large synthetic folder.
.DESCRIPTION
  Generates a folder of synthetic media files under %TEMP%, starts retime.exe on it with the test hook
  RETIME_AUTOTEST=apply-undo (scan, apply to every selectable row, CSV export, undo, rescan, write a JSON
  result, exit) and, while it runs, sends WM_NULL to the main window every 200 ms with SendMessageTimeout. A
  window that does not answer within 2 seconds counts as unresponsive. The script fails when the window
  stops answering, when the flow does not finish in time, or when the JSON result shows a wrong count.
  Settings, journal and logs go to a private data folder (RETIME_DATA_DIR), never to the real profile.
  While the hook is set the window opens off-screen and is not activated; the script sends no keyboard or
  mouse input, only the WM_NULL probe.
.PARAMETER Count
  Number of files to generate. Default 10000.
.PARAMETER Exe
  The GUI executable. Default target\release\retime.exe (built when missing).
.PARAMETER Software
  Forces the software renderer (SLINT_BACKEND=winit-software), to check the GPU-less path.
.PARAMETER KeepFolder
  Keeps the generated folder and the data folder.
.PARAMETER TimeoutSec
  Longest time the flow may take. Default 1200.
.PARAMETER Mode
  RETIME_AUTOTEST mode. Default apply-undo.
#>
[CmdletBinding()]
param(
    [int]$Count = 10000,
    [string]$Exe,
    [switch]$Software,
    [switch]$KeepFolder,
    [int]$TimeoutSec = 1200,
    [string]$Mode = 'apply-undo'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
if (-not $Exe) { $Exe = Join-Path $root 'target\release\retime.exe' }

function Fail([string]$msg) { Write-Host "FAIL: $msg" -ForegroundColor Red; $script:failed = $true }
$script:failed = $false

# --- inputs -----------------------------------------------------------------------------------------
if (-not (Test-Path $Exe)) {
    Write-Host '== building retime.exe (release)'
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    cargo build --release -p retime-app
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
}
if (-not (Test-Path (Join-Path $root 'vendor\exiftool\exiftool.exe'))) {
    & (Join-Path $PSScriptRoot 'fetch-exiftool.ps1')
}
$corpus = Join-Path $root 'tests\fixtures\generated\corpus'
if (-not (Test-Path (Join-Path $corpus 'IMG_20250105_220723.jpg'))) {
    Write-Host '== generating the fixture corpus'
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    cargo run -q -p retime-fixtures --bin gen-fixtures
}

# --- the synthetic folder ---------------------------------------------------------------------------
$stamp = [guid]::NewGuid().ToString('N').Substring(0, 8)
$folder = Join-Path $env:TEMP "retime-smoke-$stamp"
$data = Join-Path $env:TEMP "retime-smoke-data-$stamp"
$out = Join-Path $data 'result.json'
New-Item -ItemType Directory -Force $folder, $data | Out-Null

# kind, name format, template file, share in percent
$kinds = @(
    @{ ext = 'jpg';  fmt = "'IMG_'yyyyMMdd'_'HHmmss"; tpl = 'IMG_20250105_220723.jpg'; pct = 40 },
    @{ ext = 'png';  fmt = "'Screenshot_'yyyyMMdd'-'HHmmss"; tpl = '20250105_220723.png'; pct = 10 },
    @{ ext = 'mp4';  fmt = "'VID_'yyyyMMdd'_'HHmmss"; tpl = 'VID_20250105_220723.mp4'; pct = 30 },
    @{ ext = 'mp3';  fmt = "yyyyMMdd'_'HHmmss"; tpl = '20250105_220731.mp3'; pct = 10 },
    @{ ext = 'flac'; fmt = "yyyyMMdd'_'HHmmss"; tpl = '20250105_220732.flac'; pct = 5 },
    @{ ext = 'm4a';  fmt = "yyyyMMdd'_'HHmmss"; tpl = '20250105_220736.m4a'; pct = 5 }
)
$bytes = @{}
foreach ($k in $kinds) { $bytes[$k.ext] = [IO.File]::ReadAllBytes((Join-Path $corpus $k.tpl)) }
$plan = New-Object System.Collections.Generic.List[string]
foreach ($k in $kinds) { 1..[int]($Count * $k.pct / 100) | ForEach-Object { $plan.Add($k.ext) } }
while ($plan.Count -lt $Count) { $plan.Add('jpg') }
$base = [datetime]'2023-01-01T08:00:00'
$sw = [Diagnostics.Stopwatch]::StartNew()
for ($i = 0; $i -lt $Count; $i++) {
    $k = $kinds | Where-Object { $_.ext -eq $plan[$i] }
    $dir = Join-Path $folder ('sub-{0:00}' -f ($i % 20))
    if (-not (Test-Path $dir)) { New-Item -ItemType Directory $dir | Out-Null }
    $name = $base.AddSeconds($i * 7).ToString($k.fmt) + '.' + $k.ext
    [IO.File]::WriteAllBytes((Join-Path $dir $name), $bytes[$k.ext])
}
$made = (Get-ChildItem $folder -Recurse -File).Count
Write-Host ("== generated {0} files in {1} ({2:n1} s)" -f $made, $folder, $sw.Elapsed.TotalSeconds)
if ($made -ne $Count) { Fail "expected $Count files, found $made" }

# --- the window pinger --------------------------------------------------------------------------------
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class RetimePing {
    [DllImport("user32.dll", SetLastError = true)]
    public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam,
        uint fuFlags, uint uTimeout, out IntPtr lpdwResult);
    public const uint WM_NULL = 0;
    public const uint SMTO_ABORTIFHUNG = 2;
}
'@

$env:RETIME_AUTOTEST = $Mode
$env:RETIME_AUTOTEST_OUT = $out
$env:RETIME_DATA_DIR = $data
if ($Software) { $env:SLINT_BACKEND = 'winit-software' } else { Remove-Item Env:SLINT_BACKEND -ErrorAction SilentlyContinue }

Write-Host "== starting $Exe $folder (mode $Mode, renderer $(if ($Software) { 'software' } else { 'default' }))"
$run = [Diagnostics.Stopwatch]::StartNew()
$proc = Start-Process -FilePath $Exe -ArgumentList "`"$folder`"" -PassThru
$pings = 0; $timeouts = 0; $maxMs = 0.0; $sumMs = 0.0; $windowSeen = $false
while (-not $proc.HasExited -and $run.Elapsed.TotalSeconds -lt $TimeoutSec) {
    $proc.Refresh()
    $h = $proc.MainWindowHandle
    if ($h -ne [IntPtr]::Zero) {
        $windowSeen = $true
        $t = [Diagnostics.Stopwatch]::StartNew()
        $res = [IntPtr]::Zero
        $r = [RetimePing]::SendMessageTimeout($h, [RetimePing]::WM_NULL, [IntPtr]::Zero, [IntPtr]::Zero, [RetimePing]::SMTO_ABORTIFHUNG, 2000, [ref]$res)
        $ms = $t.Elapsed.TotalMilliseconds
        $pings++
        $sumMs += $ms
        if ($ms -gt $maxMs) { $maxMs = $ms }
        if ($r -eq [IntPtr]::Zero) { $timeouts++ }
    }
    Start-Sleep -Milliseconds 200
}
if (-not $proc.HasExited) {
    Fail "the flow did not finish within $TimeoutSec s; stopping the process"
    Stop-Process -Id $proc.Id -Force
}
Remove-Item Env:RETIME_AUTOTEST, Env:RETIME_AUTOTEST_OUT, Env:RETIME_DATA_DIR -ErrorAction SilentlyContinue
$avg = if ($pings) { $sumMs / $pings } else { 0 }
Write-Host ("== window answered WM_NULL {0} times: max {1:n1} ms, mean {2:n1} ms, {3} timeouts; flow took {4:n1} s" -f $pings, $maxMs, $avg, $timeouts, $run.Elapsed.TotalSeconds)
if (-not $windowSeen) { Fail 'no main window was seen' }
if ($timeouts -gt 0) { Fail "$timeouts WM_NULL probes were not answered within 2 s" }
if ($maxMs -gt 1000) { Fail ("the slowest WM_NULL answer took {0:n0} ms" -f $maxMs) }

# --- the result of the flow -------------------------------------------------------------------------------
$result = $null
if (Test-Path $out) { $result = Get-Content $out -Raw | ConvertFrom-Json } else { Fail 'the app wrote no result file' }
if ($result) {
    $result | ConvertTo-Json -Depth 4 | Write-Host
    if (-not $result.ok) { Fail "the flow reported an error: $($result.error)" }
    if ($Mode -eq 'apply-undo') {
        if ($result.scan_rows -ne $Count) { Fail "scan found $($result.scan_rows) rows, expected $Count" }
        if ($result.apply_failed -ne 0) { Fail "$($result.apply_failed) files failed to apply" }
        if ($result.apply_written -ne $result.apply_selected) { Fail "written $($result.apply_written) of $($result.apply_selected) selected" }
        if ($result.undo_restored -ne $result.apply_written) { Fail "undo restored $($result.undo_restored) of $($result.apply_written)" }
        if ($result.undo_failed -ne 0) { Fail "$($result.undo_failed) files failed to undo" }
        if (-not $result.csv_bom) { Fail 'the CSV has no byte order mark' }
        if ($result.csv_lines -lt ($Count + 1)) { Fail "the CSV has $($result.csv_lines) lines" }
        if ($result.rescan_rows -ne $Count) { Fail "rescan found $($result.rescan_rows) rows" }
        if (-not $result.rescan_preselected_matches_first_scan) { Fail 'the rescan after undo does not match the first scan' }
        $journals = @(Get-ChildItem (Join-Path $data 'journal') -Filter *.jsonl -ErrorAction SilentlyContinue)
        if ($journals.Count -lt 1) { Fail 'no journal file was written' }
        $logs = @(Get-ChildItem (Join-Path $data 'logs') -Filter *.log -ErrorAction SilentlyContinue)
        if ($logs.Count -lt 1) { Fail 'no log file was written' }
        elseif (-not (Select-String -Path $logs[0].FullName -Pattern 'apply finished' -Quiet)) { Fail 'the log has no apply line' }
    }
}

if (-not $KeepFolder) {
    Remove-Item -Recurse -Force $folder, $data -ErrorAction SilentlyContinue
} else {
    Write-Host "kept $folder and $data"
}
$summary = [ordered]@{
    files = $Count; pings = $pings; timeouts = $timeouts; max_ms = [math]::Round($maxMs, 1)
    mean_ms = [math]::Round($avg, 1); seconds = [math]::Round($run.Elapsed.TotalSeconds, 1)
    passed = (-not $script:failed)
}
$summary | ConvertTo-Json | Set-Content (Join-Path $env:TEMP 'retime-gui-smoke.json')
if ($script:failed) { Write-Host 'GUI smoke test FAILED' -ForegroundColor Red; exit 1 }
Write-Host 'GUI smoke test passed.' -ForegroundColor Green
