#!/usr/bin/env bash
set -euo pipefail

PLUGIN_ID="community.tgeneration-tracker"
PURGE_DATA=0

while (( $# > 0 )); do
  case "$1" in
    --purge-data)
      PURGE_DATA=1
      shift
      ;;
    -h|--help)
      cat <<USAGE
Usage: ./uninstall.sh [--purge-data]

Disables and removes ${PLUGIN_ID} from Omarchy Shell without damaging shell.json.
Pass --purge-data to also delete local SQLite history and settings.
USAGE
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

if command -v omarchy >/dev/null 2>&1; then
  omarchy plugin disable "${PLUGIN_ID}" >/dev/null 2>&1 || true
  if omarchy plugin list --json 2>/dev/null | jq -e --arg id "${PLUGIN_ID}" 'any(.[]; .id == $id)' >/dev/null 2>&1; then
    omarchy plugin remove "${PLUGIN_ID}" --yes || true
  fi
fi

if command -v tgen-daemon >/dev/null 2>&1; then
  tgen-daemon stop >/dev/null 2>&1 || true
elif [[ -x "${HOME}/.local/share/tgen/bin/tgen-daemon" ]]; then
  "${HOME}/.local/share/tgen/bin/tgen-daemon" stop >/dev/null 2>&1 || true
fi

rm -rf "${HOME}/.config/omarchy/plugins/${PLUGIN_ID}"
omarchy-shell shell rescanPlugins >/dev/null 2>&1 || true

if (( PURGE_DATA )); then
  rm -rf "${HOME}/.config/tgeneration-tracker" "${HOME}/.local/share/tgeneration-tracker"
  rm -rf "${HOME}/.config/tgen" "${HOME}/.local/share/tgen"
  echo "Removed plugin and local tracker data."
else
  echo "Removed plugin ${PLUGIN_ID}. Local data preserved at ~/.config/tgen and ~/.local/share/tgen."
fi
