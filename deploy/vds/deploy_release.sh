#!/usr/bin/env bash
set -euo pipefail

# Atomic isolated release deployer for GENEZIS-Platform (`linux-x86_64`).
# Verifies SHA256SUMS, rejects path traversal / secret patterns in archive,
# unpacks into /opt/genezis-platform/releases/<id>, installs ONLY isolated
# genezis-core.service & genezis-cloudflared.service units, and atomically
# switches /opt/genezis-platform/current.
# NEVER runs `cloudflared service install` and NEVER touches cloudflared.service
# or ai-shop-bot-platega.

umask 022

readonly INSTALL_ROOT="/opt/genezis-platform"
readonly RELEASES_DIR="${INSTALL_ROOT}/releases"
readonly CURRENT_LINK="${INSTALL_ROOT}/current"
readonly CONFIG_DIR="/var/lib/genezis-platform/config"
readonly SYSTEMD_DIR="/etc/systemd/system"

fail() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

if [ "$(id -u)" -ne 0 ]; then
  fail "Must run as root."
fi

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
  printf 'Usage: %s <genezis-release-VERSION-linux-x86_64.tar.gz> [checksum.sha256]\n' "$0" >&2
  exit 64
fi

TARBALL="$1"
CHECKSUM_FILE="${2:-${TARBALL}.sha256}"

if [ ! -f "${TARBALL}" ]; then
  fail "Release tarball not found: ${TARBALL}"
fi

if [ ! -f "${CHECKSUM_FILE}" ]; then
  fail "Checksum file not found: ${CHECKSUM_FILE}"
fi

# 1. Verify tarball SHA-256 before reading or extracting anything.
tarball_dir="$(cd "$(dirname "${TARBALL}")" && pwd)"
tarball_base="$(basename "${TARBALL}")"
expected_hash="$(awk '{print $1; exit}' "${CHECKSUM_FILE}")"
if ! printf '%s' "${expected_hash}" | grep -Eq '^[0-9a-f]{64}$'; then
  fail "Invalid SHA-256 format in ${CHECKSUM_FILE}."
fi
actual_hash="$(sha256sum "${tarball_dir}/${tarball_base}" | awk '{print $1}')"
if [ "${actual_hash}" != "${expected_hash}" ]; then
  fail "Tarball SHA-256 mismatch (expected=${expected_hash}, actual=${actual_hash})."
fi
printf 'OK: Verified tarball SHA-256 (%s).\n' "${actual_hash}"

# 2. Inspect archive listing: reject traversal, absolute paths, and secret files.
archive_list="$(tar -tzf "${TARBALL}")"
if printf '%s\n' "${archive_list}" | grep -Eq '(^/|(^|/)\.\.(/|$))'; then
  fail "Archive contains unsafe absolute or parent-traversal path."
fi
if printf '%s\n' "${archive_list}" | grep -Eiq '(^|/)(\.env|.*\.env|.*\.pem|.*\.key|id_rsa|id_ed25519|platform_bot_token|platform_webhook_secret|owner_telegram_user_id|credentials\.json)$'; then
  fail "Archive contains forbidden secret file pattern."
fi

# 3. Extract into isolated release directory.
release_id="${tarball_base%.tar.gz}"
if ! printf '%s' "${release_id}" | grep -Eq '^[A-Za-z0-9._-]+$'; then
  fail "Invalid release identifier derived from filename: ${release_id}"
fi
target_dir="${RELEASES_DIR}/${release_id}"
staging_dir="$(mktemp -d "${RELEASES_DIR}/.stage.${release_id}.XXXXXX")"
cleanup_stage() {
  if [ -d "${staging_dir}" ]; then
    rm -rf "${staging_dir}"
  fi
}
trap cleanup_stage EXIT

tar -xzf "${TARBALL}" -C "${staging_dir}"

# 4. Validate required payload and internal SHA256SUMS.
for req in \
  "bin/genezis-core" \
  "web/index.html" \
  "MANIFEST.json" \
  "SHA256SUMS" \
  "deploy/vds/genezis-core.service" \
  "deploy/vds/genezis-cloudflared.service" \
  "deploy/vds/config.pilot.json"; do
  if [ ! -f "${staging_dir}/${req}" ]; then
    fail "Missing required release file: ${req}"
  fi
done

if [ ! -d "${staging_dir}/migrations" ]; then
  fail "Missing required migrations/ directory in release bundle."
fi

(
  cd "${staging_dir}"
  sha256sum -c SHA256SUMS >/dev/null
)
printf 'OK: Verified internal SHA256SUMS.\n'

chmod 0755 "${staging_dir}/bin/genezis-core"
chown -R root:root "${staging_dir}"

if [ -e "${target_dir}" ]; then
  rm -rf "${target_dir}"
fi
mv "${staging_dir}" "${target_dir}"
trap - EXIT

# 5. Seed pilot config only if absent (never overwrite operator-customized config).
install -d -m 0750 -o root -g 10001 "${CONFIG_DIR}"
if [ ! -f "${CONFIG_DIR}/config.pilot.json" ]; then
  install -m 0640 -o root -g 10001 "${target_dir}/deploy/vds/config.pilot.json" "${CONFIG_DIR}/config.pilot.json"
  printf 'OK: Seeded initial %s/config.pilot.json (review placeholder digests before start).\n' "${CONFIG_DIR}"
else
  printf 'OK: Preserved existing %s/config.pilot.json.\n' "${CONFIG_DIR}"
fi

# 6. Install ONLY isolated GENEZIS systemd units (NEVER cloudflared.service!).
install -m 0644 -o root -g root "${target_dir}/deploy/vds/genezis-core.service" "${SYSTEMD_DIR}/genezis-core.service"
install -m 0644 -o root -g root "${target_dir}/deploy/vds/genezis-cloudflared.service" "${SYSTEMD_DIR}/genezis-cloudflared.service"

prev_target=""
if [ -L "${CURRENT_LINK}" ]; then
  prev_target="$(readlink "${CURRENT_LINK}" || true)"
fi

ln -sfnT "${target_dir}" "${CURRENT_LINK}"
printf 'OK: Switched %s -> %s (previous=%s).\n' "${CURRENT_LINK}" "${target_dir}" "${prev_target:-none}"

systemctl daemon-reload

if systemctl is-enabled --quiet genezis-core.service 2>/dev/null || systemctl is-active --quiet genezis-core.service 2>/dev/null; then
  systemctl restart genezis-core.service
  printf 'OK: Restarted genezis-core.service.\n'
  if command -v curl >/dev/null 2>&1; then
    sleep 2
    if curl -fsS --max-time 5 "http://127.0.0.1:18080/health/live" >/dev/null; then
      printf 'OK: Local /health/live responded 200 on 127.0.0.1:18080.\n'
    else
      printf 'WARNING: /health/live did not return 200 immediately; inspect journalctl -u genezis-core.service.\n' >&2
    fi
  fi
else
  printf 'NOTE: genezis-core.service installed; enable/start with: systemctl enable --now genezis-core.service\n'
fi

if systemctl is-enabled --quiet genezis-cloudflared.service 2>/dev/null || systemctl is-active --quiet genezis-cloudflared.service 2>/dev/null; then
  systemctl restart genezis-cloudflared.service
  printf 'OK: Restarted genezis-cloudflared.service.\n'
else
  printf 'NOTE: genezis-cloudflared.service installed; enable/start with: systemctl enable --now genezis-cloudflared.service\n'
fi

printf 'DEPLOY_OK: release=%s\n' "${release_id}"
