#!/usr/bin/env bash
set -euo pipefail
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${REPO_DIR}"
VERSION="$(jq -r '.version' manifest.json)"
ARCH_RAW="$(uname -m)"
case "${ARCH_RAW}" in
  x86_64) ARCH=amd64 ;;
  aarch64|arm64) ARCH=arm64 ;;
  *) echo "unsupported arch: ${ARCH_RAW}" >&2; exit 1 ;;
esac
cargo build --locked --release -p tgen-cli -p tgen-daemon
mkdir -p dist
TGEN_VERSION="${VERSION}" TGEN_ARCH="${ARCH}" nfpm package -f packaging/nfpm.yaml -p deb -t "dist/tgen_${VERSION}_${ARCH}.deb"
TGEN_VERSION="${VERSION}" TGEN_ARCH="${ARCH}" nfpm package -f packaging/nfpm.yaml -p rpm -t "dist/tgen-${VERSION}.${ARCH}.rpm"
echo "built dist/tgen_${VERSION}_${ARCH}.deb and dist/tgen-${VERSION}.${ARCH}.rpm"
