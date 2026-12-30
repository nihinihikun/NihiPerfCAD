#!/usr/bin/env bash
# NihiPerfCAD Universal Linux Uninstaller.
# Usage:
#   ./uninstall.sh            # Remove user-local install (~/.local)
#   sudo ./uninstall.sh --system  # Remove system-wide install (/usr/local)
set -euo pipefail

if [[ "${1:-}" == "--system" ]]; then
  PREFIX="/usr/local"
else
  PREFIX="${HOME}/.local"
fi

echo "Uninstalling NihiPerfCAD from ${PREFIX}..."
rm -f "${PREFIX}/bin/NihiPerfCAD" \
      "${PREFIX}/bin/NihiPerfCAD-LibEditor" \
      "${PREFIX}/bin/nihiperfcad-cli" \
      "${PREFIX}/share/applications/nihiperfcad.desktop" \
      "${PREFIX}/share/applications/nihiperfcad-libeditor.desktop" \
      "${PREFIX}/share/icons/hicolor/256x256/apps/nihiperfcad.png" \
      "${PREFIX}/share/mime/packages/nihiperfcad.xml"
rm -rf "${PREFIX}/share/nihiperfcad"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${PREFIX}/share/applications" >/dev/null 2>&1 || true
fi
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database "${PREFIX}/share/mime" >/dev/null 2>&1 || true
fi

echo "NihiPerfCAD has been uninstalled."
