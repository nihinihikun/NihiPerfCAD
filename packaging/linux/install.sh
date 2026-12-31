#!/usr/bin/env bash
# NihiPerfCAD Universal Linux Installer (x86_64 & ARM64).
# Usage:
#   ./install.sh            # User-local install to ~/.local (no root required)
#   sudo ./install.sh --system  # System-wide install to /usr/local
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SYSTEM_MODE=0
if [[ "${1:-}" == "--system" ]]; then
  SYSTEM_MODE=1
fi

if [[ "${SYSTEM_MODE}" -eq 1 ]]; then
  PREFIX="/usr/local"
  BIN_DIR="${PREFIX}/bin"
  SHARE_DIR="${PREFIX}/share/nihiperfcad"
  APPS_DIR="${PREFIX}/share/applications"
  ICON_DIR="${PREFIX}/share/icons/hicolor/256x256/apps"
  MIME_DIR="${PREFIX}/share/mime/packages"
else
  PREFIX="${HOME}/.local"
  BIN_DIR="${PREFIX}/bin"
  SHARE_DIR="${PREFIX}/share/nihiperfcad"
  APPS_DIR="${PREFIX}/share/applications"
  ICON_DIR="${PREFIX}/share/icons/hicolor/256x256/apps"
  MIME_DIR="${PREFIX}/share/mime/packages"
fi

echo "Installing NihiPerfCAD into ${PREFIX}..."
mkdir -p "${BIN_DIR}" "${SHARE_DIR}" "${APPS_DIR}" "${ICON_DIR}" "${MIME_DIR}"

install -m 755 "${SCRIPT_DIR}/NihiPerfCAD" "${BIN_DIR}/NihiPerfCAD"
install -m 755 "${SCRIPT_DIR}/NihiPerfCAD-LibEditor" "${BIN_DIR}/NihiPerfCAD-LibEditor"
install -m 755 "${SCRIPT_DIR}/nihiperfcad-cli" "${BIN_DIR}/nihiperfcad-cli"

rm -rf "${SHARE_DIR}/library" "${SHARE_DIR}/docs"
cp -R "${SCRIPT_DIR}/library" "${SHARE_DIR}/library"
cp -R "${SCRIPT_DIR}/docs" "${SHARE_DIR}/docs"
cp "${SCRIPT_DIR}/LICENSE" "${SHARE_DIR}/LICENSE"
[[ -f "${SCRIPT_DIR}/THIRD_PARTY_LICENSES.md" ]] && cp "${SCRIPT_DIR}/THIRD_PARTY_LICENSES.md" "${SHARE_DIR}/THIRD_PARTY_LICENSES.md"
[[ -f "${SCRIPT_DIR}/uninstall.sh" ]] && install -m 755 "${SCRIPT_DIR}/uninstall.sh" "${SHARE_DIR}/uninstall.sh"

install -m 644 "${SCRIPT_DIR}/assets/icon.png" "${ICON_DIR}/nihiperfcad.png"
install -m 644 "${SCRIPT_DIR}/nihiperfcad.desktop" "${APPS_DIR}/nihiperfcad.desktop"
install -m 644 "${SCRIPT_DIR}/nihiperfcad-libeditor.desktop" "${APPS_DIR}/nihiperfcad-libeditor.desktop"
install -m 644 "${SCRIPT_DIR}/nihiperfcad-mime.xml" "${MIME_DIR}/nihiperfcad.xml"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APPS_DIR}" >/dev/null 2>&1 || true
fi
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database "${PREFIX}/share/mime" >/dev/null 2>&1 || true
fi

echo "NihiPerfCAD installed successfully!"
echo "  Run GUI:       ${BIN_DIR}/NihiPerfCAD"
echo "  Run LibEditor: ${BIN_DIR}/NihiPerfCAD-LibEditor"
echo "  Run CLI:       ${BIN_DIR}/nihiperfcad-cli --help"
if [[ "${SYSTEM_MODE}" -eq 0 && ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo "Note: Add '${BIN_DIR}' to your PATH (e.g. export PATH=\"\$HOME/.local/bin:\$PATH\")."
fi
