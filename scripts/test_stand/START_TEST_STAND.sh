#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

REBUILD=0
for arg in "$@"; do
  case "$arg" in
    --rebuild)
      REBUILD=1
      ;;
    -h|--help)
      echo "Usage: bash scripts/test_stand/START_TEST_STAND.sh [--rebuild]"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      echo "Usage: bash scripts/test_stand/START_TEST_STAND.sh [--rebuild]" >&2
      exit 2
      ;;
  esac
done

STAND01_PORT="${STAND01_PORT:-8080}"
STAND01_PG_PORT="${STAND01_PG_PORT:-55432}"
STAND01_DIR="${STAND01_DIR:-$HOME/.genezis-stand01}"
STAND01_CORE_BIN="${STAND01_CORE_BIN:-$REPO_ROOT/target/release/genezis-core}"
STAND01_PROVISION_BIN="${STAND01_PROVISION_BIN:-}"
STAND01_NODE_BIN="${STAND01_NODE_BIN:-}"
STAND01_SKIP_BUILD="${STAND01_SKIP_BUILD:-0}"
STAND01_PG_CONTAINER="${STAND01_PG_CONTAINER:-genezis-stand01-pg}"

if [ -n "$STAND01_NODE_BIN" ]; then
  if [ -d "$STAND01_NODE_BIN" ]; then
    export PATH="$STAND01_NODE_BIN:$PATH"
  elif [ -f "$STAND01_NODE_BIN" ]; then
    export PATH="$(dirname "$STAND01_NODE_BIN"):$PATH"
  fi
fi

require_cmd() {
  local cmd="$1"
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "ERROR: required command '$cmd' not found in PATH." >&2
    exit 1
  fi
}

run_cargo() {
  if command -v rustup >/dev/null 2>&1 && rustup toolchain list 2>/dev/null | grep -q '^1\.85\.0'; then
    cargo +1.85.0 "$@"
  else
    cargo "$@"
  fi
}

require_cmd docker
require_cmd python3
require_cmd curl

if [ "$STAND01_SKIP_BUILD" != "1" ] || [ "$REBUILD" -eq 1 ]; then
  require_cmd openssl
  require_cmd cargo
  require_cmd node
  require_cmd npm

  if [ ! -f "$REPO_ROOT/apps/mini-app/dist/index.html" ] || [ "$REBUILD" -eq 1 ]; then
    echo "[STAND-01] Building Mini App web bundle (apps/mini-app/dist)..."
    (
      cd "$REPO_ROOT/apps/mini-app"
      npm ci
      npm run build
    )
  fi

  if [ ! -x "$STAND01_CORE_BIN" ] || [ "$REBUILD" -eq 1 ]; then
    echo "[STAND-01] Building genezis-core (--release --locked)..."
    (
      cd "$REPO_ROOT"
      run_cargo build --release --locked --bin genezis-core
    )
  fi
fi

if [ ! -x "$STAND01_CORE_BIN" ]; then
  echo "ERROR: genezis-core binary not found or not executable at: $STAND01_CORE_BIN" >&2
  exit 1
fi

if [ ! -f "$REPO_ROOT/apps/mini-app/dist/index.html" ]; then
  echo "ERROR: compiled Mini App bundle missing at apps/mini-app/dist/index.html" >&2
  exit 1
fi

mkdir -p "$STAND01_DIR"
chmod 700 "$STAND01_DIR"

echo "[STAND-01] Starting persistent TLS PostgreSQL container ($STAND01_PG_CONTAINER on 127.0.0.1:$STAND01_PG_PORT)..."
python3 "$REPO_ROOT/scripts/test_stand/pg_stand_ctl.py" up \
  --stand-dir "$STAND01_DIR" \
  --port "$STAND01_PG_PORT" \
  --db stand01_core \
  --container-name "$STAND01_PG_CONTAINER"

if [ ! -f "$STAND01_DIR/pg.env" ]; then
  echo "ERROR: expected $STAND01_DIR/pg.env after pg_stand_ctl.py up" >&2
  exit 1
fi

set -a
# shellcheck disable=SC1091
source "$STAND01_DIR/pg.env"
set +a

export STAND01_PG_HOST="${STAND01_PG_HOST:-127.0.0.1}"
export STAND01_PG_PORT="${STAND01_PG_PORT:-$STAND01_PG_PORT}"
export STAND01_PG_DB="${STAND01_PG_DB:-stand01_core}"
export STAND01_PG_USER="${STAND01_PG_USER:-postgres}"
export STAND01_CA_CERT="${STAND01_CA_CERT:-${STAND01_PG_CA_PATH:-$STAND01_DIR/tls/ca.crt}}"
if [ -z "${STAND01_PG_PASSWORD:-}" ] && [ -f "$STAND01_DIR/pg_pass.txt" ]; then
  export STAND01_PG_PASSWORD="$(tr -d '\r\n' < "$STAND01_DIR/pg_pass.txt")"
fi

RUNTIME_DIR="$STAND01_DIR/runtime"
mkdir -p "$RUNTIME_DIR"
chmod 700 "$RUNTIME_DIR"

if [ ! -f "$RUNTIME_DIR/runtime.env" ] || [ "$REBUILD" -eq 1 ]; then
  echo "[STAND-01] Provisioning signed release bundle, config, and PostgreSQL schema..."
  export STAND01_CORE_BIN
  export STAND01_REPO_ROOT="$REPO_ROOT"
  export STAND01_WORK_DIR="$RUNTIME_DIR"
  export STAND01_LISTEN_PORT="$STAND01_PORT"
  export STAND01_SCHEMA_10="$REPO_ROOT/docs/development/DEV-10/migrations/001_isolated_identity_session.sql"
  export STAND01_SCHEMA_11="$REPO_ROOT/docs/development/DEV-11/migrations/001_isolated_mfa.sql"

  if [ -n "$STAND01_PROVISION_BIN" ] && [ -x "$STAND01_PROVISION_BIN" ]; then
    "$STAND01_PROVISION_BIN" --exact provision_stand01_bundle --nocapture
  else
    (
      cd "$REPO_ROOT"
      run_cargo test --release --locked -p genezis-runtime --test stand01_provision \
        --features dev07-isolated-harness -- --exact provision_stand01_bundle --nocapture
    )
  fi
fi

if [ ! -f "$RUNTIME_DIR/runtime.env" ]; then
  echo "ERROR: provisioning did not generate $RUNTIME_DIR/runtime.env" >&2
  exit 1
fi

set -a
# shellcheck disable=SC1091
source "$RUNTIME_DIR/runtime.env"
set +a

PID_FILE="$STAND01_DIR/core.pid"
LOG_FILE="$STAND01_DIR/core.log"
SEED_MARKER="$STAND01_DIR/demo_seeded.marker"

if [ -f "$PID_FILE" ]; then
  EXISTING_PID="$(tr -d '\r\n ' < "$PID_FILE")"
  if [ -n "$EXISTING_PID" ] && kill -0 "$EXISTING_PID" 2>/dev/null; then
    if [ ! -f "$SEED_MARKER" ]; then
      python3 "$REPO_ROOT/scripts/test_stand/seed_demo_data.py" \
        --base-url "$STAND01_BASE_URL" \
        --marker "$SEED_MARKER"
    fi
    echo "[STAND-01] Already running (PID=$EXISTING_PID)"
    echo "[STAND-01] URL: ${STAND01_BASE_URL}/app/"
    exit 0
  fi
  rm -f "$PID_FILE"
fi

echo "[STAND-01] Starting genezis-core serve (--mode all) on $STAND01_LISTEN_ADDR..."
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
  </dev/null >"$LOG_FILE" 2>&1 &

CORE_PID=$!
echo "$CORE_PID" > "$PID_FILE"

READY=0
for _ in $(seq 1 120); do
  if ! kill -0 "$CORE_PID" 2>/dev/null; then
    echo "ERROR: genezis-core exited prematurely during startup (see $LOG_FILE)." >&2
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
  echo "ERROR: timed out waiting for /health/live, /health/ready, and /app/ HTTP 200." >&2
  kill -TERM "$CORE_PID" 2>/dev/null || true
  rm -f "$PID_FILE"
  exit 1
fi

if [ ! -f "$SEED_MARKER" ]; then
  echo "[STAND-01] Seeding synthetic demo data via HTTP session contracts..."
  python3 "$REPO_ROOT/scripts/test_stand/seed_demo_data.py" \
    --base-url "$STAND01_BASE_URL" \
    --marker "$SEED_MARKER"
fi

echo "================================================================"
echo "GENEZIS-Platform STAND-01 (FUNCTIONAL_TEST) IS RUNNING"
echo "  Entry URL:    ${STAND01_BASE_URL}/app/"
echo "  Core PID:     ${CORE_PID}"
echo "  PG Container: ${STAND01_PG_CONTAINER} (127.0.0.1:${STAND01_PG_PORT})"
echo "  Stand Dir:    ${STAND01_DIR}"
echo "  Roles:        owner, owner_with_diag, admin, moderator, member,"
echo "                applicant, applicant_2, foreign_owner, bootstrap_owner,"
echo "                invitee, approver, analytics_only_admin, privacy_agent"
echo "  Boundaries:   FUNCTIONAL_TEST | OBSERVED_ONLY | production_ready=false"
echo "                TELEGRAM_LIVE_GUI_NOT_RUN=true | FC-PLAN-PAYMENTS=PROPOSED"
echo "  Commands:"
echo "    Restart: bash scripts/test_stand/RESTART_TEST_STAND.sh"
echo "    Reset:   bash scripts/test_stand/RESET_TEST_STAND.sh"
echo "    Stop:    bash scripts/test_stand/STOP_TEST_STAND.sh"
echo "================================================================"
