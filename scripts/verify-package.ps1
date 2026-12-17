<#
.SYNOPSIS
  Checks a release zip on a fresh folder, with no ExifTool on PATH and no keyboard or mouse input.
.DESCRIPTION
  Unpacks the zip into a new folder under %TEMP%, removes every PATH entry that holds an exiftool executable,
  then runs:
    - retime-cli --version, patterns, plan, apply --yes and undo on a copy of the generated fixture corpus,
      checking exit codes, counters and a read-back of the dates (bundled ExifTool and file times);
    - retime.exe with RETIME_AUTOTEST=apply-undo (off-screen, not activated) and, once, with RETIME_SCREENSHOT;
    - the absence of a console window while retime.exe runs (the subsystem is read from the PE header, and
      the visible console windows of the desktop are compared before and during the run).
  Prints the numbers (zip size, unpacked size, cold start of the CLI) and exits 1 when a check fails.
  Settings, journal and logs go to a private folder (RETIME_DATA_DIR / --journal), never to the real profile.
.PARAMETER Zip
  The zip to check. Default: dist/Retime-<version>-win-x64.zip for the version of Cargo.toml.
.PARAMETER Keep
  Keeps the unpacked folder and the scratch folders.
#>
[CmdletBinding()]
param(
    [string]$Zip,
    [switch]$Keep
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$failed = 0
function Check([bool]$ok, [string]$what) {
    if ($ok) { Write-Host "  PASS $what" } else { Write-Host "  FAIL $what" -ForegroundColor Red; $script:failed++ }
}

if (-not $Zip) {
    $v = [regex]::Match((Get-Content (Join-Path $root 'Cargo.toml') -Raw), '(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"').Groups[1].Value
    $Zip = Join-Path $root "dist/Retime-$v-win-x64.zip"
}
$Zip = (Resolve-Path $Zip).Path

# --- fresh folder, PATH without ExifTool ------------------------------------------------------------------
$stamp = [guid]::NewGuid().ToString('N').Substring(0, 8)
$work = Join-Path $env:TEMP "retime-verify-$stamp"
$app = Join-Path $work 'app'
New-Item -ItemType Directory -Force $app | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::ExtractToDirectory($Zip, $app)
$top = Get-ChildItem $app -Directory
if ($top.Count -eq 1 -and -not (Test-Path (Join-Path $app 'retime.exe'))) { $app = $top[0].FullName }

$origPath = $env:Path
$env:Path = (($env:Path -split ';') | Where-Object { $_ -and -not (Test-Path (Join-Path $_ 'exiftool.exe')) -and -not (Test-Path (Join-Path $_ 'exiftool')) }) -join ';'
$zipBytes = (Get-Item $Zip).Length
$unpackedBytes = (Get-ChildItem $app -Recurse -File | Measure-Object Length -Sum).Sum
Write-Host "== zip $([IO.Path]::GetFileName($Zip)): $('{0:n0}' -f $zipBytes) bytes; unpacked $('{0:n0}' -f $unpackedBytes) bytes in $($app.Replace($env:TEMP, '%TEMP%'))"
Write-Host "== PATH holds no ExifTool: $($null -eq (Get-Command exiftool -ErrorAction SilentlyContinue))"
Check ($null -eq (Get-Command exiftool -ErrorAction SilentlyContinue)) 'no ExifTool on PATH'

Write-Host '== contents'
foreach ($f in 'retime.exe', 'retime-cli.exe', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'THIRD_PARTY_LICENSES.txt', 'README.txt', 'exiftool\exiftool.exe', 'exiftool\exiftool_files\exiftool.pl') {
    Check (Test-Path (Join-Path $app $f)) "contains $f"
}

# --- no build-machine detail in any packaged file ---------------------------------------------------------
# The terms come from the machine that runs this check, so the script itself names nobody.
Write-Host '== build-machine details in the package'
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class RetimeShortPath {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    static extern uint GetShortPathName(string l, StringBuilder s, uint n);
    public static string Get(string p) { var sb = new StringBuilder(1024); return GetShortPathName(p, sb, 1024) > 0 ? sb.ToString() : p; }
}
'@
$userLeaf = Split-Path -Leaf $env:USERPROFILE
$shortLeaf = Split-Path -Leaf ([RetimeShortPath]::Get($env:USERPROFILE))
$rootParts = $root.TrimEnd('\').Split('\')
$terms = [ordered]@{}
foreach ($t in @($env:USERNAME, $userLeaf, $shortLeaf, $env:COMPUTERNAME, 'C:\Users\', $env:USERPROFILE, $root,
        ($rootParts[0..([Math]::Min(1, $rootParts.Count - 1))] -join '\'))) {
    if ($t -and $t.Length -ge 3 -and -not $terms.Contains($t)) { $terms[$t] = $true }
}
$alt = ($terms.Keys | ForEach-Object { [regex]::Escape($_) }) -join '|'
$rx = [regex]::new($alt, 'IgnoreCase')
$hitFiles = 0
foreach ($file in Get-ChildItem $app -Recurse -File) {
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    $found = @()
    foreach ($enc in [Text.Encoding]::ASCII, [Text.Encoding]::Unicode) {
        foreach ($m in $rx.Matches($enc.GetString($bytes))) { $found += $m.Value }
    }
    if ($found.Count -gt 0) {
        $hitFiles++
        $rel = $file.FullName.Substring($app.Length + 1)
        $kinds = ($found | ForEach-Object { if ($_ -ieq $env:USERNAME -or $_ -ieq $userLeaf -or $_ -ieq $shortLeaf) { 'user name' } elseif ($_ -ieq $env:COMPUTERNAME) { 'host name' } else { 'local path' } } | Sort-Object -Unique) -join ', '
        Write-Host "   $rel : $($found.Count) hit(s) ($kinds)" -ForegroundColor Red
    }
}
Check ($hitFiles -eq 0) "no file holds the build user name, host name or a local path ($($terms.Count) terms, ASCII and UTF-16)"
Check (-not (Test-Path (Join-Path $app 'vendor'))) 'no vendor folder inside the package'

$cli = Join-Path $app 'retime-cli.exe'
$gui = Join-Path $app 'retime.exe'
$bundledExif = Join-Path $app 'exiftool\exiftool.exe'

function Run-Cli([string[]]$ArgList) {
    $ErrorActionPreference = 'Continue'   # stderr text of a failing command is output, not an error
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $out = & $cli @ArgList 2>&1
    $ms = $sw.Elapsed.TotalMilliseconds
    [pscustomobject]@{ Code = $LASTEXITCODE; Out = ($out | ForEach-Object { "$_" }) -join "`n"; Ms = $ms }
}

# --- CLI ----------------------------------------------------------------------------------------------------
Write-Host '== retime-cli'
$r = Run-Cli @('--version')
$coldMs = $r.Ms
Check ($r.Code -eq 0 -and $r.Out -match '^retime-cli \d+\.\d+\.\d+$') "--version exit $($r.Code): $($r.Out)"
$warm = 1..10 | ForEach-Object { (Run-Cli @('--version')).Ms } | Sort-Object
$warmMedian = $warm[[int]($warm.Count / 2)]
Write-Host ("   cold start of retime-cli --version: {0:n0} ms; warm median of 10: {1:n0} ms" -f $coldMs, $warmMedian)

$r = Run-Cli @('patterns', '--json')
$pat = $r.Out | ConvertFrom-Json
Check ($r.Code -eq 0 -and @($pat.patterns).Count -eq 17) "patterns exit $($r.Code), $(@($pat.patterns).Count) patterns"

$corpus = Join-Path $root 'tests/fixtures/generated/corpus'
if (-not (Test-Path (Join-Path $corpus 'IMG_20250105_220723.jpg'))) {
    Write-Host '   generating the fixture corpus'
    cargo run -q -p retime-fixtures --bin gen-fixtures
}
Set-Location $work   # a working directory with no vendor/ folder above it
$folder = Join-Path $work 'photos'
Copy-Item $corpus $folder -Recurse
$journal = Join-Path $work 'journal'
$before = @{}
Get-ChildItem $folder -File | ForEach-Object { $before[$_.Name] = (Get-FileHash $_.FullName -Algorithm SHA256).Hash }
$timesBefore = @{}
Get-ChildItem $folder -File | ForEach-Object { $timesBefore[$_.Name] = $_.LastWriteTimeUtc }
$total = $before.Count

$r = Run-Cli @('scan', $folder, '--json')
$scan = $r.Out | ConvertFrom-Json
Check ($r.Code -eq 0 -and $scan.counters.files -eq $total -and $scan.counters.detected -eq $total) "scan exit $($r.Code), $($scan.counters.files) files, $($scan.counters.detected) detected of $total"

$r = Run-Cli @('plan', $folder, '--json', '--tz', 'Asia/Bangkok', '--select', 'all-detected')
$plan = $r.Out | ConvertFrom-Json
Check ($r.Code -eq 0 -and $plan.counters.total -eq $total -and $plan.selected -gt 0) "plan exit $($r.Code), $($plan.counters.total) files, $($plan.selected) selected, $($plan.counters.ok) ok"
$unchangedBefore = @($plan.rows | Where-Object { $_.status -eq 'Unchanged' }).Count

$r = Run-Cli @('apply', $folder, '--json', '--tz', 'Asia/Bangkok', '--select', 'all-detected')
Check ($r.Code -eq 2) "apply without --yes on a non-interactive input is refused (exit $($r.Code), expected 2)"
$noWrite = $true
Get-ChildItem $folder -File | ForEach-Object { if ((Get-FileHash $_.FullName -Algorithm SHA256).Hash -ne $before[$_.Name]) { $noWrite = $false } }
Check $noWrite 'the refused apply wrote nothing'

$r = Run-Cli @('apply', $folder, '--yes', '--json', '--tz', 'Asia/Bangkok', '--select', 'all-detected', '--journal', $journal)
$apply = $r.Out | ConvertFrom-Json
Check ($r.Code -eq 0 -and $apply.counters.failed -eq 0 -and $apply.counters.written -gt 0 -and $apply.run_id) "apply --yes exit $($r.Code): written $($apply.counters.written), failed $($apply.counters.failed), run $($apply.run_id)"
$applyMs = $r.Ms

# read-back with the bundled ExifTool and the file times
$jpg = Join-Path $folder 'IMG_20250105_220723.jpg'
$dto = (& $bundledExif -s3 -DateTimeOriginal -OffsetTimeOriginal $jpg) -join ' '
Check ($dto -eq '2025:01:05 22:07:23 +07:00') "jpg read back by the bundled ExifTool: '$dto'"
$mtime = [DateTimeOffset](Get-Item $jpg).LastWriteTimeUtc
Check ($mtime.ToUnixTimeSeconds() -eq 1736089643) "jpg last-write time is 2025-01-05 22:07:23 +07:00 (unix $($mtime.ToUnixTimeSeconds()))"
$mp4 = Join-Path $folder 'VID_20250105_220723.mp4'
Check (([DateTimeOffset](Get-Item $mp4).LastWriteTimeUtc).ToUnixTimeSeconds() -eq 1736089643) 'mp4 last-write time is 2025-01-05 22:07:23 +07:00'
$r = Run-Cli @('plan', $folder, '--json', '--tz', 'Asia/Bangkok', '--select', 'all-detected')
$plan2 = $r.Out | ConvertFrom-Json
$unchangedAfter = @($plan2.rows | Where-Object { $_.status -eq 'Unchanged' }).Count
$timesOnly = @($plan2.rows | Where-Object { $_.status -eq 'FileTimesOnly' }).Count
Check ($r.Code -eq 0 -and ($unchangedAfter + $timesOnly) -eq $apply.counters.written) "re-plan: $unchangedAfter rows Unchanged and $timesOnly FileTimesOnly after apply (written $($apply.counters.written); $unchangedBefore Unchanged before)"
$mp4Row = $plan2.rows | Where-Object { $_.path -like '*VID_20250105_220723.mp4' }
Check ($mp4Row.metadata_date -eq '2025-01-05 22:07:23' -and $mp4Row.status -eq 'Unchanged') "mp4 header date read back through the native reader: $($mp4Row.metadata_date), $($mp4Row.status)"

$r = Run-Cli @('undo', '--list', '--json', '--journal', $journal)
$list = $r.Out | ConvertFrom-Json
Check ($r.Code -eq 0 -and @($list.runs).Count -eq 1) "undo --list exit $($r.Code), $(@($list.runs).Count) run"
$r = Run-Cli @('undo', $apply.run_id, '--json', '--journal', $journal)
$undo = $r.Out | ConvertFrom-Json
Check ($r.Code -eq 0 -and $undo.failed.Count -eq 0 -and $undo.restored -eq $apply.counters.written) "undo exit $($r.Code): restored $($undo.restored) of $($apply.counters.written), failed $($undo.failed.Count)"
$same = 0; $diff = @()
Get-ChildItem $folder -File | ForEach-Object {
    if ((Get-FileHash $_.FullName -Algorithm SHA256).Hash -eq $before[$_.Name]) { $same++ } else { $diff += $_.Name }
}
Write-Host "   after undo: $same of $total files byte-identical to the originals; changed bytes: $($diff -join ', ')"
foreach ($n in 'VID_20250105_220723.mp4', 'VID_20250105_220724.mov', 'VID_20250105_220725.3gp', 'VID_20250105_220726.m4v') {
    Check (-not ($diff -contains $n)) "$n is byte-identical after undo"
}
$r = Run-Cli @('plan', $folder, '--json', '--tz', 'Asia/Bangkok', '--select', 'all-detected')
$plan3 = $r.Out | ConvertFrom-Json
$wrong = @()
foreach ($row in $plan3.rows) {
    $old = $plan.rows | Where-Object { (Split-Path $_.path -Leaf) -eq (Split-Path $row.path -Leaf) }
    if ("$($old.metadata_date)" -ne "$($row.metadata_date)") { $wrong += (Split-Path $row.path -Leaf) }
}
Check ($wrong.Count -eq 0) "after undo every file reads the metadata date it had before the run ($($plan3.rows.Count - $wrong.Count) of $($plan3.rows.Count)); differing: $($wrong -join ' ')"
$dto2 = (& $bundledExif -s3 -DateTimeOriginal $jpg) -join ' '
Check ($dto2 -ne '2025:01:05 22:07:23') "jpg date read back after undo: '$dto2' (was written as 2025:01:05 22:07:23)"
$timesOk = $true
Get-ChildItem $folder -File | ForEach-Object { if ($_.LastWriteTimeUtc -ne $timesBefore[$_.Name]) { $timesOk = $false } }
Check $timesOk 'last-write times are the ones before the run after undo'
Write-Host ("   apply of {0} files: {1:n0} ms (includes the ExifTool start)" -f $total, $applyMs)

# --- ExifTool is required by the bundle, not by the PATH ---------------------------------------------------------
$lone = Join-Path $work 'lone'
New-Item -ItemType Directory $lone | Out-Null
Copy-Item $cli $lone
$ErrorActionPreference = 'Continue'
$r = & (Join-Path $lone 'retime-cli.exe') plan $folder --json 2>&1
Check ($LASTEXITCODE -eq 3) "the CLI without its exiftool folder exits with 3 (ExifTool missing), got $LASTEXITCODE"
$ErrorActionPreference = 'Stop'

# --- GUI ---------------------------------------------------------------------------------------------------------
Write-Host '== retime.exe'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class RetimeConsoles {
    delegate bool EnumProc(IntPtr h, IntPtr p);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr p);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    // Handles of the visible console windows (classic console and Windows Terminal) on the desktop.
    public static HashSet<long> Visible() {
        var set = new HashSet<long>();
        EnumWindows((h, p) => {
            if (!IsWindowVisible(h)) return true;
            var sb = new StringBuilder(256);
            GetClassName(h, sb, 256);
            var c = sb.ToString();
            if (c == "ConsoleWindowClass" || c == "CASCADIA_HOSTING_WINDOW_CLASS") set.Add(h.ToInt64());
            return true;
        }, IntPtr.Zero);
        return set;
    }
}
'@

function Run-Gui([string]$Mode, [string]$Screenshot) {
    $data = Join-Path $work "data-$Mode"
    $gfolder = Join-Path $work "gui-$Mode"
    Copy-Item $corpus $gfolder -Recurse
    New-Item -ItemType Directory -Force $data | Out-Null
    $out = Join-Path $data 'result.json'
    $env:RETIME_AUTOTEST = $Mode
    $env:RETIME_AUTOTEST_OUT = $out
    $env:RETIME_DATA_DIR = $data
    if ($Screenshot) { $env:RETIME_SCREENSHOT = $Screenshot }
    $consolesBefore = [RetimeConsoles]::Visible()
    $newConsoles = New-Object System.Collections.Generic.HashSet[long]
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $gui -ArgumentList "`"$gfolder`"" -WorkingDirectory $work -PassThru
    $sawWindow = $false
    while (-not $p.HasExited -and $sw.Elapsed.TotalSeconds -lt 120) {
        $p.Refresh()
        if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $sawWindow = $true }
        foreach ($h in [RetimeConsoles]::Visible()) { if (-not $consolesBefore.Contains($h)) { [void]$newConsoles.Add($h) } }
        Start-Sleep -Milliseconds 50
    }
    $timedOut = -not $p.HasExited
    if ($timedOut) { Stop-Process -Id $p.Id -Force }
    $ms = $sw.Elapsed.TotalMilliseconds
    $code = if ($timedOut) { -1 } else { $p.ExitCode }
    Remove-Item Env:RETIME_AUTOTEST, Env:RETIME_AUTOTEST_OUT, Env:RETIME_DATA_DIR, Env:RETIME_SCREENSHOT -ErrorAction SilentlyContinue
    [pscustomobject]@{ Code = $code; Ms = $ms; Out = $out; NewConsoles = $newConsoles.Count; SawWindow = $sawWindow; Folder = $gfolder }
}

$g = Run-Gui 'apply-undo' $null
Check ($g.Code -eq 0) ("retime.exe RETIME_AUTOTEST=apply-undo exit code $($g.Code) in {0:n0} ms" -f $g.Ms)
if (Test-Path $g.Out) {
    $res = Get-Content $g.Out -Raw | ConvertFrom-Json
    Write-Host ('   result: ' + ($res | ConvertTo-Json -Compress -Depth 4))
    Check ($res.ok -eq $true) 'the GUI flow reported ok (scan, apply, CSV, undo, rescan)'
} else {
    Check $false 'the GUI flow wrote its result file'
}
Check ($g.NewConsoles -eq 0) "no console window appeared while retime.exe ran ($($g.NewConsoles) new)"

$shot = Join-Path $work 'shot.png'
$s = Run-Gui 'preview' $shot
$sig = if (Test-Path $shot) { [IO.File]::ReadAllBytes($shot)[0..3] } else { @() }
Check ($s.Code -eq 0 -and $sig.Count -eq 4 -and $sig[1] -eq 0x50 -and $sig[2] -eq 0x4E -and $sig[3] -eq 0x47) ("retime.exe RETIME_SCREENSHOT exit code $($s.Code) in {0:n0} ms, PNG {1:n0} bytes" -f $s.Ms, $(if (Test-Path $shot) { (Get-Item $shot).Length } else { 0 }))
Check ($s.NewConsoles -eq 0) 'no console window appeared during the screenshot run'

$guiSub = [BitConverter]::ToUInt16([IO.File]::ReadAllBytes($gui), [BitConverter]::ToInt32([IO.File]::ReadAllBytes($gui), 0x3C) + 24 + 68)
Check ($guiSub -eq 2) "retime.exe PE subsystem is $guiSub (2 = Windows GUI, no console)"

# --- numbers -------------------------------------------------------------------------------------------------
Write-Host '== numbers'
Write-Host ("   zip {0:n0} bytes ({1:n1} MB); unpacked {2:n0} bytes ({3:n1} MB); retime.exe {4:n0}; retime-cli.exe {5:n0}" -f $zipBytes, ($zipBytes / 1MB), $unpackedBytes, ($unpackedBytes / 1MB), (Get-Item $gui).Length, (Get-Item $cli).Length)
Write-Host ("   CLI cold start {0:n0} ms, warm median {1:n0} ms" -f $coldMs, $warmMedian)

$env:Path = $origPath
Set-Location $root
if (-not $Keep) { Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue }
if ($failed -gt 0) { Write-Host "$failed check(s) FAILED" -ForegroundColor Red; exit 1 }
Write-Host 'All package checks passed.'
# Some checks expect a non-zero exit from a native command; do not let the last one leak out.
exit 0
