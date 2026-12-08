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

VERSION="$(jq -r '.version' "${REPO_DIR}/manifest.json" 2>/dev/null || sed -n 's/.*"version": "\([^"]*\)".*/\1/p' "${REPO_DIR}/manifest.json" | head -1)"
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

install_prebuilt() {
  need curl
  need tar
  local os arch target tag base tmp checksum archive extracted
  os="$(uname -s)"
  arch="$(uname -m)"
  case "${os}-${arch}" in
    Linux-x86_64) target="x86_64-unknown-linux-gnu" ;;
    Linux-aarch64|Linux-arm64) target="aarch64-unknown-linux-gnu" ;;
    Darwin-x86_64) target="x86_64-apple-darwin" ;;
    Darwin-arm64) target="aarch64-apple-darwin" ;;
    *) log "unsupported platform: ${os}-${arch}"; return 1 ;;
  esac
  [[ -n "${VERSION}" ]] || { log "cannot read version from manifest.json"; return 1; }
  tag="v${VERSION}"
  base="https://github.com/nevermind477/tgeneration-tracker/releases/download/${tag}"
  tmp="$(mktemp -d)"
  trap 'rm -rf "${tmp}"' RETURN
  mkdir -p "${tmp}/extract"

  for package in tgen-cli tgen-daemon; do
    archive="${package}-${target}.tar.xz"
    checksum="${archive}.sha256"
    log "downloading ${base}/${archive}"
    curl -fsSL "${base}/${archive}" -o "${tmp}/${archive}"
    curl -fsSL "${base}/${checksum}" -o "${tmp}/${checksum}"
    local expected actual
    expected="$(awk '{print $1}' "${tmp}/${checksum}" | head -1)"
    if command -v sha256sum >/dev/null 2>&1; then
      actual="$(sha256sum "${tmp}/${archive}" | awk '{print $1}')"
    else
      actual="$(shasum -a 256 "${tmp}/${archive}" | awk '{print $1}')"
    fi
    if [[ -z "${expected}" || "${expected}" != "${actual}" ]]; then
      log "sha256 mismatch for ${archive}"
      return 1
    fi
    tar -xJf "${tmp}/${archive}" -C "${tmp}/extract"
  done

  local tgen_bin daemon_bin
  tgen_bin="$(find "${tmp}/extract" -type f -name tgen -perm -u+x | head -1)"
  daemon_bin="$(find "${tmp}/extract" -type f -name tgen-daemon -perm -u+x | head -1)"
  [[ -n "${tgen_bin}" && -n "${daemon_bin}" ]] || { log "binaries not found in archive"; return 1; }
  install -m 0755 "${tgen_bin}" "${BIN_DIR}/tgen"
  install -m 0755 "${daemon_bin}" "${BIN_DIR}/tgen-daemon"
  log "installed prebuilt: ${BIN_DIR}/tgen"
  return 0
}

if install_prebuilt; then
  log "add ${BIN_DIR} to PATH if you want the bare 'tgen' command"
  exit 0
fi

log "cargo not found and prebuilt install failed"
log "install Rust (https://rustup.rs) or use an AUR/Nix/Homebrew package"
exit 1
