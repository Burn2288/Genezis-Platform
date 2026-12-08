# GENEZIS-Platform Isolated VDS Deployment (`FUNCTIONAL_TEST` / `pilot`)

This directory contains isolated Linux (`x86_64`) deployment units, Docker Compose configuration, pilot static configuration, and operator scripts for running `genezis-core` alongside existing host services without interference.

## Honest Scope & Non-Claims

- Stage: `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`).
- Payments/Billing: `FC-PLAN-PAYMENTS=PROPOSED`, `billing_payments_enabled=false`.
- Deferred items preserved without PASS: `F17-01=DEFERRED_TO_STANDARD`; `F14-01`, `F14-02`, `F17-02` remain deferred until post-authorization live VDS verification.
- Repository automation performs **ZERO** remote VDS mutations. Every deployment step below is executed manually by the authorized VDS operator.

## Isolation & Coexistence Boundaries

| Component | Isolation Boundary |
|---|---|
| Service Account | Dedicated system user/group `genezis` (`UID=10001`, `GID=10001`), required by frozen `SecretResolver::open` (`0700` dir, `0600` secret files owned by UID `10001`). |
| Install Root | `/opt/genezis-platform` (`releases/<version>`, atomic `current` symlink). |
| State & Custody Root | `/var/lib/genezis-platform` (`secrets/` `0700`, `env/` `0700`, `config/` `0750`, `byob/` `0700`, `state/` `0700`, `postgres/` `0700`). |
| Core HTTP Listener | Loopback-only `127.0.0.1:18080` (`genezis-core.service`, `MemoryMax=768M`). |
| Dedicated PostgreSQL 16 | Container `genezis-platform-pg` (`postgres:16-alpine`), loopback-only `127.0.0.1:55433:5432`, isolated bridge subnet `172.30.0.0/24`, `mem_limit: 512m`, `cpus: 0.50`. |
| Dedicated Cloudflare Tunnel | Separate unit `genezis-cloudflared.service` (`MemoryMax=256M`, `User=genezis`, metrics `127.0.0.1:20242`) for tunnel `genezis-platform` (`017acd47-d807-4ca6-88a1-07856c75bb0b`), routing `https://genezis.jcmir.ru` -> `http://127.0.0.1:18080`. |

### CRITICAL COEXISTENCE RULE

- **NEVER** run `cloudflared service install`.
- **NEVER** modify, stop, restart, or mask the existing `cloudflared.service` or `ai-shop-bot-platega` service/containers/ports/networks.
- Always run `verify_protected_services.sh` before and after deployment operations.

## Prerequisites

1. Linux `x86_64` host with `systemd`, `docker` + Docker Compose v2 (`docker compose`), `curl`, `sha256sum`, `ss`, and `/usr/local/bin/cloudflared`.
2. **Clock Synchronization (Mandatory):** Ensure `chrony` or `systemd-timesyncd` is active and synchronized (`timedatectl status`). Telegram WebApp `initData` rejects future `auth_date` skew (`> 60s`) and expired signatures, and `genezis-core` live DB readiness fails closed on host/DB clock drift.
3. Cloudflare Tunnel `genezis-platform` (`017acd47-d807-4ca6-88a1-07856c75bb0b`) configured in Cloudflare Zero Trust to route `https://genezis.jcmir.ru` to `http://127.0.0.1:18080`.
4. Release bundle `genezis-release-<version>-linux-x86_64.tar.gz` and its `.sha256` checksum downloaded from the verified GitHub Actions artifact.

## `config.pilot.json` Operator Notes

`deploy/vds/config.pilot.json` is a strictly valid `StaticConfig` (`environment="pilot"`, `process_mode="all"`, `public_origin="https://genezis.jcmir.ru"`, `allowed_browser_origins=["https://genezis.jcmir.ru"]`, `ingress_bind="127.0.0.1:18080"`, `health_bind="127.0.0.1:8081"`).

- Zero plaintext secrets or tokens exist in `config.pilot.json`.
- Non-secret policy digests (`entitlement_policy_sha256`, `trusted_reviewer_registry_sha256`, `bootstrap_telegram_policy_sha256`) contain zero-filled placeholders (`0000...0000`) in git. Before activation on VDS, replace those digests in `/var/lib/genezis-platform/config/config.pilot.json` with the exact lowercase SHA-256 digests of the operator-provisioned policy files under `/var/lib/genezis-platform/secrets`, and place the matching `release-authorization.json` and `release-trust.json` in `/var/lib/genezis-platform/config/`.

## Secret Custody Layout (`/var/lib/genezis-platform/secrets`)

Owned by `genezis:genezis` (`10001:10001`), directory `0700`, secret files `0600`:

- `platform_bot_token/1` — `@GenezisPlatformBot` Bot API token
- `platform_webhook_secret/1` — Telegram `X-Telegram-Bot-Api-Secret-Token` value
- `owner_telegram_user_id/1` — decimal Telegram numeric user ID of the initial single Owner
- `cloudflared.env` — `TUNNEL_TOKEN=<token>` for `genezis-cloudflared.service` (no `export` prefix)
- `postgres.env` — `POSTGRES_USER`, `POSTGRES_DB`, `POSTGRES_PASSWORD` for `docker-compose.pg.yml`

Environment file `/var/lib/genezis-platform/env/runtime.env` (`0600`, `10001:10001`, `KEY=VALUE` without `export`):

- `GENEZIS_DB_DSN=postgres://genezis:<password>@127.0.0.1:55433/genezis`
- `GENEZIS_PUBLIC_ORIGIN=https://genezis.jcmir.ru`
- `GENEZIS_SECRETS_DIR=/var/lib/genezis-platform/secrets`
- `RUST_LOG=info`

## Step-by-Step Operator Activation Sequence

```bash
# 1. Verify protected services baseline (read-only)
sudo bash deploy/vds/verify_protected_services.sh

# 2. Bootstrap isolated user (UID/GID 10001), directories, and local DB credentials
sudo bash deploy/vds/bootstrap_vds_env.sh

# 3. Install Telegram & Cloudflare secrets interactively (no CLI args, no echo)
sudo bash deploy/vds/install_tokens_prompt.sh

# 4. Start isolated PostgreSQL 16 container on 127.0.0.1:55433 (172.30.0.0/24)
sudo docker compose -f deploy/vds/docker-compose.pg.yml up -d

# 5. Verify checksum and deploy release tarball atomically to /opt/genezis-platform/current
sudo bash deploy/vds/deploy_release.sh /path/to/genezis-release-<version>-linux-x86_64.tar.gz

# 6. Enable and start isolated systemd units
sudo systemctl enable --now genezis-core.service
sudo systemctl enable --now genezis-cloudflared.service

# 7. Verify live deployment and protected-service coexistence (read-only)
sudo bash deploy/vds/verify_live_vds.sh
```

## Rollback

To roll back to a previously unpacked release under `/opt/genezis-platform/releases/`:

```bash
sudo ln -sfnT /opt/genezis-platform/releases/<previous-version> /opt/genezis-platform/current
sudo systemctl restart genezis-core.service
sudo bash deploy/vds/verify_live_vds.sh
```
