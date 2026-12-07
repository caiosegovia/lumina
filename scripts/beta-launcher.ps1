$ErrorActionPreference = "Stop"
$version = "0.30.0-beta.2"
$exe = Join-Path $PSScriptRoot "Lumina-portable\Lumina.exe"
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Extraia a pasta inteira do pacote antes de iniciar." }
$profile = Join-Path $env:LOCALAPPDATA "LuminaBetaTests\$version"
New-Item -ItemType Directory -Path $profile -Force | Out-Null
$previousData = $env:LUMINA_DATA_DIR
$previousWebview = $env:WEBVIEW2_USER_DATA_FOLDER
try {
  $env:LUMINA_DATA_DIR = $profile
  $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $profile "WebView2"
  Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -WindowStyle Normal | Out-Null
} finally {
  $env:LUMINA_DATA_DIR = $previousData
  $env:WEBVIEW2_USER_DATA_FOLDER = $previousWebview
}
