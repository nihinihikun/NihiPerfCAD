<#
.SYNOPSIS
  NihiPerfCAD Windows User-Level Installer (No Admin Required).
.DESCRIPTION
  Installs NihiPerfCAD, NihiPerfCAD-LibEditor, nihiperfcad-cli, built-in libraries,
  and manuals into %LOCALAPPDATA%\Programs\NihiPerfCAD, creates Start Menu / Desktop
  shortcuts, registers .npcad / .npass file associations, and adds CLI to User PATH.
#>
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\NihiPerfCAD"),
    [switch]$NoDesktopShortcut,
    [switch]$NoPath,
    [switch]$NoFileAssociation
)

$ErrorActionPreference = "Stop"
$SourceDir = Split-Path -Parent $MyInvocation.MyCommand.Path

# Verify source binaries exist (works both inside portable ZIP and from packaging\windows\)
if (-not (Test-Path (Join-Path $SourceDir "NihiPerfCAD.exe"))) {
    $RepoRoot = Resolve-Path (Join-Path $SourceDir "..\..")
    if (Test-Path (Join-Path $RepoRoot "NihiPerfCAD.exe")) {
        $SourceDir = $RepoRoot.Path
    } else {
        throw "NihiPerfCAD.exe not found next to install.ps1. Build first or run from the extracted release folder."
    }
}

Write-Host "Installing NihiPerfCAD to: $InstallDir" -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

foreach ($file in @("NihiPerfCAD.exe", "NihiPerfCAD-LibEditor.exe", "nihiperfcad-cli.exe", "LICENSE", "THIRD_PARTY_LICENSES.md", "README.md", "README.en.md", "README.zh-CN.md", "uninstall.ps1")) {
    $src = Join-Path $SourceDir $file
    if (Test-Path $src) {
        Copy-Item -Force $src (Join-Path $InstallDir $file)
    }
}
foreach ($dir in @("library", "docs")) {
    $src = Join-Path $SourceDir $dir
    if (Test-Path $src) {
        Copy-Item -Recurse -Force $src (Join-Path $InstallDir $dir)
    }
}
if (-not (Test-Path (Join-Path $InstallDir "uninstall.ps1"))) {
    $uninst = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "uninstall.ps1"
    if (Test-Path $uninst) {
        Copy-Item -Force $uninst (Join-Path $InstallDir "uninstall.ps1")
    }
}

# Create Start Menu & Desktop Shortcuts
$WshShell = New-Object -ComObject WScript.Shell
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\NihiPerfCAD"
New-Item -ItemType Directory -Force -Path $StartMenuDir | Out-Null

function New-Shortcut($LinkPath, $TargetPath, $Desc) {
    $sc = $WshShell.CreateShortcut($LinkPath)
    $sc.TargetPath = $TargetPath
    $sc.WorkingDirectory = $InstallDir
    $sc.IconLocation = "$TargetPath,0"
    $sc.Description = $Desc
    $sc.Save()
}

$MainExe = Join-Path $InstallDir "NihiPerfCAD.exe"
$LibExe  = Join-Path $InstallDir "NihiPerfCAD-LibEditor.exe"
New-Shortcut (Join-Path $StartMenuDir "NihiPerfCAD.lnk") $MainExe "NihiPerfCAD Perfboard CAD Editor"
if (Test-Path $LibExe) {
    New-Shortcut (Join-Path $StartMenuDir "NihiPerfCAD Library Editor.lnk") $LibExe "NihiPerfCAD Component Library Editor"
}
if (-not $NoDesktopShortcut) {
    $Desktop = [Environment]::GetFolderPath("Desktop")
    New-Shortcut (Join-Path $Desktop "NihiPerfCAD.lnk") $MainExe "NihiPerfCAD Perfboard CAD Editor"
}

# Register .npcad & .npass File Associations under HKCU
if (-not $NoFileAssociation) {
    $Base = "HKCU:\Software\Classes"
    New-Item -Path "$Base\.npcad" -Force | Out-Null
    Set-ItemProperty -Path "$Base\.npcad" -Name "(Default)" -Value "NihiPerfCAD.Project"
    New-Item -Path "$Base\.npass" -Force | Out-Null
    Set-ItemProperty -Path "$Base\.npass" -Name "(Default)" -Value "NihiPerfCAD.Project"
    New-Item -Path "$Base\NihiPerfCAD.Project\DefaultIcon" -Force | Out-Null
    Set-ItemProperty -Path "$Base\NihiPerfCAD.Project" -Name "(Default)" -Value "NihiPerfCAD Perfboard Project"
    Set-ItemProperty -Path "$Base\NihiPerfCAD.Project\DefaultIcon" -Name "(Default)" -Value "`"$MainExe`",0"
    New-Item -Path "$Base\NihiPerfCAD.Project\shell\open\command" -Force | Out-Null
    Set-ItemProperty -Path "$Base\NihiPerfCAD.Project\shell\open\command" -Name "(Default)" -Value "`"$MainExe`" `"%1`""
}

# Add to User PATH
if (-not $NoPath) {
    $CurrentPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $CurrentPath) { $CurrentPath = "" }
    $Parts = $CurrentPath.Split(';') | Where-Object { $_ -ne "" }
    if ($Parts -notcontains $InstallDir) {
        $NewPath = ($Parts + $InstallDir) -join ';'
        [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    }
}

Write-Host "NihiPerfCAD installation completed!" -ForegroundColor Green
Write-Host "  App:       $MainExe"
Write-Host "  LibEditor: $LibExe"
Write-Host "  CLI:       $(Join-Path $InstallDir 'nihiperfcad-cli.exe')"
Write-Host "  Uninstall: Run '$(Join-Path $InstallDir 'uninstall.ps1')'"
