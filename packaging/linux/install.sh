#!/usr/bin/env bash
# NihiPerfCAD Universal Linux Installer (x86_64 & ARM64).
# Usage:
#   ./install.sh                       # User-local install to ~/.local (no root required)
#   ./install.sh --prefix /path/to/dir # Install to a custom directory (no root if writable)
#   sudo ./install.sh --system         # System-wide install to /usr/local
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SYSTEM_MODE=0
CUSTOM_PREFIX=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --system)
      SYSTEM_MODE=1
      shift
      ;;
    --prefix)
      if [[ $# -lt 2 || -z "${2:-}" ]]; then
        echo "Error: --prefix requires a directory path." >&2
        exit 1
      fi
      CUSTOM_PREFIX="$2"
      shift 2
      ;;
    --prefix=*)
      CUSTOM_PREFIX="${1#--prefix=}"
      if [[ -z "${CUSTOM_PREFIX}" ]]; then
        echo "Error: --prefix requires a directory path." >&2
        exit 1
      fi
      shift
      ;;
    -h|--help)
      echo "Usage: $0 [--system | --prefix <dir>]"
      echo "  (default)          Install for current user into ~/.local"
      echo "  --prefix <dir>     Install into any custom prefix directory (<dir>/bin, <dir>/share/nihiperfcad)"
      echo "  --system           Install system-wide into /usr/local (requires sudo)"
      exit 0
      ;;
    *)
      echo "Unknown option: $1 (use --help for usage)" >&2
      exit 1
      ;;
  esac
done

if [[ -n "${CUSTOM_PREFIX}" ]]; then
  mkdir -p "${CUSTOM_PREFIX}"
  PREFIX="$(cd "${CUSTOM_PREFIX}" && pwd)"
elif [[ "${SYSTEM_MODE}" -eq 1 ]]; then
  PREFIX="/usr/local"
else
  PREFIX="${HOME}/.local"
fi

BIN_DIR="${PREFIX}/bin"
SHARE_DIR="${PREFIX}/share/nihiperfcad"

# Desktop menu entries (.desktop / icon / MIME) go under standard XDG dir when installing
# to a non-standard custom prefix so launchers can find the app immediately.
if [[ -n "${CUSTOM_PREFIX}" && "${PREFIX}" != "/usr" && "${PREFIX}" != "/usr/local" ]]; then
  DESKTOP_BASE="${XDG_DATA_HOME:-${HOME}/.local/share}"
else
  DESKTOP_BASE="${PREFIX}/share"
fi
APPS_DIR="${DESKTOP_BASE}/applications"
ICON_DIR="${DESKTOP_BASE}/icons/hicolor/256x256/apps"
MIME_DIR="${DESKTOP_BASE}/mime/packages"

echo "Installing NihiPerfCAD into ${PREFIX}..."
mkdir -p "${BIN_DIR}" "${SHARE_DIR}" "${APPS_DIR}" "${ICON_DIR}" "${MIME_DIR}"

install -m 755 "${SCRIPT_DIR}/NihiPerfCAD" "${BIN_DIR}/NihiPerfCAD"
install -m 755 "${SCRIPT_DIR}/NihiPerfCAD-LibEditor" "${BIN_DIR}/NihiPerfCAD-LibEditor"
install -m 755 "${SCRIPT_DIR}/nihiperfcad-cli" "${BIN_DIR}/nihiperfcad-cli"

# Store read-only bundled standard library under `bundled_library` so reinstalling never
# overwrites user-customized libraries in `~/.local/share/nihiperfcad/library`.
rm -rf "${SHARE_DIR}/bundled_library" "${SHARE_DIR}/docs"
cp -R "${SCRIPT_DIR}/library" "${SHARE_DIR}/bundled_library"
cp -R "${SCRIPT_DIR}/docs" "${SHARE_DIR}/docs"
cp "${SCRIPT_DIR}/LICENSE" "${SHARE_DIR}/LICENSE"
[[ -f "${SCRIPT_DIR}/THIRD_PARTY_LICENSES.md" ]] && cp "${SCRIPT_DIR}/THIRD_PARTY_LICENSES.md" "${SHARE_DIR}/THIRD_PARTY_LICENSES.md"
[[ -f "${SCRIPT_DIR}/uninstall.sh" ]] && install -m 755 "${SCRIPT_DIR}/uninstall.sh" "${SHARE_DIR}/uninstall.sh"

install -m 644 "${SCRIPT_DIR}/assets/icon.png" "${ICON_DIR}/nihiperfcad.png"

# Write .desktop entries with exact installed binary path so custom prefixes & GUI sessions
# without ~/.local/bin in PATH launch reliably.
sed "s|^Exec=NihiPerfCAD %f|Exec=\"${BIN_DIR}/NihiPerfCAD\" %f|" \
  "${SCRIPT_DIR}/nihiperfcad.desktop" > "${APPS_DIR}/nihiperfcad.desktop"
sed "s|^Exec=NihiPerfCAD-LibEditor|Exec=\"${BIN_DIR}/NihiPerfCAD-LibEditor\"|" \
  "${SCRIPT_DIR}/nihiperfcad-libeditor.desktop" > "${APPS_DIR}/nihiperfcad-libeditor.desktop"
chmod 644 "${APPS_DIR}/nihiperfcad.desktop" "${APPS_DIR}/nihiperfcad-libeditor.desktop"

install -m 644 "${SCRIPT_DIR}/nihiperfcad-mime.xml" "${MIME_DIR}/nihiperfcad.xml"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APPS_DIR}" >/dev/null 2>&1 || true
fi
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database "${DESKTOP_BASE}/mime" >/dev/null 2>&1 || true
fi

echo "NihiPerfCAD installed successfully!"
echo "  Install prefix: ${PREFIX}"
echo "  Run GUI:        ${BIN_DIR}/NihiPerfCAD"
echo "  Run LibEditor:  ${BIN_DIR}/NihiPerfCAD-LibEditor"
echo "  Run CLI:        ${BIN_DIR}/nihiperfcad-cli --help"
if [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo "Note: Add '${BIN_DIR}' to your PATH (e.g. export PATH=\"${BIN_DIR}:\$PATH\")."
fi
