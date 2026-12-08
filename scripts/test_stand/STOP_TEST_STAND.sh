#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

PURGE_FLAG=""
for arg in "$@"; do
  case "$arg" in
    --purge)
      PURGE_FLAG="--purge"
      ;;
    -h|--help)
      echo "Usage: bash scripts/test_stand/STOP_TEST_STAND.sh [--purge]"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      echo "Usage: bash scripts/test_stand/STOP_TEST_STAND.sh [--purge]" >&2
      exit 2
      ;;
  esac
done

STAND01_DIR="${STAND01_DIR:-$HOME/.genezis-stand01}"
STAND01_PG_CONTAINER="${STAND01_PG_CONTAINER:-genezis-stand01-pg}"
PID_FILE="$STAND01_DIR/core.pid"

if [ -f "$PID_FILE" ]; then
  CORE_PID="$(tr -d '\r\n ' < "$PID_FILE")"
  if [ -n "$CORE_PID" ] && kill -0 "$CORE_PID" 2>/dev/null; then
    echo "[STAND-01] Stopping genezis-core (PID=$CORE_PID) with SIGTERM..."
    kill -TERM "$CORE_PID" 2>/dev/null || true
    STOPPED=0
    for _ in $(seq 1 60); do
      if ! kill -0 "$CORE_PID" 2>/dev/null; then
        STOPPED=1
        break
      fi
      sleep 0.25
    done
    if [ "$STOPPED" -ne 1 ] && kill -0 "$CORE_PID" 2>/dev/null; then
      echo "[STAND-01] Core did not exit within 15s; sending SIGKILL..."
      kill -KILL "$CORE_PID" 2>/dev/null || true
    fi
  fi
  rm -f "$PID_FILE"
fi

echo "[STAND-01] Stopping PostgreSQL container ($STAND01_PG_CONTAINER)..."
if [ -n "$PURGE_FLAG" ]; then
  python3 "$REPO_ROOT/scripts/test_stand/pg_stand_ctl.py" down \
    --stand-dir "$STAND01_DIR" \
    --container-name "$STAND01_PG_CONTAINER" \
    --purge
else
  python3 "$REPO_ROOT/scripts/test_stand/pg_stand_ctl.py" down \
    --stand-dir "$STAND01_DIR" \
    --container-name "$STAND01_PG_CONTAINER"
fi

echo "[STAND-01] Stopped cleanly."
