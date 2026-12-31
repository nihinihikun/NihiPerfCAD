<#
.SYNOPSIS
  Build NihiPerfCAD Windows release archives (Portable ZIP + Inno Setup Installer .exe).
.EXAMPLE
  .\packaging\windows\build_release.ps1 -Target x86_64-pc-windows-msvc -ArchLabel x64
  .\packaging\windows\build_release.ps1 -Target aarch64-pc-windows-msvc -ArchLabel arm64
#>
param(
    [string]$Target = "x86_64-pc-windows-msvc",
    [string]$ArchLabel = "x64",
    [string]$Version = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "..\..")).Path
Push-Location $RepoRoot

try {
    if (-not $Version) {
        $CargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
        if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        } else {
            $Version = "0.1.0"
        }
    }

    if (-not $SkipBuild) {
        Write-Host "Building workspace for $Target..." -ForegroundColor Cyan
        cargo build --release --workspace --target $Target
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $Target" }
    }

    $BinDir = Join-Path $RepoRoot "target\$Target\release"
    if (-not (Test-Path (Join-Path $BinDir "NihiPerfCAD.exe"))) {
        $BinDir = Join-Path $RepoRoot "target\release"
    }
    if (-not (Test-Path (Join-Path $BinDir "NihiPerfCAD.exe"))) {
        throw "Built binaries not found in $BinDir"
    }

    $DistDir  = Join-Path $RepoRoot "dist"
    $StageDir = Join-Path $DistDir "stage-windows-$ArchLabel"
    if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
    New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

    foreach ($exe in @("NihiPerfCAD.exe", "NihiPerfCAD-LibEditor.exe", "nihiperfcad-cli.exe")) {
        Copy-Item -Force (Join-Path $BinDir $exe) (Join-Path $StageDir $exe)
    }
    foreach ($doc in @("LICENSE", "THIRD_PARTY_LICENSES.md", "README.md", "README.en.md", "README.zh-CN.md", "CHANGELOG.md")) {
        Copy-Item -Force (Join-Path $RepoRoot $doc) (Join-Path $StageDir $doc)
    }
    Copy-Item -Force (Join-Path $RepoRoot "packaging\windows\install.ps1") (Join-Path $StageDir "install.ps1")
    Copy-Item -Force (Join-Path $RepoRoot "packaging\windows\uninstall.ps1") (Join-Path $StageDir "uninstall.ps1")
    Copy-Item -Recurse -Force (Join-Path $RepoRoot "library") (Join-Path $StageDir "library")
    Copy-Item -Recurse -Force (Join-Path $RepoRoot "docs") (Join-Path $StageDir "docs")

    # 1. Portable ZIP (includes install.ps1 / uninstall.ps1)
    $ZipPath = Join-Path $DistDir "NihiPerfCAD-$Version-windows-$ArchLabel-portable.zip"
    if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
    Compress-Archive -Path "$StageDir\*" -DestinationPath $ZipPath -CompressionLevel Optimal
    Write-Host "Created portable archive: $ZipPath" -ForegroundColor Green

    # 2. Inno Setup GUI Installer (.exe) if ISCC.exe is installed
    $Iscc = $null
    foreach ($cand in @(
        (Get-Command iscc -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        "C:\Program Files\Inno Setup 6\ISCC.exe"
    )) {
        if ($cand -and (Test-Path $cand)) { $Iscc = $cand; break }
    }

    if ($Iscc) {
        $ArchAllowed = if ($ArchLabel -eq "arm64") { "arm64" } else { "x64compatible" }
        $IssPath = Join-Path $RepoRoot "packaging\windows\NihiPerfCAD.iss"
        Write-Host "Building Inno Setup installer with $Iscc..." -ForegroundColor Cyan
        & $Iscc "/DAppVersion=$Version" "/DArchLabel=$ArchLabel" "/DArchAllowed=$ArchAllowed" "/DStageDir=$StageDir" "/DOutputDirPath=$DistDir" $IssPath
        if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
        Write-Host "Created GUI installer: $(Join-Path $DistDir "NihiPerfCAD-$Version-windows-$ArchLabel-setup.exe")" -ForegroundColor Green
    } else {
        Write-Host "Note: Inno Setup (ISCC.exe) not found locally; skipped .exe installer (CI builds it automatically)." -ForegroundColor Yellow
    }
}
finally {
    Pop-Location
}
