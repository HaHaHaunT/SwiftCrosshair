param([string]$Target)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    if(!$Target) { $Target = ((rustc -vV | Select-String '^host:').ToString() -replace '^host:\s*','') }
    $metadata = cargo metadata --format-version 1 --locked --filter-platform $Target | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
    $nodes = @{}; foreach($n in $metadata.resolve.nodes) { $nodes[$n.id] = $n }
    $seen = [System.Collections.Generic.HashSet[string]]::new()
    $queue = [System.Collections.Generic.Queue[string]]::new(); $queue.Enqueue($metadata.resolve.root)
    while($queue.Count) { $id=$queue.Dequeue(); if($seen.Add($id)) { foreach($d in $nodes[$id].deps) { $queue.Enqueue($d.pkg) } } }
    $lines = [System.Collections.Generic.List[string]]::new()
    $lines.Add('# Third-party notices')
    $lines.Add('')
    $lines.Add('Lucide Icons 0.468.0 — ISC, with Feather MIT attribution. Full notices: assets/icons/LICENSE and licenses/Lucide-Feather-MIT.txt. Original SVG: https://github.com/lucide-icons/lucide/tree/0.468.0')
    $lines.Add('')
    $lines.Add('The supplied SwiftCrosshair brand belongs to its respective owner. It is not a Lucide icon.')
    $lines.Add('')
    $missing = @()
    foreach($p in ($metadata.packages | Where-Object { $seen.Contains($_.id) -and $_.name -ne 'swiftcrosshair' } | Sort-Object name,version)) {
        $src = Split-Path $p.manifest_path -Parent
        $dest = Join-Path $root "licenses/$($p.name)-$($p.version)"
        New-Item -ItemType Directory -Force $dest | Out-Null
        $files = Get-ChildItem -LiteralPath $src -Force | Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE)' }
        foreach($f in $files) { Copy-Item -LiteralPath $f.FullName -Destination $dest -Recurse -Force }
        $existing = Get-ChildItem -LiteralPath $dest -File | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|NOTICE)'
        if(!$files -and !$existing) { $missing += "$($p.name) $($p.version) $($p.license) $($p.repository)" }
        $lines.Add("- $($p.name) $($p.version) — $($p.license). Source: $($p.repository). Notices: licenses/$($p.name)-$($p.version)/")
        @("Package: $($p.name)","Version: $($p.version)","License: $($p.license)","Authors: $($p.authors -join ', ')","Source: $($p.repository)") | Set-Content (Join-Path $dest 'PACKAGE.txt') -Encoding utf8
    }
    $lines | Set-Content (Join-Path $root 'THIRD_PARTY_NOTICES.md') -Encoding utf8
    $full = [System.Collections.Generic.List[string]]::new()
    foreach($notice in (Get-ChildItem (Join-Path $root 'licenses') -File -Recurse | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|NOTICE)|^Lucide-Feather' | Sort-Object FullName)) {
        $relative = $notice.FullName.Substring($root.Length + 1).Replace('\','/')
        $full.Add("`n===== $relative =====`n")
        $full.Add(([IO.File]::ReadAllText($notice.FullName) -replace '(?m)[ \t]+(?=\r?$)',''))
    }
    [IO.File]::WriteAllText((Join-Path $root 'THIRD_PARTY_LICENSES.txt'), ($full -join "`n"), [Text.UTF8Encoding]::new($false))
    if($missing) { throw "Missing license notices: $($missing -join '; ')" }
    Write-Output "Collected notices for $($seen.Count - 1) packages."
} finally { Pop-Location }
