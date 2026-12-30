<#
.SYNOPSIS
  NihiPerfCAD Windows User-Level Uninstaller.
#>
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\NihiPerfCAD"),
    [switch]$RemoveUserData
)

$ErrorActionPreference = "SilentlyContinue"
Write-Host "Uninstalling NihiPerfCAD from: $InstallDir" -ForegroundColor Yellow

# Remove shortcuts
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\NihiPerfCAD"
if (Test-Path $StartMenuDir) { Remove-Item -Recurse -Force $StartMenuDir }
$DesktopLink = Join-Path ([Environment]::GetFolderPath("Desktop")) "NihiPerfCAD.lnk"
if (Test-Path $DesktopLink) { Remove-Item -Force $DesktopLink }

# Remove file associations
foreach ($k in @(
    "HKCU:\Software\Classes\.npcad",
    "HKCU:\Software\Classes\.npass",
    "HKCU:\Software\Classes\NihiPerfCAD.Project"
)) {
    if (Test-Path $k) { Remove-Item -Recurse -Force $k }
}

# Remove from User PATH
$CurrentPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($CurrentPath) {
    $Filtered = ($CurrentPath.Split(';') | Where-Object { $_ -and ($_ -ne $InstallDir) }) -join ';'
    [Environment]::SetEnvironmentVariable("Path", $Filtered, "User")
}

# Remove install folder
if (Test-Path $InstallDir) {
    Remove-Item -Recurse -Force $InstallDir
}

if ($RemoveUserData) {
    $UserData = Join-Path $env:APPDATA "NihiPerfCAD"
    if (Test-Path $UserData) { Remove-Item -Recurse -Force $UserData }
}

Write-Host "NihiPerfCAD has been uninstalled." -ForegroundColor Green
