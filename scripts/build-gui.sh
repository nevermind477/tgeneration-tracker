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

export CARGO_TARGET_DIR="${REPO_DIR}/target"
cd "${REPO_DIR}/crates/tgen-gui/src-tauri"
if [[ "${PROFILE}" == "release" ]]; then
  cargo build --locked --release
else
  cargo build --locked
fi

printf 'built %s\n' "${REPO_DIR}/target/${PROFILE}/tgen-gui"
