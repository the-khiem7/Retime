<#
.SYNOPSIS
  Asks the Windows shell (property system, the same source Explorer uses) which capture date it shows
  for every file in the folder written by `s1-engine run` (variants none, exif, xmp, exif+xmp).
#>
param(
    [string]$Dir = (Join-Path $env:TEMP 'retime-s1-work\q7')
)
$shell = New-Object -ComObject Shell.Application
$ns = $shell.NameSpace($Dir)
if (-not $ns) { throw "folder not found: $Dir" }
$col = $null
for ($i = 0; $i -lt 400; $i++) { if ($ns.GetDetailsOf($null, $i) -eq 'Date taken') { $col = $i; break } }
$rows = foreach ($f in Get-ChildItem -LiteralPath $Dir -File | Sort-Object Name) {
    $item = $ns.ParseName($f.Name)
    $dt = $item.ExtendedProperty('System.Photo.DateTaken')
    $created = $item.ExtendedProperty('System.ItemDate')
    [pscustomobject]@{
        File       = $f.Name
        DateTaken  = if ($col -ne $null) { ($ns.GetDetailsOf($item, $col) -replace '[^\x20-\x7E]', '') } else { '' }
        PropDateTaken = if ($dt) { ([datetime]$dt).ToString('yyyy-MM-dd HH:mm:ss') } else { '' }
        ItemDate   = if ($created) { ([datetime]$created).ToString('yyyy-MM-dd HH:mm:ss') } else { '' }
    }
}
$rows | Format-Table -AutoSize | Out-String -Width 200
