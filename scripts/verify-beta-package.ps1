$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath($PSScriptRoot) + [IO.Path]::DirectorySeparatorChar
$manifest = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'MANIFEST.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$expected = @('MANIFEST.json','SHA256SUMS.txt')
foreach ($entry in $manifest.files) {
  $path = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot $entry.path))
  if (-not $path.StartsWith($root,[StringComparison]::OrdinalIgnoreCase)) { throw 'Caminho fora do pacote.' }
  $item = Get-Item -LiteralPath $path
  $ancestor = $item
  while ($ancestor -and $ancestor.FullName.StartsWith($root,[StringComparison]::OrdinalIgnoreCase)) {
    if (($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw "Link recusado: $($entry.path)" }
    if ($ancestor -is [IO.DirectoryInfo]) { $ancestor=$ancestor.Parent } else { $ancestor=$ancestor.Directory }
  }
  if ($item.Length -ne $entry.bytes -or (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $entry.sha256) { throw "Integridade divergente: $($entry.path)" }
  $expected += $entry.path.Replace('/','\')
}
$actual = @(Get-ChildItem -LiteralPath $PSScriptRoot -Recurse -File | ForEach-Object { $_.FullName.Substring($root.Length) })
if (Compare-Object ($expected | Sort-Object) ($actual | Sort-Object)) { throw 'Arquivos extras ou ausentes no pacote.' }
$sumPaths = @()
foreach ($line in (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'SHA256SUMS.txt') -Encoding UTF8)) {
  if ($line -notmatch '^([0-9a-f]{64})  (.+)$') { throw 'Lista de hashes invalida.' }
  $hash = $Matches[1]; $relative = $Matches[2]
  $path = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot $relative))
  if (-not $path.StartsWith($root,[StringComparison]::OrdinalIgnoreCase)) { throw 'Hash fora do pacote.' }
  if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $hash) { throw "Hash divergente: $relative" }
  $sumPaths += $relative.Replace('/','\')
}
if (Compare-Object (@($expected | Where-Object {$_ -ne 'SHA256SUMS.txt'}) | Sort-Object) ($sumPaths | Sort-Object)) { throw 'Lista de hashes incompleta.' }
Write-Output "PASS: $($manifest.files.Count) arquivos conferidos por SHA-256; versao $($manifest.version)."
