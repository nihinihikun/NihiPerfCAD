# Packaging & Installers (`packaging/`)

This directory contains native installer builders for all 6 supported platforms (**Windows x64 / ARM64**, **macOS Apple Silicon ARM64 / Intel x64**, and **Linux x64 / ARM64**).

## Supported Targets & Artifacts

| Platform | Target Triple | Installers / Archives |
| :--- | :--- | :--- |
| **Windows x64** | `x86_64-pc-windows-msvc` | Inno Setup GUI Installer (`-setup.exe`), Portable ZIP with `install.ps1` (`-portable.zip`) |
| **Windows ARM64** | `aarch64-pc-windows-msvc` | Inno Setup GUI Installer (`-setup.exe`), Portable ZIP with `install.ps1` (`-portable.zip`) |
| **macOS Apple Silicon** | `aarch64-apple-darwin` | Drag-and-drop DMG (`-macos-arm64.dmg`), Portable tarball (`-portable.tar.gz`) |
| **macOS Intel** | `x86_64-apple-darwin` | Drag-and-drop DMG (`-macos-x64.dmg`), Portable tarball (`-portable.tar.gz`) |
| **Linux x64** | `x86_64-unknown-linux-gnu` | Debian/Ubuntu `.deb` (`_amd64.deb`), Universal tarball with `install.sh` (`-linux-x64.tar.gz`) |
| **Linux ARM64** | `aarch64-unknown-linux-gnu` | Debian/Ubuntu/RPi OS `.deb` (`_arm64.deb`), Universal tarball with `install.sh` (`-linux-arm64.tar.gz`) |

## Building Locally

### Windows (PowerShell)
```powershell
# x64
.\packaging\windows\build_release.ps1 -Target x86_64-pc-windows-msvc -ArchLabel x64
# ARM64 (requires rustup target add aarch64-pc-windows-msvc & MSVC ARM64 build tools)
.\packaging\windows\build_release.ps1 -Target aarch64-pc-windows-msvc -ArchLabel arm64
```
If Inno Setup 6 (`ISCC.exe`) is installed, the GUI `.exe` installer is built automatically alongside the portable `.zip`.

### macOS
```bash
# Apple Silicon (ARM64)
./packaging/macos/build_dmg.sh --target aarch64-apple-darwin --arch arm64
# Intel (x64)
./packaging/macos/build_dmg.sh --target x86_64-apple-darwin --arch x64
```

### Linux
```bash
# x64
./packaging/linux/build_packages.sh --target x86_64-unknown-linux-gnu --arch x64 --deb-arch amd64
# ARM64
./packaging/linux/build_packages.sh --target aarch64-unknown-linux-gnu --arch arm64 --deb-arch arm64
```

## Automated GitHub Releases

Pushing a version tag (e.g. `git tag v0.1.0 && git push origin v0.1.0`) automatically triggers `.github/workflows/release.yml`, which builds all 6 platforms, generates every installer and `SHA256SUMS.txt`, and publishes them to GitHub Releases.
