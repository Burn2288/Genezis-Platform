#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

STAND01_PORT="${STAND01_PORT:-8080}"
STAND01_PG_PORT="${STAND01_PG_PORT:-55432}"
STAND01_DIR="${STAND01_DIR:-$HOME/.genezis-stand01}"
STAND01_CORE_BIN="${STAND01_CORE_BIN:-$REPO_ROOT/target/release/genezis-core}"
STAND01_PG_CONTAINER="${STAND01_PG_CONTAINER:-genezis-stand01-pg}"

PID_FILE="$STAND01_DIR/core.pid"
LOG_FILE="$STAND01_DIR/core.log"
RUNTIME_ENV="$STAND01_DIR/runtime/runtime.env"

if [ ! -f "$RUNTIME_ENV" ]; then
  echo "ERROR: $RUNTIME_ENV not found. Run START_TEST_STAND.sh first." >&2
  exit 1
fi

if [ ! -x "$STAND01_CORE_BIN" ]; then
  echo "ERROR: genezis-core binary not found or not executable at: $STAND01_CORE_BIN" >&2
  exit 1
fi

if [ -f "$PID_FILE" ]; then
  OLD_PID="$(tr -d '\r\n ' < "$PID_FILE")"
  if [ -n "$OLD_PID" ] && kill -0 "$OLD_PID" 2>/dev/null; then
    echo "[STAND-01] Restarting genezis-core (SIGTERM PID=$OLD_PID; PostgreSQL kept running)..."
    kill -TERM "$OLD_PID" 2>/dev/null || true
    STOPPED=0
    for _ in $(seq 1 60); do
      if ! kill -0 "$OLD_PID" 2>/dev/null; then
        STOPPED=1
        break
      fi
      sleep 0.25
    done
    if [ "$STOPPED" -ne 1 ] && kill -0 "$OLD_PID" 2>/dev/null; then
      kill -KILL "$OLD_PID" 2>/dev/null || true
    fi
  fi
  rm -f "$PID_FILE"
fi

# Idempotently ensure persistent PostgreSQL container is up and pg.env is fresh.
python3 "$REPO_ROOT/scripts/test_stand/pg_stand_ctl.py" up \
  --stand-dir "$STAND01_DIR" \
  --port "$STAND01_PG_PORT" \
  --db stand01_core \
  --container-name "$STAND01_PG_CONTAINER"

set -a
# shellcheck disable=SC1091
source "$STAND01_DIR/pg.env"
# shellcheck disable=SC1091
source "$RUNTIME_ENV"
set +a

export STAND01_CA_CERT="${STAND01_CA_CERT:-${STAND01_PG_CA_PATH:-$STAND01_DIR/tls/ca.crt}}"

echo "[STAND-01] Launching genezis-core serve (--mode all) on $STAND01_LISTEN_ADDR..."
nohup "$STAND01_CORE_BIN" serve \
  --mode all \
  --config "$STAND01_CONFIG_PATH" \
  --release "$STAND01_RELEASE_DIR" \
  --release-authorization "$STAND01_AUTH_PATH" \
  --release-trust "$STAND01_TRUST_PATH" \
  --listen "$STAND01_LISTEN_ADDR" \
  --db-ref-env STAND01_DB_DSN \
  --sslrootcert "$STAND01_CA_CERT" \
  --functional-session-adapter "$STAND01_ADAPTER_FILE" \
  --op-authority-store "$STAND01_OP_STORE_PATH" \
  --deployment-id "$STAND01_DEPLOYMENT_ID" \
  --bootstrap-secrets-dir "$STAND01_SECRETS_DIR" \
  </dev/null >>"$LOG_FILE" 2>&1 &

NEW_PID=$!
echo "$NEW_PID" > "$PID_FILE"

READY=0
for _ in $(seq 1 120); do
  if ! kill -0 "$NEW_PID" 2>/dev/null; then
    echo "ERROR: genezis-core exited prematurely during restart (see $LOG_FILE)." >&2
    rm -f "$PID_FILE"
    exit 1
  fi
  LIVE_CODE="$(curl -s -o /dev/null -w '%{http_code}' "${STAND01_BASE_URL}/health/live" || true)"
  READY_CODE="$(curl -s -o /dev/null -w '%{http_code}' "${STAND01_BASE_URL}/health/ready" || true)"
  APP_CODE="$(curl -s -o /dev/null -w '%{http_code}' "${STAND01_BASE_URL}/app/" || true)"
  if [ "$LIVE_CODE" = "200" ] && [ "$READY_CODE" = "200" ] && [ "$APP_CODE" = "200" ]; then
    READY=1
    break
  fi
  sleep 0.25
done

if [ "$READY" -ne 1 ]; then
  echo "ERROR: timed out waiting for restarted genezis-core readiness." >&2
  kill -TERM "$NEW_PID" 2>/dev/null || true
  rm -f "$PID_FILE"
  exit 1
fi

echo "[STAND-01] Restarted cleanly (PID=$NEW_PID, URL=${STAND01_BASE_URL}/app/)."
