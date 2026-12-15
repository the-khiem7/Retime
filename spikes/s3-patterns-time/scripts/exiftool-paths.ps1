# Spike S3, PLT-5: ExifTool 13.68 on a Vietnamese file name and on paths longer than
# 260 characters, plain and with the \\?\ prefix, through an argument file (-@) as in WRT-2.
# Writes results/exiftool-paths.md. Needs target/release/mkmp4.exe and the unpacked
# ExifTool in fixtures/tools/exiftool (exiftool(-k).exe renamed to exiftool.exe).
$ErrorActionPreference = 'Continue'
$spike = Split-Path $PSScriptRoot -Parent
Set-Location $spike
$et = (Get-ChildItem fixtures/tools/exiftool -Recurse -Filter 'exiftool.exe' | Select-Object -First 1).FullName
$mk = Join-Path $spike 'target/release/mkmp4.exe'
$root = Join-Path $spike 'fixtures/etpaths'
Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
$long = $root
1..6 | ForEach-Object { $long = Join-Path $long ('{0:D50}' -f $_) }
[System.IO.Directory]::CreateDirectory("\\?\$long") | Out-Null
$viet = Join-Path $root 'Ảnh kỷ niệm Đà Lạt 20250105.mp4'
$cases = @(
  @{ label = 'Vietnamese name, plain'; path = $viet },
  @{ label = 'long path, plain'; path = (Join-Path $long 'VID_20250105_220723.mp4') },
  @{ label = 'long path, \\?\ prefix'; path = ('\\?\' + (Join-Path $long 'VID_20250105_220723.mp4')) }
)
$rows = @('| case | path length | read via argfile | write via argfile | raw after write |', '|---|---|---|---|---|')
foreach ($c in $cases) {
  $p = $c.path
  $plain = $p -replace '^\\\\\?\\', ''
  & $mk make $plain mp4
  $argfile = Join-Path $root 'args.txt'
  $enc = New-Object System.Text.UTF8Encoding($false)
  # read
  [System.IO.File]::WriteAllText($argfile, "-charset`nfilename=utf8`n-s3`n-FileType`n$p`n", $enc)
  $r = (& $et -charset exiftool=utf8 -@ $argfile 2>&1 | Out-String).Trim() -replace '\s+', ' '
  # write
  [System.IO.File]::WriteAllText($argfile, "-charset`nfilename=utf8`n-overwrite_original`n-m`n-api`nQuickTimeUTC=1`n-CreateDate=2025:01:05 22:07:23+07:00`n$p`n", $enc)
  $w = (& $et -charset exiftool=utf8 -@ $argfile 2>&1 | Out-String).Trim() -replace '\s+', ' '
  $raw = (& $mk read $plain) -replace ' \| .*$', ''
  $rows += "| $($c.label) | $($p.Length) | $r | $w | $raw |"
}
$rows | Set-Content -Encoding utf8 results/exiftool-paths.md
[System.IO.Directory]::Delete("\\?\$root", $true)
$rows
