#!/usr/bin/env bash
# NihiPerfCAD Universal Linux Uninstaller.
# Usage:
#   ./uninstall.sh                       # Remove user-local install (~/.local)
#   ./uninstall.sh --prefix /path/to/dir # Remove install from custom prefix
#   sudo ./uninstall.sh --system         # Remove system-wide install (/usr/local)
#   (Add --purge to also remove user data such as directry.txt, setting.txt, and user library/)
set -euo pipefail

SYSTEM_MODE=0
CUSTOM_PREFIX=""
PURGE=0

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
      shift
      ;;
    --purge)
      PURGE=1
      shift
      ;;
    -h|--help)
      echo "Usage: $0 [--system | --prefix <dir>] [--purge]"
      exit 0
      ;;
    *)
      echo "Unknown option: $1 (use --help for usage)" >&2
      exit 1
      ;;
  esac
done

if [[ -n "${CUSTOM_PREFIX}" ]]; then
  if [[ -d "${CUSTOM_PREFIX}" ]]; then
    PREFIX="$(cd "${CUSTOM_PREFIX}" && pwd)"
  else
    PREFIX="${CUSTOM_PREFIX}"
  fi
elif [[ "${SYSTEM_MODE}" -eq 1 ]]; then
  PREFIX="/usr/local"
else
  PREFIX="${HOME}/.local"
fi

if [[ -n "${CUSTOM_PREFIX}" && "${PREFIX}" != "/usr" && "${PREFIX}" != "/usr/local" ]]; then
  DESKTOP_BASE="${XDG_DATA_HOME:-${HOME}/.local/share}"
else
  DESKTOP_BASE="${PREFIX}/share"
fi

echo "Uninstalling NihiPerfCAD from ${PREFIX}..."
rm -f "${PREFIX}/bin/NihiPerfCAD" \
      "${PREFIX}/bin/NihiPerfCAD-LibEditor" \
      "${PREFIX}/bin/nihiperfcad-cli" \
      "${DESKTOP_BASE}/applications/nihiperfcad.desktop" \
      "${DESKTOP_BASE}/applications/nihiperfcad-libeditor.desktop" \
      "${DESKTOP_BASE}/icons/hicolor/256x256/apps/nihiperfcad.png" \
      "${DESKTOP_BASE}/mime/packages/nihiperfcad.xml"

# Remove installed read-only bundle assets without deleting user settings/custom libraries unless --purge is passed
rm -rf "${PREFIX}/share/nihiperfcad/bundled_library" \
       "${PREFIX}/share/nihiperfcad/docs" \
       "${PREFIX}/share/nihiperfcad/LICENSE" \
       "${PREFIX}/share/nihiperfcad/THIRD_PARTY_LICENSES.md" \
       "${PREFIX}/share/nihiperfcad/uninstall.sh"
if [[ "${PURGE}" -eq 1 ]]; then
  rm -rf "${PREFIX}/share/nihiperfcad"
  USER_DATA="${XDG_DATA_HOME:-${HOME}/.local/share}/nihiperfcad"
  rm -rf "${USER_DATA}"
else
  rmdir "${PREFIX}/share/nihiperfcad" 2>/dev/null || true
fi

if command -v update-desktop-database >/dev/null 2>&1 && [[ -d "${DESKTOP_BASE}/applications" ]]; then
  update-desktop-database "${DESKTOP_BASE}/applications" >/dev/null 2>&1 || true
fi
if command -v update-mime-database >/dev/null 2>&1 && [[ -d "${DESKTOP_BASE}/mime" ]]; then
  update-mime-database "${DESKTOP_BASE}/mime" >/dev/null 2>&1 || true
fi

echo "NihiPerfCAD has been uninstalled."
if [[ "${PURGE}" -eq 0 ]]; then
  echo "Note: User settings and custom libraries under ${XDG_DATA_HOME:-${HOME}/.local/share}/nihiperfcad were preserved (use --purge to remove them)."
fi
