#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

STAND01_DIR="${STAND01_DIR:-$HOME/.genezis-stand01}"
STAND01_ALLOW_RESET_ANY="${STAND01_ALLOW_RESET_ANY:-0}"

echo "[STAND-01] Stopping and purging existing stand state..."
bash "$SCRIPT_DIR/STOP_TEST_STAND.sh" --purge

if [ -z "$STAND01_DIR" ] || [ "$STAND01_DIR" = "/" ] || [ "$STAND01_DIR" = "$HOME" ]; then
  echo "ERROR: refusing unsafe STAND01_DIR removal: '$STAND01_DIR'" >&2
  exit 1
fi

BASE_NAME="$(basename "$STAND01_DIR")"
if [[ "$BASE_NAME" == *genezis-stand01* ]] || [ "$STAND01_ALLOW_RESET_ANY" = "1" ]; then
  if [ -e "$STAND01_DIR" ]; then
    echo "[STAND-01] Removing stand directory: $STAND01_DIR"
    rm -rf "$STAND01_DIR"
  fi
else
  echo "ERROR: refusing to remove '$STAND01_DIR' (basename must contain 'genezis-stand01' or set STAND01_ALLOW_RESET_ANY=1)." >&2
  exit 1
fi

echo "[STAND-01] Starting fresh test stand..."
exec bash "$SCRIPT_DIR/START_TEST_STAND.sh" "$@"
