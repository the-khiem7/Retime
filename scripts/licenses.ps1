<#
.SYNOPSIS
  Lists the licenses of every crate that ships in the Retime binaries and keeps THIRD_PARTY_NOTICES.md in step.
.DESCRIPTION
  Reads `cargo metadata --locked` for the Windows target and follows normal (not build, not dev) dependencies
  from `retime-app` and `retime-cli`. Each crate's SPDX expression is evaluated: the crate is accepted when at
  least one alternative of the expression consists only of accepted licenses (permissive licenses and the Slint
  Royalty-free license that Retime uses). A crate with a copyleft or unknown license in every alternative is
  flagged and the script exits with 1.

  -Mode Check   compares the generated table with the one between the markers of THIRD_PARTY_NOTICES.md (default)
  -Mode Write   rewrites the table between the markers
  -Mode Texts   writes the license files of every shipped crate, de-duplicated, to -Out (used by package.ps1)
  -Mode Report  prints the grouped summary only
.PARAMETER Mode
  Check, Write, Texts or Report.
.PARAMETER Out
  Output file for -Mode Texts.
#>
[CmdletBinding()]
param(
    [ValidateSet('Check', 'Write', 'Texts', 'Report')]
    [string]$Mode = 'Check',
    [string]$Out
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$accepted = @(
    'MIT', 'Apache-2.0', 'Unlicense', 'Zlib', 'BSD-2-Clause', 'BSD-3-Clause', 'ISC', '0BSD', 'BSL-1.0',
    'CC0-1.0', 'Unicode-3.0', 'LicenseRef-Slint-Royalty-free-2.0'
)
$copyleft = '^(A|L)?GPL|^MPL|^EPL|^CDDL|^OSL|^EUPL|^CC-BY-SA'
$markerStart = '<!-- crates:start -->'
$markerEnd = '<!-- crates:end -->'

# --- SPDX evaluation --------------------------------------------------------------------------------
function Read-Tokens([string]$expr) {
    $e = $expr -replace '\s*/\s*', ' OR '
    [regex]::Matches($e, '\(|\)|[^\s()]+') | ForEach-Object { $_.Value }
}

# Evaluates an SPDX expression (OR lower than AND, parentheses). Returns Ok when the expression can be met
# using accepted licenses only, and the ids of the first way to meet it.
function Test-Expression([string[]]$tokens) {
    $script:tk = $tokens
    $script:pos = 0
    function ParseOr {
        $res = ParseAnd
        while ($script:pos -lt $script:tk.Count -and $script:tk[$script:pos] -eq 'OR') {
            $script:pos++
            $next = ParseAnd
            if (-not $res.Ok -and $next.Ok) { $res = $next }
        }
        $res
    }
    function ParseAnd {
        $res = ParseTerm
        while ($script:pos -lt $script:tk.Count -and $script:tk[$script:pos] -eq 'AND') {
            $script:pos++
            $next = ParseTerm
            $res = [pscustomobject]@{ Ok = ($res.Ok -and $next.Ok); Ids = @($res.Ids + $next.Ids) }
        }
        $res
    }
    function ParseTerm {
        $t = $script:tk[$script:pos]
        if ($t -eq '(') {
            $script:pos++
            $inner = ParseOr
            $script:pos++
            return $inner
        }
        $script:pos++
        [pscustomobject]@{ Ok = ($accepted -contains $t); Ids = @($t) }
    }
    ParseOr
}

function Resolve-License($pkg) {
    $expr = $pkg.license
    if ([string]::IsNullOrWhiteSpace($expr) -and $pkg.license_file) {
        # A crate that declares a license file instead of an SPDX field: recognise the MIT text.
        $file = Join-Path (Split-Path -Parent $pkg.manifest_path) $pkg.license_file
        if ((Test-Path $file) -and ((Get-Content $file -Raw) -match '(?s)^\s*MIT License.*Permission is hereby granted, free of charge')) { $expr = 'MIT' }
    }
    if ([string]::IsNullOrWhiteSpace($expr)) {
        return [pscustomobject]@{ Ok = $false; Used = 'unknown (no license field)'; Flag = 'unknown' }
    }
    $tokens = Read-Tokens $expr
    $r = Test-Expression $tokens
    if ($r.Ok) {
        return [pscustomobject]@{ Ok = $true; Used = ($r.Ids -join ' AND '); Flag = '' }
    }
    $ids = $tokens | Where-Object { $_ -notin 'OR', 'AND', '(', ')' }
    $flag = if ($ids | Where-Object { $_ -match $copyleft }) { 'copyleft' } else { 'unknown' }
    [pscustomobject]@{ Ok = $false; Used = $expr; Flag = $flag }
}
# --- dependency closure ----------------------------------------------------------------------------
$json = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$meta = ($json -join "`n") | ConvertFrom-Json
$byId = @{}
foreach ($p in $meta.packages) { $byId[$p.id] = $p }
$nodes = @{}
foreach ($n in $meta.resolve.nodes) { $nodes[$n.id] = $n }
$workspace = @{}
foreach ($id in $meta.workspace_members) { $workspace[$id] = $true }

$start = $meta.packages | Where-Object { $_.name -in 'retime-app', 'retime-cli' } | ForEach-Object { $_.id }
$seen = @{}
$queue = [System.Collections.Generic.Queue[string]]::new()
foreach ($s in $start) { $queue.Enqueue($s); $seen[$s] = $true }
while ($queue.Count -gt 0) {
    $id = $queue.Dequeue()
    foreach ($d in $nodes[$id].deps) {
        $normal = $d.dep_kinds | Where-Object { $null -eq $_.kind }
        if ($normal -and -not $seen.ContainsKey($d.pkg)) {
            $seen[$d.pkg] = $true
            $queue.Enqueue($d.pkg)
        }
    }
}
$shipped = $seen.Keys | ForEach-Object { $byId[$_] } | Where-Object { -not $workspace.ContainsKey($_.id) } |
    Sort-Object name, version

$rows = foreach ($p in $shipped) {
    $r = Resolve-License $p
    [pscustomobject]@{ Name = $p.name; Version = $p.version; Declared = $(if ($p.license) { $p.license } elseif ($r.Ok) { "$($r.Used) (license file)" } else { $null }); Used = $r.Used; Ok = $r.Ok; Flag = $r.Flag; Pkg = $p }
}

$flagged = @($rows | Where-Object { -not $_.Ok })

# --- table -----------------------------------------------------------------------------------------
function New-Table {
    $sb = [System.Text.StringBuilder]::new()
    [void]$sb.AppendLine("Generated by ``scripts/licenses.ps1 -Mode Write`` from ``Cargo.lock`` for the Windows target: $($rows.Count) crates that ship in ``retime.exe`` and ``retime-cli.exe`` (normal dependencies only). The license column is the declared SPDX expression; a crate offered under several licenses is used under the permissive one.")
    [void]$sb.AppendLine()
    [void]$sb.AppendLine('| Crate | Version | License |')
    [void]$sb.AppendLine('|---|---|---|')
    foreach ($r in $rows) {
        $lic = if ($r.Declared) { $r.Declared -replace '\|', '/' } else { 'none declared' }
        [void]$sb.AppendLine("| $($r.Name) | $($r.Version) | $lic |")
    }
    ($sb.ToString() -replace "`r`n", "`n").TrimEnd()
}

function Write-Summary {
    Write-Host "Shipped crates: $($rows.Count)"
    $rows | Group-Object Declared | Sort-Object Count -Descending | ForEach-Object {
        Write-Host ('{0,4}  {1}' -f $_.Count, $(if ($_.Name) { $_.Name } else { '(none declared)' }))
    }
    $slint = @($rows | Where-Object { $_.Declared -match 'LicenseRef-Slint' })
    Write-Host "Under the Slint Royalty-free license: $($slint.Count) crates"
    if ($flagged.Count -gt 0) {
        Write-Host "FLAGGED: $($flagged.Count)" -ForegroundColor Red
        foreach ($f in $flagged) { Write-Host "  $($f.Flag): $($f.Name) $($f.Version) [$($f.Declared)]" -ForegroundColor Red }
    } else {
        Write-Host 'No copyleft and no unknown license in any shipped crate (outside the accepted alternatives).'
    }
}

switch ($Mode) {
    'Report' { Write-Summary }
    'Write' {
        $path = Join-Path $root 'THIRD_PARTY_NOTICES.md'
        $text = Get-Content $path -Raw
        $s = $text.IndexOf($markerStart); $e = $text.IndexOf($markerEnd)
        if ($s -lt 0 -or $e -lt 0) { throw 'markers missing in THIRD_PARTY_NOTICES.md' }
        $new = $text.Substring(0, $s + $markerStart.Length) + "`n`n" + (New-Table) + "`n`n" + $text.Substring($e)
        [IO.File]::WriteAllText($path, $new, [Text.UTF8Encoding]::new($false))
        Write-Summary
        Write-Host 'THIRD_PARTY_NOTICES.md updated.'
    }
    'Check' {
        $path = Join-Path $root 'THIRD_PARTY_NOTICES.md'
        $text = (Get-Content $path -Raw) -replace "`r`n", "`n"
        $s = $text.IndexOf($markerStart); $e = $text.IndexOf($markerEnd)
        if ($s -lt 0 -or $e -lt 0) { Write-Host 'markers missing in THIRD_PARTY_NOTICES.md'; exit 1 }
        $have = $text.Substring($s + $markerStart.Length, $e - $s - $markerStart.Length).Trim()
        $want = (New-Table).Trim()
        Write-Summary
        if ($have -ne $want) {
            Write-Host 'FAILED: THIRD_PARTY_NOTICES.md does not match the dependency tree. Run scripts/licenses.ps1 -Mode Write.' -ForegroundColor Red
            exit 1
        }
        Write-Host "THIRD_PARTY_NOTICES.md matches the dependency tree ($($rows.Count) crates)."
    }
    'Texts' {
        if (-not $Out) { throw '-Out is required for -Mode Texts' }
        $seenHash = @{}
        $sb = [System.Text.StringBuilder]::new()
        [void]$sb.AppendLine('Licenses of the Rust crates compiled into Retime.')
        [void]$sb.AppendLine('Each block lists the crates that carry this exact text and the file it comes from.')
        [void]$sb.AppendLine()
        $groups = @{}
        $missing = @()
        foreach ($r in $rows) {
            $dir = Split-Path -Parent $r.Pkg.manifest_path
            $files = Get-ChildItem $dir -File -ErrorAction SilentlyContinue |
                Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|UNLICENSE|NOTICE)' -and $_.Length -lt 200KB }
            if (-not $files) { $missing += "$($r.Name) $($r.Version)"; continue }
            foreach ($f in $files) {
                $body = (Get-Content $f.FullName -Raw) -replace "`r`n", "`n"
                $sha = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($body)))
                if (-not $groups.ContainsKey($sha)) { $groups[$sha] = @{ Body = $body; Crates = [System.Collections.Generic.List[string]]::new() } }
                $groups[$sha].Crates.Add("$($r.Name) $($r.Version) ($($f.Name))")
            }
        }
        foreach ($g in $groups.Values | Sort-Object { $_.Crates[0] }) {
            [void]$sb.AppendLine(('=' * 78))
            [void]$sb.AppendLine(($g.Crates -join "`n"))
            [void]$sb.AppendLine(('-' * 78))
            [void]$sb.AppendLine($g.Body.TrimEnd())
            [void]$sb.AppendLine()
        }
        if ($missing.Count -gt 0) {
            [void]$sb.AppendLine(('=' * 78))
            [void]$sb.AppendLine('Crates that ship no license file in their package (the license is the SPDX expression in THIRD_PARTY_NOTICES.md):')
            foreach ($m in $missing) { [void]$sb.AppendLine("  $m") }
        }
        [IO.File]::WriteAllText($Out, $sb.ToString(), [Text.UTF8Encoding]::new($false))
        Write-Host "Wrote $Out ($($groups.Count) distinct texts, $($missing.Count) crates without a license file)."
    }
}
if ($flagged.Count -gt 0 -and $Mode -ne 'Texts') { exit 1 }
