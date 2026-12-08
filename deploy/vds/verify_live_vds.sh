#!/usr/bin/env bash
set -euo pipefail

# Strictly read-only live VDS verification for GENEZIS-Platform pilot deployment.
# Checks clock sync, secret custody (UID 10001 / 0700 / 0600), systemd isolation,
# Docker Postgres health, loopback endpoints, public HTTPS endpoints, fail-closed
# /v2/testing/* -> 404, and protected-service coexistence.
# NEVER prints secret contents and makes ZERO state mutations.

readonly SERVICE_UID="10001"
readonly SERVICE_GID="10001"
readonly SECRETS_DIR="/var/lib/genezis-platform/secrets"
readonly PUBLIC_ORIGIN="${GENEZIS_PUBLIC_ORIGIN:-https://genezis.jcmir.ru}"
readonly LOCAL_ORIGIN="http://127.0.0.1:18080"
readonly SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

failures=0

pass() {
  printf 'PASS: %s\n' "$*"
}

warn() {
  printf 'WARN: %s\n' "$*"
}

fail_check() {
  printf 'FAIL: %s\n' "$*" >&2
  failures=$((failures + 1))
}

# 1. Clock synchronization check.
if command -v timedatectl >/dev/null 2>&1; then
  ntp_sync="$(timedatectl show -p NTPSynchronized --value 2>/dev/null || true)"
  if [ "${ntp_sync}" = "yes" ]; then
    pass "NTP clock synchronized."
  else
    fail_check "NTP clock not synchronized (NTPSynchronized=${ntp_sync:-unknown})."
  fi
else
  warn "timedatectl unavailable; verify NTP manually."
fi

# 2. Secret custody check (UID/GID 10001, 0700 dir, 0600 files).
if [ -d "${SECRETS_DIR}" ]; then
  d_meta="$(stat -c '%a %u:%g' "${SECRETS_DIR}")"
  if [ "${d_meta}" = "700 ${SERVICE_UID}:${SERVICE_GID}" ]; then
    pass "${SECRETS_DIR} custody verified (${d_meta})."
  else
    fail_check "${SECRETS_DIR} custody mismatch (got ${d_meta}, expected 700 ${SERVICE_UID}:${SERVICE_GID})."
  fi
else
  fail_check "${SECRETS_DIR} missing."
fi

for f in \
  "${SECRETS_DIR}/platform_bot_token/1" \
  "${SECRETS_DIR}/platform_webhook_secret/1" \
  "${SECRETS_DIR}/owner_telegram_user_id/1" \
  "${SECRETS_DIR}/cloudflared.env"; do
  if [ -f "${f}" ] && [ ! -L "${f}" ]; then
    f_meta="$(stat -c '%a %u:%g' "${f}")"
    if [ "${f_meta}" = "600 ${SERVICE_UID}:${SERVICE_GID}" ]; then
      pass "Secret file custody verified: ${f} (${f_meta}, [REDACTED_SECRET])."
    else
      fail_check "Secret file custody mismatch: ${f} (${f_meta})."
    fi
  else
    fail_check "Secret regular file missing or symlink: ${f}"
  fi
done

# 3. Systemd service checks.
if command -v systemctl >/dev/null 2>&1; then
  for unit in genezis-core.service genezis-cloudflared.service; do
    state="$(systemctl is-active "${unit}" 2>/dev/null || true)"
    if [ "${state}" = "active" ]; then
      pass "${unit} is active."
    else
      fail_check "${unit} is not active (state=${state:-unknown})."
    fi
  done
fi

# 4. Isolated PostgreSQL container check.
if command -v docker >/dev/null 2>&1; then
  pg_status="$(docker inspect --format '{{.State.Status}}:{{.State.Health.Status}}' genezis-platform-pg 2>/dev/null || true)"
  if [ "${pg_status}" = "running:healthy" ]; then
    pass "PostgreSQL container genezis-platform-pg is running:healthy."
  else
    fail_check "PostgreSQL container genezis-platform-pg status=${pg_status:-missing}."
  fi
fi

# 5. Loopback HTTP probes (core + dedicated cloudflared metrics).
if command -v curl >/dev/null 2>&1; then
  live_code="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 5 "${LOCAL_ORIGIN}/health/live" || echo "000")"
  if [ "${live_code}" = "200" ]; then
    pass "Local /health/live returned 200."
  else
    fail_check "Local /health/live returned ${live_code} (expected 200)."
  fi

  ready_code="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 5 "${LOCAL_ORIGIN}/health/ready" || echo "000")"
  if [ "${ready_code}" = "200" ]; then
    pass "Local /health/ready returned 200."
  else
    fail_check "Local /health/ready returned ${ready_code} (expected 200)."
  fi

  testing_code="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 5 "${LOCAL_ORIGIN}/v2/testing/session" || echo "000")"
  if [ "${testing_code}" = "404" ]; then
    pass "Local /v2/testing/session fail-closed 404 in pilot mode."
  else
    fail_check "Local /v2/testing/session returned ${testing_code} (MUST be 404 in pilot)."
  fi

  cf_ready_code="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 5 "http://127.0.0.1:20242/ready" || echo "000")"
  if [ "${cf_ready_code}" = "200" ]; then
    pass "Dedicated genezis-cloudflared metrics /ready returned 200 on 127.0.0.1:20242."
  else
    fail_check "Dedicated genezis-cloudflared metrics /ready returned ${cf_ready_code} (expected 200)."
  fi

  # 6. Public HTTPS probes through Cloudflare Tunnel.
  pub_headers="$(curl -sS -D - -o /dev/null --max-time 10 "${PUBLIC_ORIGIN}/app/" || true)"
  pub_code="$(printf '%s\n' "${pub_headers}" | awk 'NR==1{print $2}')"
  if [ "${pub_code}" = "200" ]; then
    pass "Public ${PUBLIC_ORIGIN}/app/ returned 200."
  else
    fail_check "Public ${PUBLIC_ORIGIN}/app/ returned ${pub_code:-000} (expected 200)."
  fi

  if printf '%s\n' "${pub_headers}" | grep -iq '^content-security-policy:.*frame-ancestors'; then
    pass "Public /app/ includes Content-Security-Policy with frame-ancestors."
  else
    fail_check "Public /app/ missing frame-ancestors CSP header."
  fi

  pub_testing_code="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 10 "${PUBLIC_ORIGIN}/v2/testing/session" || echo "000")"
  if [ "${pub_testing_code}" = "404" ]; then
    pass "Public /v2/testing/session fail-closed 404."
  else
    fail_check "Public /v2/testing/session returned ${pub_testing_code} (MUST be 404)."
  fi

  webhook_bad_code="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 10 \
    -X POST \
    -H 'Content-Type: application/json' \
    -H 'X-Telegram-Bot-Api-Secret-Token: invalid-probe-token' \
    -d '{"update_id":1}' \
    "${PUBLIC_ORIGIN}/v2/telegram/webhook/platform" || echo "000")"
  if [ "${webhook_bad_code}" = "401" ] || [ "${webhook_bad_code}" = "404" ]; then
    pass "Webhook rejected invalid secret fail-closed (HTTP ${webhook_bad_code})."
  else
    fail_check "Webhook with invalid secret returned unexpected HTTP ${webhook_bad_code}."
  fi
else
  fail_check "curl unavailable."
fi

# 7. Protected services coexistence verification.
if [ -f "${SCRIPT_DIR}/verify_protected_services.sh" ]; then
  if bash "${SCRIPT_DIR}/verify_protected_services.sh"; then
    pass "Protected services coexistence check passed."
  else
    fail_check "Protected services coexistence check failed."
  fi
fi

if [ "${failures}" -ne 0 ]; then
  printf 'LIVE_VDS_VERIFY=FAIL (%d failures)\n' "${failures}" >&2
  exit 1
fi

printf 'LIVE_VDS_VERIFY=PASS\n'
