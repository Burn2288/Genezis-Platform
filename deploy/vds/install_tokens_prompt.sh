#!/usr/bin/env bash
set -euo pipefail

# Interactive secret installation for GENEZIS-Platform VDS pilot.
# Strictly refuses CLI arguments, reads secrets with `read -r -s` (no echo),
# and writes 0600 files owned by UID/GID 10001 (`genezis`).
# NEVER prints secret bytes and NEVER touches cloudflared.service.

umask 077

readonly SERVICE_UID="10001"
readonly SERVICE_GID="10001"
readonly SECRETS_DIR="/var/lib/genezis-platform/secrets"

fail() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

if [ "$#" -ne 0 ]; then
  printf 'ERROR: Do not pass secrets or arguments on the command line (shell history protection).\n' >&2
  exit 64
fi

if [ "$(id -u)" -ne 0 ]; then
  fail "Must run as root."
fi

if [ ! -t 0 ]; then
  fail "Interactive TTY stdin is required for hidden secret prompts."
fi

if [ ! -d "${SECRETS_DIR}" ]; then
  fail "Secrets directory ${SECRETS_DIR} does not exist. Run bootstrap_vds_env.sh first."
fi

dir_owner="$(stat -c '%u:%g' "${SECRETS_DIR}")"
dir_mode="$(stat -c '%a' "${SECRETS_DIR}")"
if [ "${dir_owner}" != "${SERVICE_UID}:${SERVICE_GID}" ] || [ "${dir_mode}" != "700" ]; then
  fail "${SECRETS_DIR} must be owned by ${SERVICE_UID}:${SERVICE_GID} with mode 700 (found ${dir_owner} ${dir_mode})."
fi

# Mandatory clock sync check for Telegram WebApp initData auth_date (+60s max future skew)
if command -v timedatectl >/dev/null 2>&1; then
  ntp_sync="$(timedatectl show -p NTPSynchronized --value 2>/dev/null || true)"
  if [ "${ntp_sync}" != "yes" ]; then
    printf 'WARNING: NTP clock synchronization is NOT active (NTPSynchronized=%s).\n' "${ntp_sync:-unknown}" >&2
    printf 'WARNING: Enable chrony or systemd-timesyncd to avoid initData auth_date rejections.\n' >&2
  else
    printf 'OK: NTP clock synchronized.\n'
  fi
elif command -v chronyc >/dev/null 2>&1; then
  if ! chronyc tracking >/dev/null 2>&1; then
    printf 'WARNING: chronyc tracking reported an error; verify NTP clock sync.\n' >&2
  else
    printf 'OK: chronyc tracking healthy.\n'
  fi
else
  printf 'WARNING: timedatectl/chronyc unavailable; confirm NTP clock synchronization manually.\n' >&2
fi

write_secret_file() {
  local target="$1"
  local value="$2"
  local parent
  parent="$(dirname "${target}")"
  install -d -m 0700 -o "${SERVICE_UID}" -g "${SERVICE_GID}" "${parent}"
  local tmp
  tmp="$(mktemp "${target}.tmp.XXXXXX")"
  printf '%s\n' "${value}" >"${tmp}"
  chmod 0600 "${tmp}"
  chown "${SERVICE_UID}:${SERVICE_GID}" "${tmp}"
  mv -f "${tmp}" "${target}"
}

generate_hex_secret() {
  if command -v openssl >/dev/null 2>&1; then
    openssl rand -hex 32
  else
    od -An -tx1 -N32 /dev/urandom | tr -d ' \n'
  fi
}

printf 'Enter @GenezisPlatformBot token (hidden): '
IFS= read -r -s bot_token
printf '\n'
if [ -z "${bot_token}" ] || ! printf '%s' "${bot_token}" | grep -Eq '^[0-9]{5,20}:[A-Za-z0-9_-]{20,}$'; then
  unset bot_token
  fail "Invalid Telegram bot token format (expected <numeric_id>:<token>)."
fi

printf 'Enter Telegram webhook secret token (hidden; press Enter to auto-generate 64-hex): '
IFS= read -r -s webhook_secret
printf '\n'
if [ -z "${webhook_secret}" ]; then
  webhook_secret="$(generate_hex_secret)"
  printf 'Generated random webhook secret ([REDACTED_SECRET]).\n'
fi
if ! printf '%s' "${webhook_secret}" | grep -Eq '^[A-Za-z0-9_-]{16,256}$'; then
  unset bot_token webhook_secret
  fail "Webhook secret must be 16..256 chars from [A-Za-z0-9_-]."
fi

printf 'Enter initial Owner numeric Telegram user ID (hidden): '
IFS= read -r -s owner_tg_id
printf '\n'
if ! printf '%s' "${owner_tg_id}" | grep -Eq '^[1-9][0-9]{4,19}$'; then
  unset bot_token webhook_secret owner_tg_id
  fail "Owner Telegram user ID must be a positive decimal integer."
fi

printf 'Enter dedicated Cloudflare Tunnel token for genezis-platform (hidden): '
IFS= read -r -s cf_tunnel_token
printf '\n'
if [ -z "${cf_tunnel_token}" ] || printf '%s' "${cf_tunnel_token}" | grep -Eq '[[:space:]]'; then
  unset bot_token webhook_secret owner_tg_id cf_tunnel_token
  fail "Cloudflare Tunnel token must be non-empty without whitespace."
fi

write_secret_file "${SECRETS_DIR}/platform_bot_token/1" "${bot_token}"
write_secret_file "${SECRETS_DIR}/platform_webhook_secret/1" "${webhook_secret}"
write_secret_file "${SECRETS_DIR}/owner_telegram_user_id/1" "${owner_tg_id}"
write_secret_file "${SECRETS_DIR}/cloudflared.env" "TUNNEL_TOKEN=${cf_tunnel_token}"

unset bot_token webhook_secret owner_tg_id cf_tunnel_token

for f in \
  "${SECRETS_DIR}/platform_bot_token/1" \
  "${SECRETS_DIR}/platform_webhook_secret/1" \
  "${SECRETS_DIR}/owner_telegram_user_id/1" \
  "${SECRETS_DIR}/cloudflared.env"; do
  f_meta="$(stat -c '%a %u:%g' "${f}")"
  if [ "${f_meta}" != "600 ${SERVICE_UID}:${SERVICE_GID}" ]; then
    fail "Custody verification failed for ${f}: got ${f_meta}."
  fi
  printf 'OK: Installed %s (%s, [REDACTED_SECRET]).\n' "${f}" "${f_meta}"
done

printf 'SECRETS_INSTALLED_OK\n'
