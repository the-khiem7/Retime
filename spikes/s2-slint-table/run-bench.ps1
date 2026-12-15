# Runs every built variant: external start-up timing and the in-process benchmark.
param([switch]$Topmost, [string]$Tag = 'run', [string[]]$Renderers = @('femtovg','software','skia'), [string[]]$Tables = @('custom','standard'), [int]$StartRuns = 5)
$ErrorActionPreference = 'Stop'
$bin = Join-Path $PSScriptRoot 'bench-out'
$out = Join-Path $bin $Tag
New-Item -ItemType Directory -Force $out | Out-Null
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Win { [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f); }
"@
$summary = @()
foreach ($r in $Renderers) {
  $exe = Join-Path $bin "s2-$r.exe"
  if (-not (Test-Path $exe)) { continue }
  foreach ($t in $Tables) {
    # external start: process start until the main window handle exists, then idle memory after 2 s
    $times = @(); $ws = @(); $pm = @()
    for ($i = 0; $i -lt $StartRuns; $i++) {
      $sw = [Diagnostics.Stopwatch]::StartNew()
      $p = Start-Process $exe -ArgumentList '--table', $t -WindowStyle Normal -PassThru
      while ($p.MainWindowHandle -eq 0 -and $sw.Elapsed.TotalSeconds -lt 20) { Start-Sleep -Milliseconds 2; $p.Refresh() }
      $times += $sw.Elapsed.TotalMilliseconds
      Start-Sleep -Seconds 2; $p.Refresh()
      $ws += $p.WorkingSet64 / 1MB; $pm += $p.PrivateMemorySize64 / 1MB
      $p.Kill(); $p.WaitForExit()
    }
    $json = Join-Path $out "bench-$r-$t.json"
    Remove-Item $json -ea 0
    $p = Start-Process $exe -ArgumentList '--bench', $json, '--table', $t -WindowStyle Normal -PassThru
    if ($Topmost) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($p.MainWindowTitle -ne "S2 table spike" -and $sw.Elapsed.TotalSeconds -lt 20) { Start-Sleep -Milliseconds 50; $p.Refresh() }; [void][Win]::SetWindowPos($p.MainWindowHandle, [IntPtr](-1), 100, 100, 1180, 720, 0x0040) }
    $null = $p.WaitForExit(900000)
    if (-not $p.HasExited) { $p.Kill() }
    $summary += [pscustomobject]@{
      renderer = $r; table = $t
      window_ms_all = ($times | % { [math]::Round($_, 0) }) -join ','
      window_ms_median = [math]::Round(($times | sort)[[int][math]::Floor($times.Count / 2)], 0)
      ext_idle_ws_mb = [math]::Round(($ws | sort)[[int][math]::Floor($ws.Count / 2)], 1)
      ext_idle_private_mb = [math]::Round(($pm | sort)[[int][math]::Floor($pm.Count / 2)], 1)
      bench_json = (Test-Path $json)
      exe_bytes = (Get-Item $exe).Length
    }
    $summary | ConvertTo-Json | Set-Content (Join-Path $out 'summary.json')
  }
}
$summary | Format-Table -AutoSize | Out-String


