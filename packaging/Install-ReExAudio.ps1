$ErrorActionPreference = 'Stop'

$package = Split-Path -Parent $MyInvocation.MyCommand.Path
$destination = Join-Path $env:LOCALAPPDATA 'Programs\ReExAudio'
$files = @('reexaudio.exe', 'reexaudio-server.exe', 'reexaudio-peer.exe', 'app.apk', 'README-Windows.txt', 'THIRD_PARTY.md')

foreach ($file in $files) {
    if (-not (Test-Path -LiteralPath (Join-Path $package $file) -PathType Leaf)) {
        throw "Falta $file. Extrae el ZIP completo antes de instalar."
    }
}

New-Item -ItemType Directory -Force -Path $destination | Out-Null
foreach ($file in $files) {
    Copy-Item -LiteralPath (Join-Path $package $file) -Destination (Join-Path $destination $file) -Force
}

$programs = [Environment]::GetFolderPath('Programs')
if (-not $programs) { throw 'No se encontró la carpeta del menú Inicio.' }
$shortcutPath = Join-Path $programs 'ReExAudio.lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = Join-Path $destination 'reexaudio.exe'
$shortcut.WorkingDirectory = $destination
$shortcut.IconLocation = "$(Join-Path $destination 'reexaudio.exe'),0"
$shortcut.Description = 'ReExAudio'
$shortcut.Save()

Write-Host "ReExAudio instalado. Búscalo en el menú Inicio."
