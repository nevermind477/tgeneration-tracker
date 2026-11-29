#!/usr/bin/env bash
set -euo pipefail

PLUGIN_ID="community.tgeneration-tracker"
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PLUGINS_DIR="${HOME}/.config/omarchy/plugins"
TARGET_DIR="${PLUGINS_DIR}/${PLUGIN_ID}"
SECTION="right"
ASSUME_YES=0

while (( $# > 0 )); do
  case "$1" in
    --section)
      SECTION="${2:-right}"
      shift 2
      ;;
    --yes|-y)
      ASSUME_YES=1
      shift
      ;;
    -h|--help)
      cat <<USAGE
Usage: ./install.sh [--section left|centerBegin|centerEnd|tray|right] [--yes]

Validates and installs T-Generation Tracker into Omarchy Shell plugins,
then enables the bar widget in the selected bar section (default: right).
USAGE
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

command -v omarchy >/dev/null 2>&1 || { echo "omarchy CLI not found" >&2; exit 1; }
command -v python3 >/dev/null 2>&1 || { echo "python3 not found" >&2; exit 1; }

omarchy plugin validate "${REPO_DIR}"

if [[ ! -d "${REPO_DIR}/.git" ]]; then
  echo "Tip: for 'omarchy plugin add <git-url>', push this repository to GitHub."
fi

mkdir -p "${PLUGINS_DIR}"

if [[ -e "${TARGET_DIR}" || -L "${TARGET_DIR}" ]]; then
  if (( ! ASSUME_YES )); then
    read -r -p "Plugin ${PLUGIN_ID} already exists at ${TARGET_DIR}. Reinstall? [y/N] " ans
    [[ "${ans}" =~ ^[Yy]$ ]] || exit 0
  fi
  omarchy plugin disable "${PLUGIN_ID}" >/dev/null 2>&1 || true
  rm -rf "${TARGET_DIR}"
fi

# Copy plugin files via staging dir without symlinks or __pycache__
stage_dir="${PLUGINS_DIR}/.${PLUGIN_ID}.stage.$$"
rm -rf "${stage_dir}"
mkdir -p "${stage_dir}"
cp -a "${REPO_DIR}/manifest.json" "${REPO_DIR}/README.md" "${REPO_DIR}/LICENSE" "${REPO_DIR}/install.sh" "${REPO_DIR}/uninstall.sh" "${stage_dir}/"
cp -a "${REPO_DIR}/src" "${REPO_DIR}/assets" "${REPO_DIR}/docs" "${stage_dir}/"
if [[ -d "${REPO_DIR}/.git" ]]; then
  cp -a "${REPO_DIR}/.git" "${stage_dir}/.git"
fi
find "${stage_dir}" -type d -name "__pycache__" -exec rm -rf {} + 2>/dev/null || true

omarchy plugin validate "${stage_dir}"
mv "${stage_dir}" "${TARGET_DIR}"
omarchy-shell shell rescanPlugins >/dev/null 2>&1 || true

for _ in $(seq 1 30); do
  if omarchy plugin list --json | jq -e --arg id "${PLUGIN_ID}" 'any(.[]; .id == $id)' >/dev/null 2>&1; then
    break
  fi
  sleep 0.1
done

omarchy plugin enable "${PLUGIN_ID}" --section "${SECTION}"
echo "Installed and enabled ${PLUGIN_ID} in section '${SECTION}'."
