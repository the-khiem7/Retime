# Spike S3, TZ-3: how ExifTool 13.68 stores QuickTime dates with and without the
# QuickTimeUTC API option. Raw atom values are read back by `mkmp4 read`.
# Run from the spike folder after `cargo build --release` and after unpacking the
# ExifTool 13.68 Windows zip into fixtures/tools/exiftool (exiftool(-k).exe renamed
# to exiftool.exe). Writes results/exiftool-quicktime.md.
$ErrorActionPreference = 'Stop'
$spike = Split-Path $PSScriptRoot -Parent
Set-Location $spike
$exe = Get-ChildItem fixtures/tools/exiftool -Recurse -Filter 'exiftool.exe' | Select-Object -First 1
$et = $exe.FullName
$mk = Join-Path $spike 'target/release/mkmp4.exe'
$work = Join-Path $spike 'fixtures/qt'
New-Item -ItemType Directory -Force $work | Out-Null

$tags = @('-CreateDate', '-ModifyDate', '-TrackCreateDate', '-TrackModifyDate', '-MediaCreateDate', '-MediaModifyDate')
$rows = @()
$rows += '| container | system zone (TZ env) | option | input value | raw mvhd | raw tkhd | raw mdhd | ExifTool reads CreateDate back |'
$rows += '|---|---|---|---|---|---|---|---|'
foreach ($tzenv in @($null, 'UTC0')) {
  foreach ($kind in @('mp4', 'mov')) {
    foreach ($opt in @('default', 'QuickTimeUTC=1')) {
      foreach ($val in @('2025:01:05 22:07:23', '2025:01:05 22:07:23+07:00', '2025:01:05 22:07:23Z')) {
        $f = Join-Path $work "t.$kind"
        & $mk make $f $kind
        $args = @('-overwrite_original', '-m')
        if ($opt -ne 'default') { $args += @('-api', $opt) }
        foreach ($t in $tags) { $args += "$t=$val" }
        $args += $f
        if ($tzenv) { $env:TZ = $tzenv } else { Remove-Item Env:TZ -ErrorAction SilentlyContinue }
        $out = & $et @args 2>&1 | Out-String
        $raw = (& $mk read $f) -split ' \| '
        $apiArgs = @(); if ($opt -ne 'default') { $apiArgs = @('-api', $opt) }
        $back = (& $et @apiArgs -s3 -CreateDate $f 2>&1 | Out-String).Trim()
        Remove-Item Env:TZ -ErrorAction SilentlyContinue
        $zoneLabel = if ($tzenv) { $tzenv } else { 'system (+07:00)' }
        $rows += "| $kind | $zoneLabel | $opt | $val | $($raw[0] -replace '^mvhd ','') | $($raw[1] -replace '^tkhd ','') | $($raw[2] -replace '^mdhd ','') | $back |"
        if ($out -notmatch '1 image files updated') { $rows += "| (warning) | | | | $($out.Trim() -replace '\s+',' ') | | | |" }
      }
    }
  }
}
$rows | Set-Content -Encoding utf8 results/exiftool-quicktime.md
Remove-Item -Recurse -Force $work
$rows
