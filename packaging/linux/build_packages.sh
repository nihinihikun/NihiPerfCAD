#!/usr/bin/env bash
# Build Linux .deb package (Debian/Ubuntu/Raspberry Pi OS) and universal .tar.gz installer.
# Usage:
#   ./packaging/linux/build_packages.sh --target x86_64-unknown-linux-gnu --arch x64 --deb-arch amd64
#   ./packaging/linux/build_packages.sh --target aarch64-unknown-linux-gnu --arch arm64 --deb-arch arm64
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

TARGET="${TARGET:-x86_64-unknown-linux-gnu}"
ARCH_LABEL="${ARCH_LABEL:-x64}"
DEB_ARCH="${DEB_ARCH:-amd64}"
VERSION=""
SKIP_BUILD=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target) TARGET="$2"; shift 2 ;;
    --arch) ARCH_LABEL="$2"; shift 2 ;;
    --deb-arch) DEB_ARCH="$2"; shift 2 ;;
    --version) VERSION="$2"; shift 2 ;;
    --skip-build) SKIP_BUILD=1; shift ;;
    *) echo "Unknown option: $1" >&2; exit 1 ;;
  esac
done

cd "${REPO_ROOT}"
if [[ -z "${VERSION}" ]]; then
  VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
  VERSION="${VERSION:-0.1.0}"
fi

if [[ "${SKIP_BUILD}" -eq 0 ]]; then
  echo "Building NihiPerfCAD for ${TARGET}..."
  cargo build --release --workspace --target "${TARGET}"
fi

BIN_DIR="${REPO_ROOT}/target/${TARGET}/release"
if [[ ! -f "${BIN_DIR}/NihiPerfCAD" ]]; then
  BIN_DIR="${REPO_ROOT}/target/release"
fi
for b in NihiPerfCAD NihiPerfCAD-LibEditor nihiperfcad-cli; do
  if [[ ! -f "${BIN_DIR}/${b}" ]]; then
    echo "Missing binary: ${BIN_DIR}/${b}" >&2
    exit 1
  fi
done

DIST_DIR="${REPO_ROOT}/dist"
STAGE_DIR="${DIST_DIR}/stage-linux-${ARCH_LABEL}"
rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}"

# 1. Universal tarball (.tar.gz) with install.sh / uninstall.sh
PKG_NAME="NihiPerfCAD-${VERSION}-linux-${ARCH_LABEL}"
TAR_ROOT="${STAGE_DIR}/${PKG_NAME}"
mkdir -p "${TAR_ROOT}/assets"
install -m 755 "${BIN_DIR}/NihiPerfCAD" "${TAR_ROOT}/NihiPerfCAD"
install -m 755 "${BIN_DIR}/NihiPerfCAD-LibEditor" "${TAR_ROOT}/NihiPerfCAD-LibEditor"
install -m 755 "${BIN_DIR}/nihiperfcad-cli" "${TAR_ROOT}/nihiperfcad-cli"
install -m 755 "${SCRIPT_DIR}/install.sh" "${TAR_ROOT}/install.sh"
install -m 755 "${SCRIPT_DIR}/uninstall.sh" "${TAR_ROOT}/uninstall.sh"
cp "${SCRIPT_DIR}/nihiperfcad.desktop" "${SCRIPT_DIR}/nihiperfcad-libeditor.desktop" "${SCRIPT_DIR}/nihiperfcad-mime.xml" "${TAR_ROOT}/"
cp "${REPO_ROOT}/assets/icon.png" "${TAR_ROOT}/assets/icon.png"
cp -R "${REPO_ROOT}/library" "${REPO_ROOT}/docs" "${TAR_ROOT}/"
cp "${REPO_ROOT}/LICENSE" "${REPO_ROOT}/THIRD_PARTY_LICENSES.md" "${REPO_ROOT}/README.md" "${REPO_ROOT}/README.en.md" "${REPO_ROOT}/README.zh-CN.md" "${TAR_ROOT}/"

TAR_PATH="${DIST_DIR}/${PKG_NAME}.tar.gz"
rm -f "${TAR_PATH}"
tar -C "${STAGE_DIR}" -czf "${TAR_PATH}" "${PKG_NAME}"
echo "Created Linux universal archive: ${TAR_PATH}"

# 2. Debian / Ubuntu / Raspberry Pi OS .deb package
if command -v dpkg-deb >/dev/null 2>&1; then
  DEB_ROOT="${STAGE_DIR}/deb-root"
  mkdir -p "${DEB_ROOT}/DEBIAN" \
           "${DEB_ROOT}/usr/bin" \
           "${DEB_ROOT}/usr/share/nihiperfcad" \
           "${DEB_ROOT}/usr/share/applications" \
           "${DEB_ROOT}/usr/share/icons/hicolor/256x256/apps" \
           "${DEB_ROOT}/usr/share/mime/packages" \
           "${DEB_ROOT}/usr/share/doc/nihiperfcad"

  install -m 755 "${BIN_DIR}/NihiPerfCAD" "${DEB_ROOT}/usr/bin/NihiPerfCAD"
  install -m 755 "${BIN_DIR}/NihiPerfCAD-LibEditor" "${DEB_ROOT}/usr/bin/NihiPerfCAD-LibEditor"
  install -m 755 "${BIN_DIR}/nihiperfcad-cli" "${DEB_ROOT}/usr/bin/nihiperfcad-cli"
  cp -R "${REPO_ROOT}/library" "${DEB_ROOT}/usr/share/nihiperfcad/library"
  cp -R "${REPO_ROOT}/docs" "${DEB_ROOT}/usr/share/nihiperfcad/docs"
  install -m 644 "${REPO_ROOT}/LICENSE" "${DEB_ROOT}/usr/share/doc/nihiperfcad/copyright"
  install -m 644 "${REPO_ROOT}/THIRD_PARTY_LICENSES.md" "${DEB_ROOT}/usr/share/doc/nihiperfcad/THIRD_PARTY_LICENSES.md"
  install -m 644 "${REPO_ROOT}/assets/icon.png" "${DEB_ROOT}/usr/share/icons/hicolor/256x256/apps/nihiperfcad.png"
  install -m 644 "${SCRIPT_DIR}/nihiperfcad.desktop" "${DEB_ROOT}/usr/share/applications/nihiperfcad.desktop"
  install -m 644 "${SCRIPT_DIR}/nihiperfcad-libeditor.desktop" "${DEB_ROOT}/usr/share/applications/nihiperfcad-libeditor.desktop"
  install -m 644 "${SCRIPT_DIR}/nihiperfcad-mime.xml" "${DEB_ROOT}/usr/share/mime/packages/nihiperfcad.xml"

  INSTALLED_KB="$(du -sk "${DEB_ROOT}/usr" | awk '{print $1}')"
  cat > "${DEB_ROOT}/DEBIAN/control" <<EOF
Package: nihiperfcad
Version: ${VERSION}
Section: electronics
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_KB}
Depends: libc6, libgtk-3-0 | libgtk-3-0t64, libx11-6, libxcb1, libxkbcommon0, libgl1
Recommends: fonts-noto-cjk
Maintainer: nihinihikun <107825036+nihinihikun@users.noreply.github.com>
Description: Universal perfboard layout, wiring, and 3D CAD editor
 NihiPerfCAD is a Rust-based KiCad-style perfboard CAD editor featuring a
 real-time 3D viewer, GLB/OBJ/STL/VRML 3D export, 1:1 scale PDF export with
 combined top & bottom views, 165 built-in standard libraries, visual component
 library editor, and a headless JSON CLI for AI automation.
EOF

  cat > "${DEB_ROOT}/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
fi
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database /usr/share/mime >/dev/null 2>&1 || true
fi
EOF
  chmod 755 "${DEB_ROOT}/DEBIAN/postinst"

  DEB_PATH="${DIST_DIR}/nihiperfcad_${VERSION}_${DEB_ARCH}.deb"
  rm -f "${DEB_PATH}"
  dpkg-deb --build --root-owner-group "${DEB_ROOT}" "${DEB_PATH}"
  echo "Created Debian package: ${DEB_PATH}"
fi
