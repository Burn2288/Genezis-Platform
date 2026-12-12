#!/usr/bin/env bash
set -euo pipefail

# Isolated VDS bootstrap for GENEZIS-Platform (FUNCTIONAL_TEST / pilot).
# Creates dedicated UID/GID 10001 user (`genezis`), custody directories, and
# isolated PostgreSQL / runtime env files. NEVER modifies cloudflared.service
# or ai-shop-bot-platega.

umask 077

readonly SERVICE_USER="genezis"
readonly SERVICE_GROUP="genezis"
readonly SERVICE_UID="10001"
readonly SERVICE_GID="10001"
readonly INSTALL_ROOT="/opt/genezis-platform"
readonly DATA_ROOT="/var/lib/genezis-platform"
readonly SECRETS_DIR="${DATA_ROOT}/secrets"
readonly ENV_DIR="${DATA_ROOT}/env"
readonly CONFIG_DIR="${DATA_ROOT}/config"
readonly BYOB_DIR="${DATA_ROOT}/byob"
readonly STATE_DIR="${DATA_ROOT}/state"
readonly PG_ROOT="${DATA_ROOT}/postgres"
readonly PG_DATA_DIR="${PG_ROOT}/data"
readonly PG_ENV_FILE="${SECRETS_DIR}/postgres.env"
readonly RUNTIME_ENV_FILE="${ENV_DIR}/runtime.env"

fail() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

if [ "$(id -u)" -ne 0 ]; then
  fail "Must run as root."
fi

check_clock_sync() {
  if command -v timedatectl >/dev/null 2>&1; then
    local synced
    synced="$(timedatectl show -p NTPSynchronized --value 2>/dev/null || true)"
    if [ "${synced}" != "yes" ]; then
      printf 'WARNING: Host NTP clock is not synchronized (NTPSynchronized=%s).\n' "${synced:-unknown}" >&2
      printf 'WARNING: Enable chrony/systemd-timesyncd before live Telegram auth_date validation.\n' >&2
    else
      printf 'OK: Host NTP clock synchronized.\n'
    fi
  elif command -v chronyc >/dev/null 2>&1; then
    if chronyc tracking >/dev/null 2>&1; then
      printf 'OK: chronyc tracking available.\n'
    else
      printf 'WARNING: chronyc tracking failed; verify host NTP sync.\n' >&2
    fi
  else
    printf 'WARNING: Neither timedatectl nor chronyc found; verify NTP clock sync manually.\n' >&2
  fi
}

ensure_group() {
  if getent group "${SERVICE_GROUP}" >/dev/null 2>&1; then
    local existing_gid
    existing_gid="$(getent group "${SERVICE_GROUP}" | cut -d: -f3)"
    if [ "${existing_gid}" != "${SERVICE_GID}" ]; then
      fail "Group ${SERVICE_GROUP} exists with GID ${existing_gid}, expected ${SERVICE_GID}."
    fi
  else
    if getent group "${SERVICE_GID}" >/dev/null 2>&1; then
      fail "GID ${SERVICE_GID} is already occupied by another group."
    fi
    groupadd --system --gid "${SERVICE_GID}" "${SERVICE_GROUP}"
  fi
}

ensure_user() {
  if id -u "${SERVICE_USER}" >/dev/null 2>&1; then
    local existing_uid existing_gid
    existing_uid="$(id -u "${SERVICE_USER}")"
    existing_gid="$(id -g "${SERVICE_USER}")"
    if [ "${existing_uid}" != "${SERVICE_UID}" ] || [ "${existing_gid}" != "${SERVICE_GID}" ]; then
      fail "User ${SERVICE_USER} has ${existing_uid}:${existing_gid}, expected ${SERVICE_UID}:${SERVICE_GID}."
    fi
  else
    if getent passwd "${SERVICE_UID}" >/dev/null 2>&1; then
      fail "UID ${SERVICE_UID} is already occupied by another user."
    fi
    useradd \
      --system \
      --uid "${SERVICE_UID}" \
      --gid "${SERVICE_GID}" \
      --home-dir "${DATA_ROOT}" \
      --no-create-home \
      --shell /usr/sbin/nologin \
      --comment "GENEZIS Platform Isolated Runtime" \
      "${SERVICE_USER}"
  fi
}

generate_hex_secret() {
  if command -v openssl >/dev/null 2>&1; then
    openssl rand -hex 24
  else
    od -An -tx1 -N24 /dev/urandom | tr -d ' \n'
  fi
}

write_atomic_file() {
  local target="$1"
  local mode="$2"
  local owner="$3"
  local tmp
  tmp="$(mktemp "${target}.tmp.XXXXXX")"
  cat >"${tmp}"
  chmod "${mode}" "${tmp}"
  chown "${owner}" "${tmp}"
  mv -f "${tmp}" "${target}"
}

check_clock_sync
ensure_group
ensure_user

# Parent directories must be owned by root or UID 10001 with mode & 0o022 == 0
# to satisfy frozen SecretResolver::open directory custody verification.
install -d -m 0755 -o root -g root "${INSTALL_ROOT}" "${INSTALL_ROOT}/releases"
install -d -m 0755 -o root -g root "${DATA_ROOT}"
install -d -m 0700 -o "${SERVICE_UID}" -g "${SERVICE_GID}" \
  "${SECRETS_DIR}" \
  "${SECRETS_DIR}/platform_bot_token" \
  "${SECRETS_DIR}/platform_webhook_secret" \
  "${SECRETS_DIR}/owner_telegram_user_id" \
  "${ENV_DIR}" \
  "${BYOB_DIR}" \
  "${STATE_DIR}"
install -d -m 0750 -o root -g "${SERVICE_GID}" "${CONFIG_DIR}"
install -d -m 0700 -o root -g root "${PG_ROOT}" "${PG_DATA_DIR}"

if [ ! -f "${PG_ENV_FILE}" ]; then
  pg_password="$(generate_hex_secret)"
  if [ -z "${pg_password}" ]; then
    fail "Failed to generate isolated PostgreSQL password."
  fi
  write_atomic_file "${PG_ENV_FILE}" 0600 "root:root" <<EOF
POSTGRES_USER=genezis
POSTGRES_DB=genezis
POSTGRES_PASSWORD=${pg_password}
EOF
  printf 'OK: Created %s (0600 root:root, [REDACTED_SECRET]).\n' "${PG_ENV_FILE}"
else
  chmod 0600 "${PG_ENV_FILE}"
  chown root:root "${PG_ENV_FILE}"
  pg_password="$(awk -F= '$1=="POSTGRES_PASSWORD"{print substr($0, index($0,"=")+1)}' "${PG_ENV_FILE}")"
  if [ -z "${pg_password}" ]; then
    fail "Existing ${PG_ENV_FILE} does not contain POSTGRES_PASSWORD."
  fi
  printf 'OK: Preserved existing %s ([REDACTED_SECRET]).\n' "${PG_ENV_FILE}"
fi

# systemd EnvironmentFile uses strict KEY=VALUE lines WITHOUT `export`.
if [ ! -f "${RUNTIME_ENV_FILE}" ]; then
  write_atomic_file "${RUNTIME_ENV_FILE}" 0600 "${SERVICE_UID}:${SERVICE_GID}" <<EOF
GENEZIS_DB_DSN=postgres://genezis:${pg_password}@127.0.0.1:55433/genezis
GENEZIS_PUBLIC_ORIGIN=https://genezis-platform.jcmir.ru
GENEZIS_SECRETS_DIR=${SECRETS_DIR}
RUST_LOG=info
EOF
  printf 'OK: Created %s (0600 %s:%s, [REDACTED_SECRET]).\n' "${RUNTIME_ENV_FILE}" "${SERVICE_UID}" "${SERVICE_GID}"
else
  chmod 0600 "${RUNTIME_ENV_FILE}"
  chown "${SERVICE_UID}:${SERVICE_GID}" "${RUNTIME_ENV_FILE}"
  if ! grep -qx 'GENEZIS_PUBLIC_ORIGIN=https://genezis-platform.jcmir.ru' "${RUNTIME_ENV_FILE}"; then
    fail "Existing runtime.env must set GENEZIS_PUBLIC_ORIGIN=https://genezis-platform.jcmir.ru; update it before starting Core."
  fi
  printf 'OK: Preserved existing %s ([REDACTED_SECRET]).\n' "${RUNTIME_ENV_FILE}"
fi

unset pg_password

printf 'BOOTSTRAP_OK: user=%s uid=%s gid=%s install=%s data=%s\n' \
  "${SERVICE_USER}" "${SERVICE_UID}" "${SERVICE_GID}" "${INSTALL_ROOT}" "${DATA_ROOT}"
