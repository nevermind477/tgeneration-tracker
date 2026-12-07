#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DATA_HOME="${XDG_DATA_HOME:-${HOME}/.local/share}"
BIN_DIR="${DATA_HOME}/tgen/bin"
CONFIG_HOME="${XDG_CONFIG_HOME:-${HOME}/.config}"
LOG_DIR="${XDG_STATE_HOME:-${HOME}/.local/state}/tgen"
LOG_FILE="${LOG_DIR}/bootstrap.log"

mkdir -p "${BIN_DIR}" "${LOG_DIR}"
chmod 700 "${BIN_DIR}" "${LOG_DIR}" 2>/dev/null || true

log() {
  printf '%s %s\n' "$(date -Is)" "$*" | tee -a "${LOG_FILE}"
}

need() {
  command -v "$1" >/dev/null 2>&1 || { log "missing dependency: $1"; exit 1; }
}

VERSION="$(jq -r '.version' "${REPO_DIR}/manifest.json" 2>/dev/null || echo "")"
if [[ -x "${BIN_DIR}/tgen" && -x "${BIN_DIR}/tgen-daemon" ]]; then
  INSTALLED="$("${BIN_DIR}/tgen" --version 2>/dev/null || true)"
  if [[ -n "${VERSION}" && "${INSTALLED}" == *"${VERSION}"* && "${TGEN_FORCE_BUILD:-0}" != "1" ]]; then
    log "already installed: ${INSTALLED}"
    exit 0
  fi
fi

if command -v cargo >/dev/null 2>&1; then
  need jq
  log "building tgen from ${REPO_DIR}"
  TARGET_DIR="$(cargo metadata --format-version 1 --no-deps --manifest-path "${REPO_DIR}/Cargo.toml" | jq -r .target_directory)"
  cargo build --locked --release -p tgen-cli -p tgen-daemon --manifest-path "${REPO_DIR}/Cargo.toml" 2>&1 | tee -a "${LOG_FILE}"
  install -m 0755 "${TARGET_DIR}/release/tgen" "${BIN_DIR}/tgen"
  install -m 0755 "${TARGET_DIR}/release/tgen-daemon" "${BIN_DIR}/tgen-daemon"
  log "installed: ${BIN_DIR}/tgen"
  log "add ${BIN_DIR} to PATH if you want the bare 'tgen' command"
  exit 0
fi

# Prebuilt fallback is intentionally disabled until signed releases exist.
log "cargo not found and no verified prebuilt release is configured"
log "install Rust (https://rustup.rs) or use an AUR/Nix/Homebrew package"
exit 1
