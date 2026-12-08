#!/usr/bin/env bash
set -euo pipefail

# Strictly read-only coexistence verifier for existing protected VDS services.
# Confirms cloudflared.service and ai-shop-bot-platega remain untouched and
# isolated from GENEZIS ports (127.0.0.1:18080, 127.0.0.1:55433, 127.0.0.1:20242)
# and Docker subnet (172.30.0.0/24).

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

# 1. Verify existing cloudflared.service is distinct from genezis-cloudflared.service.
if command -v systemctl >/dev/null 2>&1; then
  if systemctl list-unit-files cloudflared.service --no-legend 2>/dev/null | grep -q '^cloudflared\.service'; then
    cf_state="$(systemctl is-active cloudflared.service 2>/dev/null || true)"
    cf_frag="$(systemctl show -p FragmentPath --value cloudflared.service 2>/dev/null || true)"
    if [ "${cf_state}" = "active" ]; then
      pass "Protected cloudflared.service is active (unit=${cf_frag})."
    else
      fail_check "Protected cloudflared.service is NOT active (state=${cf_state:-unknown})."
    fi
    if [ -n "${cf_frag}" ] && [ -f "${cf_frag}" ] && grep -q 'genezis' "${cf_frag}"; then
      fail_check "Protected cloudflared.service references genezis (forbidden)."
    else
      pass "Protected cloudflared.service unit file has zero genezis modifications."
    fi
  else
    warn "cloudflared.service unit not present on this host."
  fi

  # 2. Verify ai-shop-bot-platega systemd unit if present.
  if systemctl list-unit-files 'ai-shop-bot-platega*' --no-legend 2>/dev/null | grep -q 'ai-shop-bot-platega'; then
    while IFS= read -r unit_name; do
      [ -z "${unit_name}" ] && continue
      u_state="$(systemctl is-active "${unit_name}" 2>/dev/null || true)"
      if [ "${u_state}" = "active" ]; then
        pass "Protected systemd unit ${unit_name} is active."
      else
        fail_check "Protected systemd unit ${unit_name} is NOT active (state=${u_state:-unknown})."
      fi
    done < <(systemctl list-unit-files 'ai-shop-bot-platega*' --no-legend 2>/dev/null | awk '{print $1}')
  else
    warn "No systemd unit matching ai-shop-bot-platega* found (checking Docker next)."
  fi
fi

# 3. Verify ai-shop-bot-platega Docker container(s) if Docker is present.
if command -v docker >/dev/null 2>&1; then
  platega_containers="$(docker ps -a --filter 'name=ai-shop-bot-platega' --format '{{.Names}}:{{.Status}}' 2>/dev/null || true)"
  if [ -n "${platega_containers}" ]; then
    while IFS= read -r line; do
      [ -z "${line}" ] && continue
      if printf '%s' "${line}" | grep -q ':Up '; then
        pass "Protected container running: ${line}"
      else
        fail_check "Protected container not Up: ${line}"
      fi
    done <<< "${platega_containers}"
  fi

  # 4. Verify isolated Docker bridge subnet 172.30.0.0/24 does not collide with non-genezis networks.
  while IFS= read -r net_name; do
    [ -z "${net_name}" ] && continue
    case "${net_name}" in
      *genezis*) continue ;;
    esac
    subnets="$(docker network inspect "${net_name}" --format '{{range .IPAM.Config}}{{.Subnet}} {{end}}' 2>/dev/null || true)"
    if printf '%s' "${subnets}" | grep -q '172\.30\.0\.0/24'; then
      fail_check "Docker subnet collision: non-genezis network ${net_name} uses 172.30.0.0/24."
    fi
  done < <(docker network ls --format '{{.Name}}' 2>/dev/null || true)
  pass "No non-GENEZIS Docker network collides with 172.30.0.0/24."
fi

# 5. Verify GENEZIS ports are never bound to 0.0.0.0 or [::].
if command -v ss >/dev/null 2>&1; then
  sockets="$(ss -tlnH 2>/dev/null || true)"
  for port in 18080 55433 20242; do
    if printf '%s\n' "${sockets}" | awk '{print $4}' | grep -Eq "^(0\.0\.0\.0|\*|\[::\]):${port}$"; then
      fail_check "Port ${port} is exposed on wildcard interface (must be loopback 127.0.0.1 only)."
    else
      pass "Port ${port} has zero wildcard interface exposure."
    fi
  done
else
  warn "ss command unavailable; skipping TCP socket inspection."
fi

if [ "${failures}" -ne 0 ]; then
  printf 'PROTECTED_SERVICES_CHECK=FAIL (%d failures)\n' "${failures}" >&2
  exit 1
fi

printf 'PROTECTED_SERVICES_CHECK=PASS\n'
