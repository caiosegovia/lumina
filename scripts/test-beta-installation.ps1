param(
  [Parameter(Mandatory=$true)][ValidateSet('preflight','baseline','clean','upgrade','uninstall-nsis','reinstall','install-msi','verify-msi','uninstall-msi','verify-profile')][string]$Phase,
  [string]$ArtifactRoot = "artifacts\beta-0.30.0-beta.2",
  [ValidatePattern('^\d+\.\d+\.\d+-\d+$')][string]$PackageVersion = "0.30.0-2"
)
$ErrorActionPreference = "Stop"
$workspace = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$artifact = [IO.Path]::GetFullPath((Join-Path $workspace $ArtifactRoot))
$allowed = [IO.Path]::GetFullPath((Join-Path $workspace "artifacts")) + [IO.Path]::DirectorySeparatorChar
if (-not $artifact.StartsWith($allowed,[StringComparison]::OrdinalIgnoreCase)) { throw "A pasta de QA precisa ficar em artifacts." }
New-Item -ItemType Directory -Path $artifact -Force | Out-Null
$nsisRoot = Join-Path $artifact "installed-nsis"
$msiRoot = Join-Path $artifact "installed-msi"
$evidence = Join-Path $artifact "installation"
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
function Installed-Lumina {
  foreach ($key in @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall')) {
    Get-ChildItem -LiteralPath $key -ErrorAction SilentlyContinue | Get-ItemProperty | Where-Object { $_.DisplayName -eq 'Lumina' }
  }
}
function Assert-NoForeignInstall {
  $registered = @(Installed-Lumina)
  foreach ($app in $registered) {
    $owned = ($app.InstallLocation -and $app.InstallLocation.TrimEnd('\').Equals($nsisRoot,[StringComparison]::OrdinalIgnoreCase)) -or ($app.UninstallString -and $app.UninstallString.IndexOf($nsisRoot,[StringComparison]::OrdinalIgnoreCase) -ge 0)
    if (-not $owned) { throw "Instalacao existente fora da pasta de QA; nenhum instalador foi executado." }
  }
  if (Get-Process lumina -ErrorAction SilentlyContinue) { throw "Encerre o Lumina antes de testar o instalador." }
}
function Profile-Fingerprints {
  $localRoot = Join-Path $env:LOCALAPPDATA 'Lumina'
  foreach ($relative in @('library.json','global-catalog\catalog.json','global-catalog\catalog.sqlite','global-catalog\catalog.sqlite-wal')) {
    $file = Join-Path $localRoot $relative
    if (Test-Path -LiteralPath $file -PathType Leaf) { [pscustomobject]@{path=$relative;sha256=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()} }
  }
}
function Save-Evidence($name,$data) {
  $text = ConvertTo-Json -InputObject $data -Depth 8
  [IO.File]::WriteAllText((Join-Path $evidence "$name.json"),$text,(New-Object Text.UTF8Encoding($false)))
}
function Run-Installer($file,$arguments) {
  $previousProfile=$env:LUMINA_DATA_DIR; $previousWebview=$env:WEBVIEW2_USER_DATA_FOLDER
  try {
    $env:LUMINA_DATA_DIR=Join-Path $artifact 'installer-safety-profile'
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $artifact 'installer-safety-webview'
    $process=Start-Process -FilePath $file -ArgumentList $arguments -WindowStyle Hidden -PassThru -Wait
    if ($process.ExitCode -notin @(0,3010)) { throw "Instalador terminou com codigo $($process.ExitCode). Consulte installation." }
    return $process.ExitCode
  } finally { $env:LUMINA_DATA_DIR=$previousProfile; $env:WEBVIEW2_USER_DATA_FOLDER=$previousWebview }
}
function Installed-Evidence($directory,$kind,$code) {
  $exe=Join-Path $directory 'lumina.exe'
  if (-not (Test-Path -LiteralPath $exe)) { throw "Executavel nao foi instalado em QA." }
  $file=Get-Item -LiteralPath $exe
  [pscustomobject]@{passed=$true;kind=$kind;exitCode=$code;exeSha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant();productVersion=$file.VersionInfo.ProductVersion;fileVersion=$file.VersionInfo.FileVersion;registered=@(Installed-Lumina | Select-Object DisplayName,DisplayVersion,InstallLocation,UninstallString)}
}
function Assert-MsiPayload($result) {
  $reference=Join-Path $artifact 'msi-reference'
  if (-not (Test-Path -LiteralPath $reference)) {
    $file=Join-Path $workspace "src-tauri\target\release\bundle\msi\Lumina_${PackageVersion}_x64_en-US.msi"
    Run-Installer "$env:SystemRoot\System32\msiexec.exe" @('/a',"`"$file`"",'/qn',"TARGETDIR=`"$reference`"") | Out-Null
  }
  $files=@(Get-ChildItem -LiteralPath $reference -Recurse -Filter lumina.exe)
  if ($files.Count -ne 1 -or $result.exeSha256 -ne (Get-FileHash -LiteralPath $files[0].FullName).Hash.ToLowerInvariant()) { throw 'O executavel instalado difere do payload MSI extraido.' }
  $result | Add-Member -NotePropertyName payloadMatches -NotePropertyValue $true
}
if ($Phase -eq 'preflight') {
  if (@(Installed-Lumina).Count -gt 0) { throw "Ja ha Lumina instalado. Use outra maquina/perfil Windows para este teste." }
  if (Get-Process lumina -ErrorAction SilentlyContinue) { throw "Ja ha um Lumina aberto." }
  Save-Evidence 'default-profile-before' @(Profile-Fingerprints)
  Save-Evidence 'preflight' @{passed=$true;existingInstallations=0;runningApplications=0;administrator=([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)}
} elseif ($Phase -eq 'verify-profile') {
  $before=Get-Content -LiteralPath (Join-Path $evidence 'default-profile-before.json') -Raw | ConvertFrom-Json
  $after=@(Profile-Fingerprints)
  $beforeHashes=@($before | ForEach-Object { "$($_.path):$($_.sha256)" } | Sort-Object)
  $afterHashes=@($after | ForEach-Object { "$($_.path):$($_.sha256)" } | Sort-Object)
  if (($beforeHashes -join "`n") -ne ($afterHashes -join "`n")) { throw "O perfil padrao mudou durante a QA." }
  Save-Evidence 'default-profile-preserved' @{passed=$true;files=$after.Count}
} elseif ($Phase -in @('baseline','clean','upgrade','reinstall')) {
  Assert-NoForeignInstall
  if ($Phase -eq 'baseline') {
    if (@(Installed-Lumina).Count -gt 0) { throw "A baseline exige instalacao limpa." }
    $file=Join-Path $artifact 'baseline\Lumina_0.30.0-1_x64-setup.exe'
    $expected='6898f7756ace243bd725f6e3443421ab92858f3b0de7c27a49b10295be44af11'
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) { throw "Hash da baseline difere do asset oficial." }
  } else {
    $file=Join-Path $workspace "src-tauri\target\release\bundle\nsis\Lumina_${PackageVersion}_x64-setup.exe"
    if ($Phase -eq 'upgrade' -and @(Installed-Lumina).Count -ne 1) { throw "A atualizacao exige a baseline de QA instalada." }
    if ($Phase -in @('clean','reinstall') -and @(Installed-Lumina).Count -gt 0) { throw "Instalacao limpa deve comecar sem registro de instalacao." }
  }
  $code=Run-Installer $file @('/S',"/D=$nsisRoot")
  $result=Installed-Evidence $nsisRoot $Phase $code
  if ($Phase -ne 'baseline') {
    if ($result.productVersion -ne $PackageVersion) { throw "A versao instalada difere da candidata." }
    if ($Phase -eq 'reinstall') {
      $previous=Get-Content -LiteralPath (Join-Path $evidence 'upgrade.json') -Raw | ConvertFrom-Json
      if ($result.exeSha256 -ne $previous.exeSha256) { throw "A reinstalacao nao reproduziu o binario NSIS." }
    }
  }
  Save-Evidence $Phase $result
} elseif ($Phase -eq 'uninstall-nsis') {
  Assert-NoForeignInstall
  $file=Join-Path $nsisRoot 'uninstall.exe'
  if (-not (Test-Path -LiteralPath $file)) { throw "Desinstalador da QA ausente." }
  $code=Run-Installer $file @('/S')
  for ($attempt=0;$attempt -lt 60 -and ((Test-Path -LiteralPath (Join-Path $nsisRoot 'lumina.exe')) -or @(Installed-Lumina).Count -gt 0);$attempt++) { Start-Sleep -Milliseconds 500 }
  if ((Test-Path -LiteralPath (Join-Path $nsisRoot 'lumina.exe')) -or @(Installed-Lumina).Count -gt 0) { throw "Desinstalacao nao removeu o executavel/registro." }
  Save-Evidence 'uninstall-nsis' @{passed=$true;exitCode=$code;executableRemoved=$true;registrationRemoved=$true}
} elseif ($Phase -eq 'install-msi') {
  if (@(Installed-Lumina).Count -gt 0 -or (Get-Process lumina -ErrorAction SilentlyContinue)) { throw "MSI exige QA sem outro Lumina instalado/aberto." }
  $file=Join-Path $workspace "src-tauri\target\release\bundle\msi\Lumina_${PackageVersion}_x64_en-US.msi"
  $installer=New-Object -ComObject WindowsInstaller.Installer
  $database=$installer.OpenDatabase($file,0)
  $view=$database.OpenView("SELECT Value FROM Property WHERE Property='ProductCode'");$view.Execute();$record=$view.Fetch();$product=$record.StringData(1);$view.Close()
  [Runtime.InteropServices.Marshal]::FinalReleaseComObject($database) | Out-Null
  [Runtime.InteropServices.Marshal]::FinalReleaseComObject($installer) | Out-Null
  Save-Evidence 'msi-product' @{productCode=$product}
  $code=Run-Installer "$env:SystemRoot\System32\msiexec.exe" @('/i',"`"$file`"",'/qn','/norestart','ALLUSERS=2','MSIINSTALLPERUSER=1',"INSTALLDIR=`"$msiRoot`"",'/L*v',"`"$(Join-Path $evidence 'msi-install.private.log')`"")
  # WiX may restore the previous NSIS directory from its shared InstallDir key.
  if (-not (Test-Path -LiteralPath (Join-Path $msiRoot 'lumina.exe'))) { $msiRoot=$nsisRoot }
  $result=Installed-Evidence $msiRoot 'msi' $code
  Assert-MsiPayload $result
  Save-Evidence 'install-msi' $result
} elseif ($Phase -eq 'verify-msi') {
  # Verify a successful MSI install whose remembered directory differed from INSTALLDIR.
  if (-not (Test-Path -LiteralPath (Join-Path $msiRoot 'lumina.exe'))) { $msiRoot=$nsisRoot }
  $result=Installed-Evidence $msiRoot 'msi' 0
  Assert-MsiPayload $result
  Save-Evidence 'install-msi' $result
} elseif ($Phase -eq 'uninstall-msi') {
  if (Get-Process lumina -ErrorAction SilentlyContinue) { throw "O aplicativo precisa estar encerrado." }
  $product=(Get-Content -LiteralPath (Join-Path $evidence 'msi-product.json') -Raw | ConvertFrom-Json).productCode
  if ($product -notmatch '^\{[0-9A-Fa-f-]{36}\}$') { throw "ProductCode de QA invalido." }
  $code=Run-Installer "$env:SystemRoot\System32\msiexec.exe" @('/x',$product,'/qn','/norestart','/L*v',"`"$(Join-Path $evidence 'msi-uninstall.private.log')`"")
  if ((Test-Path -LiteralPath (Join-Path $msiRoot 'lumina.exe')) -or (Test-Path -LiteralPath (Join-Path $nsisRoot 'lumina.exe')) -or @(Installed-Lumina).Count -gt 0) { throw "MSI nao foi removido completamente." }
  Save-Evidence 'uninstall-msi' @{passed=$true;exitCode=$code;executableRemoved=$true;registrationRemoved=$true}
}
Write-Output "PASS installation phase: $Phase"
