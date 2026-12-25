#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE="debug"
if [[ $# -gt 0 && "$1" == "--release" ]]; then
  PROFILE="release"
  shift
fi

UI_DIR="${REPO_DIR}/crates/tgen-gui/ui"
if [[ ! -d "${UI_DIR}/node_modules" ]]; then
  (cd "${UI_DIR}" && npm ci)
fi
(cd "${UI_DIR}" && npm run build)

if [[ "${PROFILE}" == "release" ]]; then
  cargo build --locked --release -p tgen-cli -p tgen-daemon
  TARGET="$(rustc -vV | sed -n 's/^host: //p')"
  EXT=""
  if [[ "${OS:-}" == "Windows_NT" ]]; then EXT=".exe"; fi
  cp "${REPO_DIR}/target/release/tgen${EXT}" "${REPO_DIR}/target/release/tgen-${TARGET}${EXT}"
  cp "${REPO_DIR}/target/release/tgen-daemon${EXT}" "${REPO_DIR}/target/release/tgen-daemon-${TARGET}${EXT}"
  cargo build --locked --release -p tgen-gui
else
  TARGET="$(rustc -vV | sed -n 's/^host: //p')"
  EXT=""
  if [[ "${OS:-}" == "Windows_NT" ]]; then EXT=".exe"; fi
  cargo build --locked -p tgen-cli -p tgen-daemon
  cp "${REPO_DIR}/target/debug/tgen${EXT}" "${REPO_DIR}/target/debug/tgen-${TARGET}${EXT}"
  cp "${REPO_DIR}/target/debug/tgen-daemon${EXT}" "${REPO_DIR}/target/debug/tgen-daemon-${TARGET}${EXT}"
  cargo build --locked -p tgen-gui
fi

printf 'built %s\n' "${REPO_DIR}/target/${PROFILE}/tgen-gui"
