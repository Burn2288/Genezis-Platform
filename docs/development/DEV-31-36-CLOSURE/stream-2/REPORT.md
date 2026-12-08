# DEV-31-36 Closure & STAND-01 Wave 1 Report - Stream S2

- **Stream:** `s2` (`Genezis_Platform_Stream 2`)
- **Branch:** `s2-closure36`
- **Base Wave 0 SHA:** `52e933b3645246468fc72c8f8ca966923615fbb0` (tree `37a30a77f08461ea3dafef844f2a9d95d8cbbf50`)
- **Active Project Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)

## Owned Physical Files (Strictly 3 Files per `OWNERSHIP.md`)

1. `scripts/test_stand/pg_stand_ctl.py` (NEW)
2. `scripts/test_stand/seed_demo_data.py` (NEW)
3. `docs/development/DEV-31-36-CLOSURE/stream-2/REPORT.md` (NEW)

No files outside these 3 owned paths were created, modified, or deleted.

## Deliverable Summary

### 1. `scripts/test_stand/pg_stand_ctl.py`
Stdlib-only Python 3.10+ isolated TLS PostgreSQL lifecycle controller supporting `up`, `down [--purge]`, and `status`:
- **Isolated loopback PostgreSQL (`postgres:16.8-alpine`):** binds strictly to `127.0.0.1:<port>:5432` with persistent bind-mounted `<stand-dir>/pgdata` so restarts (`down` + `up`) preserve state.
- **Verify-full TLS:** generates RSA 2048 CA (`ca.key`/`ca.crt`) and server leaf (`server.key`/`server.crt`, `subjectAltName=DNS:localhost,IP:127.0.0.1`, `extendedKeyUsage=serverAuth`) under `<stand-dir>/tls/` with `0600` private keys and reuses existing material across restarts.
- **Secret & env hygiene:** generates and persists a random URL-safe password in `<stand-dir>/pg_pass.txt` (`0600`), applies `ALTER USER postgres WITH PASSWORD` and ensures target DB existence on every `up`, and writes shell-safe `export` declarations (`STAND01_PG_HOST`, `STAND01_PG_PORT`, `STAND01_PG_DB`, `STAND01_PG_USER`, `STAND01_PG_PASSWORD`, `STAND01_CA_CERT`, `STAND01_DB_DSN`) to `<stand-dir>/pg.env` (`0600`).
- **Zero secret leaks:** never prints passwords, DSNs, or SQL command arguments to stdout or stderr (even on subprocess failure); outputs sanitized JSON only.
- **UID-70 purge safety:** `down --purge` removes `pgdata/` with an automatic `docker run --rm -v <stand-dir>:/work postgres:16.8-alpine sh -c 'rm -rf /work/pgdata'` fallback for Linux hosts where container UID 70 owns files.

### 2. `scripts/test_stand/seed_demo_data.py`
Stdlib-only Python 3.10+ idempotent synthetic demo seeder (`--base-url`, `--marker`, `--force`):
- **Strict HTTP boundary:** interacts exclusively via `/v2/testing/synthetic-entry` and `/v2/contracts/*` using `urllib.request` + `http.cookiejar.CookieJar`, sending `X-Contract-Manifest: 2`, `Origin`, and `X-CSRF-Token` (read from `genezis_csrf` cookie) on every mutation. Zero DB or auth bypass.
- **Synthetic personas & contracts verified against runtime `deny_unknown_fields` handlers:**
  - `member`: checks `CR-11.ticket.list.v1` (`view="MY"`), idempotently creates `"Demo: Check starter spaces access"` via `CR-11.ticket.create.v1` (`community_id="comm-alpha"`, `kind="GENERAL"`, `subject_title`, `body`), and creates opt-in private profile via `CR-15.profile.create.v1` (accepting `200` or `409`).
  - `moderator`: lists `CR-11.ticket.list.v1` (`view="QUEUE"`), assigns the demo ticket to `subj-dev25-mod` via `CR-11.ticket.assign.v1`, and posts 1 `PUBLIC` reply + 1 `INTERNAL` note via `CR-11.ticket.reply.v1` only if absent.
  - `owner`: saves synthetic draft rule `rule-stand01-demo-draft` via `CR-09.rule.draft.save.v1` (`limitsVersion=2`, `trigger="MESSAGE"`, `contains` predicate, `review` action; accepting `200` or `409`) and asserts `CR-19.portal.projection.v1` returns `200` containing the seeded `ticket_id`.
- **Idempotency & marker hygiene:** exits immediately with `STAND01_DEMO_ALREADY_SEEDED=true` when `--marker` exists (unless `--force`), and writes sanitized JSON metadata to `--marker` with zero cookies, tokens, passwords, or DSNs.

## Local Verification (Windows Host)

Docker and Cargo are executed on Linux CI (`ubuntu-24.04`); local host verification covered:
- `py_compile.compile` (`doraise=True`) on both scripts: PASS.
- CLI `--help` smoke tests (`pg_stand_ctl.py --help`, `up --help`, `down --help`, `status --help`, `seed_demo_data.py --help`): PASS.
- Mocked unit smoke tests (in-process `seed_demo_data.py` against local `http.server` simulating cookies, CSRF, `synthetic-entry`, and all contract endpoints, plus idempotent `--force` re-run and marker skip; `pg_stand_ctl.py` password/env/output leak checks): PASS.
- Hygiene & ownership audit (`0` CR / LF-only, `0` tabs, `100%` ASCII, zero stdlib-external imports, zero password/DSN/cookie leaks, `git status` strictly 3 owned files): PASS.

## Targeted Fix #1 (STAND-01 DSN & CSRF/Referer Hardening, Base `eadd6e9d`)

- `scripts/test_stand/pg_stand_ctl.py`: updated `write_pg_env()` to emit `STAND01_DB_DSN` strictly without query parameters (`postgresql://postgres:<url_quoted_pass>@127.0.0.1:<port>/<db>`), satisfying `ConnectionParameters::parse` while `--sslrootcert "$STAND01_CA_CERT"` enforces `PgSslMode::VerifyFull`.
- `scripts/test_stand/seed_demo_data.py`: imported `urllib.parse`, decoded `_csrf_token()` via `urllib.parse.unquote(cookie.value)`, added `'Referer': self.base_url + '/app/'` alongside `'Origin'` in `_post_json()`, and standardized every error message to emit `step=<step_name> ... status=<http_status>` with zero secret/cookie/DSN leakage.
- Verification (`python -m py_compile`, LF-only `0` CR / `0` TAB / 100% ASCII, `pg_stand_ctl.py` queryless DSN unit check, and `seed_demo_data.py` mock HTTP check asserting `Referer`, URL-decoded CSRF token, and clean error tags): PASS.

