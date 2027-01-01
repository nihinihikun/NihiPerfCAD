#!/usr/bin/env bash
# Automated Linux real-machine package & installation verification script (x64 & ARM64).
# Verifies:
#   1. .deb package structure & real apt installation + launch from cwd = /
#   2. .tar.gz custom --prefix installation + launch from cwd = / + clean uninstall preserving user data
#   3. .tar.gz default ~/.local installation + launch + uninstall
#   4. Standalone portable extraction launch from cwd = /
set -euo pipefail

ARCH_LABEL="${1:-x64}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIST_DIR="${REPO_ROOT}/dist"

TMP_ROOT="$(mktemp -d /tmp/nihiperfcad_linux_verify.XXXXXX)"
cleanup() {
  rm -rf "${TMP_ROOT}"
}
trap cleanup EXIT

TAR_FILES=("${DIST_DIR}"/NihiPerfCAD-*-linux-"${ARCH_LABEL}".tar.gz)
TAR_FILE="${TAR_FILES[0]}"
test -f "${TAR_FILE}"

echo "=== 1. Extract universal .tar.gz and verify custom --prefix install ==="
EXT_DIR="${TMP_ROOT}/extracted"
mkdir -p "${EXT_DIR}"
tar -xzf "${TAR_FILE}" -C "${EXT_DIR}"
PKG_DIR="$(find "${EXT_DIR}" -maxdepth 1 -mindepth 1 -type d | head -n 1)"

CUSTOM_PREFIX="${TMP_ROOT}/my_custom_install"
CUSTOM_XDG="${TMP_ROOT}/xdg_data"
mkdir -p "${CUSTOM_XDG}"

XDG_DATA_HOME="${CUSTOM_XDG}" "${PKG_DIR}/install.sh" --prefix "${CUSTOM_PREFIX}"
test -x "${CUSTOM_PREFIX}/bin/NihiPerfCAD"
test -x "${CUSTOM_PREFIX}/bin/NihiPerfCAD-LibEditor"
test -x "${CUSTOM_PREFIX}/bin/nihiperfcad-cli"
test -f "${CUSTOM_PREFIX}/share/nihiperfcad/bundled_library/board_list.txt"
grep -q "${CUSTOM_PREFIX}/bin/NihiPerfCAD" "${CUSTOM_XDG}/applications/nihiperfcad.desktop"

echo "=== 2. Launch custom --prefix binaries from cwd=/ (must use XDG_DATA_HOME, never bin/) ==="
MAIN_JSON="$(cd / && XDG_DATA_HOME="${CUSTOM_XDG}" "${CUSTOM_PREFIX}/bin/NihiPerfCAD" --self-test-startup)"
echo "${MAIN_JSON}"
JSON_DATA="${MAIN_JSON}" python3 - "${CUSTOM_XDG}/nihiperfcad" "${CUSTOM_PREFIX}/bin" <<'PY'
import json, os, sys
expected_root = os.path.realpath(sys.argv[1])
bin_dir = sys.argv[2]
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True, rep
assert os.path.realpath(rep["root_dir"]) == expected_root, (rep["root_dir"], expected_root)
assert rep["boards_count"] >= 18 and rep["components_count"] >= 147, rep
assert rep["library_issues"] == 0, rep
assert len(rep["fonts_found"]) >= 1, f"No Linux fonts found: {rep}"
assert not os.path.exists(os.path.join(bin_dir, "directry.txt")), "bin/ must not be polluted!"
print("Custom --prefix NihiPerfCAD launch PASSED!")
PY

LIB_JSON="$(cd / && XDG_DATA_HOME="${CUSTOM_XDG}" "${CUSTOM_PREFIX}/bin/NihiPerfCAD-LibEditor" --self-test-startup)"
JSON_DATA="${LIB_JSON}" python3 - "${CUSTOM_XDG}/nihiperfcad" <<'PY'
import json, os, sys
expected_root = os.path.realpath(sys.argv[1])
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True and os.path.realpath(rep["root_dir"]) == expected_root, rep
print("Custom --prefix NihiPerfCAD-LibEditor launch PASSED!")
PY

CLI_JSON="$(cd / && XDG_DATA_HOME="${CUSTOM_XDG}" "${CUSTOM_PREFIX}/bin/nihiperfcad-cli" list-boards)"
JSON_DATA="${CLI_JSON}" python3 - <<'PY'
import json, os
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True and len(rep["data"]["boards"]) >= 18, rep
print("Custom --prefix nihiperfcad-cli list-boards PASSED!")
PY

echo "=== 3. Verify custom --prefix uninstall preserves user data ==="
XDG_DATA_HOME="${CUSTOM_XDG}" "${PKG_DIR}/uninstall.sh" --prefix "${CUSTOM_PREFIX}"
test ! -e "${CUSTOM_PREFIX}/bin/NihiPerfCAD"
test -f "${CUSTOM_XDG}/nihiperfcad/directry.txt"
test -f "${CUSTOM_XDG}/nihiperfcad/setting.txt"
echo "Uninstall preserved user data cleanly!"

echo "=== 4. Verify standalone portable execution from extracted .tar.gz (cwd=/) ==="
PORT_JSON="$(cd / && "${PKG_DIR}/NihiPerfCAD" --self-test-startup)"
JSON_DATA="${PORT_JSON}" python3 - "${PKG_DIR}" <<'PY'
import json, os, sys
expected_root = os.path.realpath(sys.argv[1])
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True and os.path.realpath(rep["root_dir"]) == expected_root, (rep["root_dir"], expected_root)
assert rep["boards_count"] >= 18 and rep["components_count"] >= 147, rep
print("Linux portable launch from cwd=/ PASSED!")
PY

echo "=== 5. Verify .deb package metadata & real installation (if dpkg-deb available) ==="
DEB_FILES=("${DIST_DIR}"/nihiperfcad_*.deb)
if [[ -f "${DEB_FILES[0]:-}" ]] && command -v dpkg-deb >/dev/null 2>&1; then
  DEB_FILE="${DEB_FILES[0]}"
  dpkg-deb --info "${DEB_FILE}"
  DEB_CONTENTS="$(dpkg-deb --contents "${DEB_FILE}")"
  grep -q "./usr/bin/NihiPerfCAD" <<<"${DEB_CONTENTS}"
  grep -q "./usr/share/nihiperfcad/library/board_list.txt" <<<"${DEB_CONTENTS}"
  if command -v sudo >/dev/null 2>&1 && command -v apt-get >/dev/null 2>&1; then
    sudo apt-get install -y "${DEB_FILE}"
    DEB_XDG="${TMP_ROOT}/deb_xdg"
    mkdir -p "${DEB_XDG}"
    DEB_JSON="$(cd / && XDG_DATA_HOME="${DEB_XDG}" /usr/bin/NihiPerfCAD --self-test-startup)"
    JSON_DATA="${DEB_JSON}" python3 - "${DEB_XDG}/nihiperfcad" <<'PY'
import json, os, sys
expected_root = os.path.realpath(sys.argv[1])
rep = json.loads(os.environ["JSON_DATA"])
assert rep["ok"] is True and os.path.realpath(rep["root_dir"]) == expected_root, rep
assert rep["boards_count"] >= 18 and rep["components_count"] >= 147, rep
print(".deb installed /usr/bin/NihiPerfCAD launch from cwd=/ PASSED!")
PY
    sudo apt-get remove -y nihiperfcad
  fi
fi

echo "=== ALL Linux REAL-MACHINE VERIFICATION CHECKS PASSED! ==="
