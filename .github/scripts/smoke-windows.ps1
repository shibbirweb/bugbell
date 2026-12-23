# Starts the built app and checks that it stays, shows Settings (there is no token on a fresh machine, so it never asks
# Sentry) and carries its version and name.
#
# Usage: .github/scripts/smoke-windows.ps1 <path to bugbell.exe> <version> <folder for the pictures>
param([string]$BinaryPath, [string]$Version, [string]$PictureFolder)
$ErrorActionPreference = 'Stop'

New-Item -ItemType Directory -Force $PictureFolder | Out-Null
$versionInfo = (Get-Item $BinaryPath).VersionInfo
if ($versionInfo.ProductVersion -ne $Version -or $versionInfo.ProductName -ne 'Bugbell') {
    throw "Wrong version info: $($versionInfo.ProductName) $($versionInfo.ProductVersion)"
}

$app = Start-Process $BinaryPath -PassThru
Start-Sleep 10

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$picture = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
[System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
$picture.Save((Join-Path (Resolve-Path $PictureFolder) 'windows.png'))

$app.Refresh()
if ($app.HasExited) {
    throw "Bugbell stopped within ten seconds with code $($app.ExitCode)"
}
if ($app.MainWindowTitle -ne 'Bugbell Settings') {
    throw "Settings did not open, the main window is '$($app.MainWindowTitle)'"
}
$shownName = (Get-ItemProperty 'HKCU:\Software\Classes\AppUserModelId\io.github.shibbirweb.bugbell').DisplayName
if ($shownName -ne 'Bugbell') {
    throw "Notifications would not carry the app's name: '$shownName'"
}

$app.CloseMainWindow() | Out-Null
Start-Sleep 3
if ($app.HasExited) {
    throw 'Closing the window ended Bugbell, but the tray icon must keep it'
}
Stop-Process $app
Write-Host 'Bugbell runs.'
