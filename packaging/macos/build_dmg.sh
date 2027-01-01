#!/usr/bin/env bash
# Build macOS .app bundles, .dmg drag-and-drop installer, and .tar.gz archive.
# Usage:
#   ./packaging/macos/build_dmg.sh --target aarch64-apple-darwin --arch arm64
#   ./packaging/macos/build_dmg.sh --target x86_64-apple-darwin --arch x64
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

TARGET="${TARGET:-aarch64-apple-darwin}"
ARCH_LABEL="${ARCH_LABEL:-arm64}"
VERSION=""
SKIP_BUILD=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target) TARGET="$2"; shift 2 ;;
    --arch) ARCH_LABEL="$2"; shift 2 ;;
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
  rustup target add "${TARGET}" >/dev/null 2>&1 || true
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
STAGE_DIR="${DIST_DIR}/stage-macos-${ARCH_LABEL}"
rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}"

# Generate AppIcon.icns from assets/icon.png using macOS sips + iconutil
ICONSET_DIR="${STAGE_DIR}/AppIcon.iconset"
ICNS_PATH="${STAGE_DIR}/AppIcon.icns"
mkdir -p "${ICONSET_DIR}"
if command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
  for sz in 16 32 128 256 512; do
    sips -z "${sz}" "${sz}" "${REPO_ROOT}/assets/icon.png" --out "${ICONSET_DIR}/icon_${sz}x${sz}.png" >/dev/null
    sz2=$((sz * 2))
    sips -z "${sz2}" "${sz2}" "${REPO_ROOT}/assets/icon.png" --out "${ICONSET_DIR}/icon_${sz}x${sz}@2x.png" >/dev/null
  done
  iconutil -c icns "${ICONSET_DIR}" -o "${ICNS_PATH}"
fi
rm -rf "${ICONSET_DIR}"

make_plist() {
  local out_file="$1" display_name="$2" app_name="$3" exec_name="$4" bundle_id="$5"
  sed \
    -e "s|@APP_DISPLAY_NAME@|${display_name}|g" \
    -e "s|@APP_NAME@|${app_name}|g" \
    -e "s|@APP_EXECUTABLE@|${exec_name}|g" \
    -e "s|@BUNDLE_ID@|${bundle_id}|g" \
    -e "s|@APP_VERSION@|${VERSION}|g" \
    "${SCRIPT_DIR}/Info.plist.template" > "${out_file}"
}

DMG_ROOT="${STAGE_DIR}/dmg-root"
mkdir -p "${DMG_ROOT}"

# 1. NihiPerfCAD.app (bundles main binary, CLI, library/, docs/)
APP_MAIN="${DMG_ROOT}/NihiPerfCAD.app"
mkdir -p "${APP_MAIN}/Contents/MacOS" "${APP_MAIN}/Contents/Resources"
cp "${BIN_DIR}/NihiPerfCAD" "${APP_MAIN}/Contents/MacOS/NihiPerfCAD"
cp "${BIN_DIR}/nihiperfcad-cli" "${APP_MAIN}/Contents/MacOS/nihiperfcad-cli"
chmod +x "${APP_MAIN}/Contents/MacOS/NihiPerfCAD" "${APP_MAIN}/Contents/MacOS/nihiperfcad-cli"
cp -R "${REPO_ROOT}/library" "${APP_MAIN}/Contents/Resources/library"
cp -R "${REPO_ROOT}/docs" "${APP_MAIN}/Contents/Resources/docs"
cp "${REPO_ROOT}/LICENSE" "${APP_MAIN}/Contents/Resources/LICENSE"
cp "${REPO_ROOT}/THIRD_PARTY_LICENSES.md" "${APP_MAIN}/Contents/Resources/THIRD_PARTY_LICENSES.md"
[[ -f "${ICNS_PATH}" ]] && cp "${ICNS_PATH}" "${APP_MAIN}/Contents/Resources/AppIcon.icns"
make_plist "${APP_MAIN}/Contents/Info.plist" "NihiPerfCAD" "NihiPerfCAD" "NihiPerfCAD" "io.github.nihiperfcad.app"

# 2. NihiPerfCAD-LibEditor.app (sibling app bundle, shares bundled library)
APP_LIB="${DMG_ROOT}/NihiPerfCAD-LibEditor.app"
mkdir -p "${APP_LIB}/Contents/MacOS" "${APP_LIB}/Contents/Resources"
cp "${BIN_DIR}/NihiPerfCAD-LibEditor" "${APP_LIB}/Contents/MacOS/NihiPerfCAD-LibEditor"
chmod +x "${APP_LIB}/Contents/MacOS/NihiPerfCAD-LibEditor"
cp -R "${REPO_ROOT}/library" "${APP_LIB}/Contents/Resources/library"
cp "${REPO_ROOT}/LICENSE" "${APP_LIB}/Contents/Resources/LICENSE"
cp "${REPO_ROOT}/THIRD_PARTY_LICENSES.md" "${APP_LIB}/Contents/Resources/THIRD_PARTY_LICENSES.md"
[[ -f "${ICNS_PATH}" ]] && cp "${ICNS_PATH}" "${APP_LIB}/Contents/Resources/AppIcon.icns"
make_plist "${APP_LIB}/Contents/Info.plist" "NihiPerfCAD Library Editor" "NihiPerfCAD-LibEditor" "NihiPerfCAD-LibEditor" "io.github.nihiperfcad.libeditor"

# Ad-hoc sign bundles so Gatekeeper / Apple Silicon ARM64 allows execution cleanly
if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep --sign - "${APP_MAIN}" || true
  codesign --force --deep --sign - "${APP_LIB}" || true
fi

# Add Applications symlink and README for drag-and-drop DMG installer
ln -s /Applications "${DMG_ROOT}/Applications"
cp "${REPO_ROOT}/LICENSE" "${DMG_ROOT}/LICENSE.txt"
cp "${REPO_ROOT}/THIRD_PARTY_LICENSES.md" "${DMG_ROOT}/THIRD_PARTY_LICENSES.md"
cp "${REPO_ROOT}/README.md" "${DMG_ROOT}/README.md"

# 3. Create .dmg installer (retry to avoid intermittent macOS Spotlight "Resource busy" in CI)
DMG_PATH="${DIST_DIR}/NihiPerfCAD-${VERSION}-macos-${ARCH_LABEL}.dmg"
rm -f "${DMG_PATH}"
if command -v hdiutil >/dev/null 2>&1; then
  for attempt in 1 2 3; do
    if hdiutil create \
      -volname "NihiPerfCAD ${VERSION} (${ARCH_LABEL})" \
      -srcfolder "${DMG_ROOT}" \
      -ov \
      -format UDZO \
      "${DMG_PATH}"; then
      echo "Created macOS DMG installer: ${DMG_PATH}"
      break
    fi
    if [[ "${attempt}" -eq 3 ]]; then
      echo "hdiutil create failed after 3 attempts" >&2
      exit 1
    fi
    echo "hdiutil create failed (attempt ${attempt}/3), retrying in 4s..." >&2
    rm -f "${DMG_PATH}"
    sleep 4
  done
fi

# 4. Also create standalone portable tarball (.tar.gz)
TAR_STAGE="${STAGE_DIR}/NihiPerfCAD-${VERSION}-macos-${ARCH_LABEL}"
mkdir -p "${TAR_STAGE}"
cp "${BIN_DIR}/NihiPerfCAD" "${BIN_DIR}/NihiPerfCAD-LibEditor" "${BIN_DIR}/nihiperfcad-cli" "${TAR_STAGE}/"
chmod +x "${TAR_STAGE}/NihiPerfCAD" "${TAR_STAGE}/NihiPerfCAD-LibEditor" "${TAR_STAGE}/nihiperfcad-cli"
cp -R "${REPO_ROOT}/library" "${REPO_ROOT}/docs" "${TAR_STAGE}/"
cp "${REPO_ROOT}/LICENSE" "${REPO_ROOT}/THIRD_PARTY_LICENSES.md" "${REPO_ROOT}/README.md" "${REPO_ROOT}/README.en.md" "${REPO_ROOT}/README.zh-CN.md" "${TAR_STAGE}/"

TAR_PATH="${DIST_DIR}/NihiPerfCAD-${VERSION}-macos-${ARCH_LABEL}-portable.tar.gz"
rm -f "${TAR_PATH}"
tar -C "${STAGE_DIR}" -czf "${TAR_PATH}" "NihiPerfCAD-${VERSION}-macos-${ARCH_LABEL}"
echo "Created macOS portable tarball: ${TAR_PATH}"
