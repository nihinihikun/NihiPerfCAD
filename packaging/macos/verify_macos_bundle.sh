#!/usr/bin/env bash
# Automated macOS real-machine bundle verification script (for GitHub Actions macos-latest).
# Verifies .app signing, Info.plist, Finder-like `cwd = /` + `-psn_` launch for NihiPerfCAD.app,
# NihiPerfCAD-LibEditor.app, nihiperfcad-cli, read-only mounted .dmg launch, and portable .tar.gz
# launch from $HOME (which contains ~/Library).
set -euo pipefail

ARCH_LABEL="${1:-arm64}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIST_DIR="${REPO_ROOT}/dist"
STAGE_DIR="${DIST_DIR}/stage-macos-${ARCH_LABEL}"
DMG_ROOT="${STAGE_DIR}/dmg-root"
APP_MAIN="${DMG_ROOT}/NihiPerfCAD.app"
APP_LIB="${DMG_ROOT}/NihiPerfCAD-LibEditor.app"
USER_DATA="${HOME}/Library/Application Support/NihiPerfCAD"

MOUNT_POINT=""
TMP_PORTABLE=""
cleanup() {
  if [[ -n "${MOUNT_POINT}" && -d "${MOUNT_POINT}" ]]; then
    hdiutil detach "${MOUNT_POINT}" -force >/dev/null 2>&1 || true
  fi
  if [[ -n "${TMP_PORTABLE}" && -d "${TMP_PORTABLE}" ]]; then
    rm -rf "${TMP_PORTABLE}"
  fi
}
trap cleanup EXIT

echo "=== 1. Validate Info.plist & ad-hoc codesign ==="
plutil -lint "${APP_MAIN}/Contents/Info.plist"
plutil -lint "${APP_LIB}/Contents/Info.plist"
codesign --verify --deep --strict --verbose=2 "${APP_MAIN}"
codesign --verify --deep --strict --verbose=2 "${APP_LIB}"

echo "=== 2. Simulate Finder launch of NihiPerfCAD.app (cwd=/, -psn_0_52828, fresh HOME) ==="
rm -rf "${USER_DATA}"
MAIN_JSON="$(cd / && "${APP_MAIN}/Contents/MacOS/NihiPerfCAD" -psn_0_52828 --self-test-startup)"
echo "${MAIN_JSON}"
JSON_DATA="${MAIN_JSON}" python3 - "${USER_DATA}" <<'PY'
import json, os, sys
expected_root = os.path.realpath(sys.argv[1])
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True, rep
assert os.path.realpath(rep["root_dir"]) == expected_root, (rep["root_dir"], expected_root)
assert rep["created_directry"] is True, rep
assert rep["setting_file_exists"] is True, rep
assert rep["boards_count"] >= 18, rep
assert rep["components_count"] >= 147, rep
assert rep["library_issues"] == 0, rep
assert len(rep["fonts_found"]) >= 1, f"No macOS system fonts found: {rep}"
print("NihiPerfCAD.app startup self-test PASSED:", rep["boards_count"], "boards,", rep["components_count"], "components, fonts:", rep["fonts_found"])
PY

echo "=== 3. Simulate Finder launch of NihiPerfCAD-LibEditor.app (cwd=/, -psn_0_99999) ==="
LIB_JSON="$(cd / && "${APP_LIB}/Contents/MacOS/NihiPerfCAD-LibEditor" -psn_0_99999 --self-test-startup)"
echo "${LIB_JSON}"
JSON_DATA="${LIB_JSON}" python3 - "${USER_DATA}" <<'PY'
import json, os, sys
expected_root = os.path.realpath(sys.argv[1])
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True, rep
assert os.path.realpath(rep["root_dir"]) == expected_root, (rep["root_dir"], expected_root)
assert rep["created_directry"] is False, "Second launch should reuse existing directry.txt"
assert rep["boards_count"] >= 18 and rep["components_count"] >= 147, rep
print("NihiPerfCAD-LibEditor.app startup self-test PASSED!")
PY

echo "=== 4. Simulate nihiperfcad-cli inside NihiPerfCAD.app (cwd=/) ==="
CLI_JSON="$(cd / && "${APP_MAIN}/Contents/MacOS/nihiperfcad-cli" list-boards)"
JSON_DATA="${CLI_JSON}" python3 - <<'PY'
import json, os
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True, rep
assert len(rep["data"]["boards"]) >= 18, rep
print("nihiperfcad-cli list-boards from cwd=/ PASSED:", len(rep["data"]["boards"]), "boards")
PY

echo "=== 5. Mount real read-only .dmg and launch directly from cwd=/ ==="
DMG_FILES=("${DIST_DIR}"/NihiPerfCAD-*-macos-"${ARCH_LABEL}".dmg)
DMG_FILE="${DMG_FILES[0]}"
test -f "${DMG_FILE}"
MOUNT_POINT="$(mktemp -d /tmp/nihiperfcad_dmg_mnt.XXXXXX)"
for attempt in 1 2 3; do
  if hdiutil attach "${DMG_FILE}" -nobrowse -readonly -mountpoint "${MOUNT_POINT}" >/dev/null; then
    break
  fi
  if [[ "${attempt}" -eq 3 ]]; then
    echo "hdiutil attach failed after 3 attempts" >&2
    exit 1
  fi
  echo "hdiutil attach failed (attempt ${attempt}/3), retrying in 3s..." >&2
  sleep 3
done
rm -rf "${USER_DATA}"
DMG_JSON="$(cd / && "${MOUNT_POINT}/NihiPerfCAD.app/Contents/MacOS/NihiPerfCAD" -psn_0_11111 --self-test-startup)"
echo "${DMG_JSON}"
JSON_DATA="${DMG_JSON}" python3 - "${USER_DATA}" <<'PY'
import json, os, sys
expected_root = os.path.realpath(sys.argv[1])
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True and os.path.realpath(rep["root_dir"]) == expected_root, rep
assert rep["boards_count"] >= 18 and rep["components_count"] >= 147, rep
print("Direct launch from read-only mounted .dmg PASSED!")
PY

echo "=== 6. Extract portable .tar.gz and launch from HOME (which contains ~/Library) ==="
TAR_FILES=("${DIST_DIR}"/NihiPerfCAD-*-macos-"${ARCH_LABEL}"-portable.tar.gz)
TAR_FILE="${TAR_FILES[0]}"
test -f "${TAR_FILE}"
TMP_PORTABLE="$(mktemp -d /tmp/nihiperfcad_portable.XXXXXX)"
tar -xzf "${TAR_FILE}" -C "${TMP_PORTABLE}"
PORT_DIR="$(find "${TMP_PORTABLE}" -maxdepth 1 -mindepth 1 -type d | head -n 1)"
PORT_JSON="$(cd "${HOME}" && "${PORT_DIR}/NihiPerfCAD" --self-test-startup)"
echo "${PORT_JSON}"
JSON_DATA="${PORT_JSON}" python3 - "${PORT_DIR}" <<'PY'
import json, os, sys
expected_root = os.path.realpath(sys.argv[1])
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True and os.path.realpath(rep["root_dir"]) == expected_root, (rep["root_dir"], expected_root)
assert not os.path.exists(os.path.expanduser("~/directry.txt")), "Must not pollute ~/directry.txt via ~/Library!"
print("Portable .tar.gz launch from HOME (with ~/Library present) PASSED!")
PY

echo "=== ALL 6 macOS REAL-MACHINE VERIFICATION CHECKS PASSED! ==="
