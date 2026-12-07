$ErrorActionPreference = "Stop"
$version = "0.30.0-beta.2"
$profile = Join-Path $env:LOCALAPPDATA "LuminaBetaTests\$version"
$logs = Join-Path $profile "Lumina\diagnostics"
$destination = Join-Path $PSScriptRoot ("lumina-diagnostico-" + (Get-Date -Format "yyyyMMdd-HHmmss") + ".zip")
$temporary = Join-Path $env:TEMP ("LuminaBetaDiagnostics-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temporary | Out-Null
$copied = 0
foreach ($name in @('session.log','session.previous.log','running.session','last-panic.log','active.operation')) {
  $source = Join-Path $logs $name
  if (Test-Path -LiteralPath $source -PathType Leaf) {
    $item = Get-Item -LiteralPath $source
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw "Link recusado no diagnostico." }
    if ($item.Length -gt 2MB) { throw "Arquivo de diagnostico acima do limite esperado." }
    Copy-Item -LiteralPath $source -Destination (Join-Path $temporary $name)
    $copied++
  }
}
$info = @{version=$version;windows=[Environment]::OSVersion.VersionString;createdAt=(Get-Date).ToUniversalTime().ToString('o');logFiles=$copied;scope='Somente logs do perfil separado. Sem catalogos, midias ou credenciais.'}
[IO.File]::WriteAllText((Join-Path $temporary 'INFO.json'),($info | ConvertTo-Json),(New-Object Text.UTF8Encoding($false)))
Compress-Archive -Path (Join-Path $temporary '*') -DestinationPath $destination -CompressionLevel Optimal
Write-Output "Diagnostico criado em $destination"
Write-Output "Revise caminhos e nomes nos logs antes de compartilhar."
