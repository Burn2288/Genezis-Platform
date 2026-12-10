#!/usr/bin/env bash
set -euo pipefail

# Reproducible linux-x86_64 release packager for GENEZIS-Platform.
# Packages:
#   - bin/genezis-core
#   - web/ (built Mini App assets from apps/mini-app/dist)
#   - migrations/
#   - deploy/
#   - MANIFEST.json
#   - SHA256SUMS
# Output:
#   <out-dir>/genezis-release-<version>-linux-x86_64.tar.gz
#   <out-dir>/genezis-release-<version>-linux-x86_64.tar.gz.sha256
#
# Fails closed if any secret file pattern or plaintext secret material is found.

umask 022
export LC_ALL=C TZ=UTC

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

VERSION="${RELEASE_VERSION:-}"
CORE_BIN="${CORE_BIN:-${REPO_ROOT}/target/release/genezis-core}"
WEB_DIR="${WEB_DIR:-${REPO_ROOT}/apps/mini-app/dist}"
MIGRATIONS_DIR="${MIGRATIONS_DIR:-${REPO_ROOT}/migrations}"
DEPLOY_DIR="${DEPLOY_DIR:-${REPO_ROOT}/deploy}"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/dist/release}"
ALLOW_NON_ELF="${ALLOW_NON_ELF:-0}"

usage() {
  cat >&2 <<'EOF'
Usage: package_linux_x86_64.sh [options] [version] [out_dir]

Options:
  --version <ver>         Release version tag (default: git short SHA or 0.1.0-dev)
  --binary <path>         Path to built genezis-core binary (default: target/release/genezis-core)
  --web-dir <path>        Path to built Mini App dist dir (default: apps/mini-app/dist)
  --migrations-dir <path> Path to SQL migrations dir (default: migrations)
  --deploy-dir <path>     Path to deploy/ directory (default: deploy)
  --out-dir <path>        Output directory for tarball (default: dist/release)
  --allow-non-elf         Skip ELF x86-64 check (dry-run testing only)
  -h, --help              Show this help

SOURCE_DATE_EPOCH supplies stable UTC seconds; otherwise the git commit time is
used. GNU tar/date are required. Deterministic packaging for identical inputs
is distinct from reproducibility of independently compiled Core binaries.
EOF
}

fail() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

positional=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --version)
      [ "$#" -ge 2 ] || fail "--version requires a value"
      VERSION="$2"
      shift 2
      ;;
    --binary)
      [ "$#" -ge 2 ] || fail "--binary requires a value"
      CORE_BIN="$2"
      shift 2
      ;;
    --web-dir)
      [ "$#" -ge 2 ] || fail "--web-dir requires a value"
      WEB_DIR="$2"
      shift 2
      ;;
    --migrations-dir)
      [ "$#" -ge 2 ] || fail "--migrations-dir requires a value"
      MIGRATIONS_DIR="$2"
      shift 2
      ;;
    --deploy-dir)
      [ "$#" -ge 2 ] || fail "--deploy-dir requires a value"
      DEPLOY_DIR="$2"
      shift 2
      ;;
    --out-dir)
      [ "$#" -ge 2 ] || fail "--out-dir requires a value"
      OUT_DIR="$2"
      shift 2
      ;;
    --allow-non-elf)
      ALLOW_NON_ELF="1"
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    -*)
      fail "Unknown option: $1"
      ;;
    *)
      positional+=("$1")
      shift
      ;;
  esac
done

if [ "${#positional[@]}" -ge 1 ] && [ -z "${VERSION}" ]; then
  VERSION="${positional[0]}"
fi
if [ "${#positional[@]}" -ge 2 ]; then
  OUT_DIR="${positional[1]}"
fi

if [ -z "${VERSION}" ]; then
  if command -v git >/dev/null 2>&1 && git -c safe.directory="${REPO_ROOT}" -C "${REPO_ROOT}" rev-parse --short HEAD >/dev/null 2>&1; then
    VERSION="0.1.0-$(git -c safe.directory="${REPO_ROOT}" -C "${REPO_ROOT}" rev-parse --short HEAD)"
  else
    VERSION="0.1.0-dev"
  fi
fi

if ! printf '%s' "${VERSION}" | grep -Eq '^[A-Za-z0-9._-]+$'; then
  fail "Invalid release version '${VERSION}' (allowed: [A-Za-z0-9._-]+)."
fi

# Verify inputs exist.
[ -f "${CORE_BIN}" ] || fail "Core binary not found: ${CORE_BIN}"
[ -d "${WEB_DIR}" ] || fail "Mini App dist directory not found: ${WEB_DIR}"
[ -f "${WEB_DIR}/index.html" ] || fail "Mini App dist missing index.html: ${WEB_DIR}/index.html"
[ -d "${MIGRATIONS_DIR}" ] || fail "Migrations directory not found: ${MIGRATIONS_DIR}"
[ -d "${DEPLOY_DIR}/vds" ] || fail "Deploy VDS directory not found: ${DEPLOY_DIR}/vds"

if ! find "${MIGRATIONS_DIR}" -maxdepth 2 -type f -name '*.sql' | grep -q .; then
  fail "No *.sql migration files found in ${MIGRATIONS_DIR}"
fi

if [ "${ALLOW_NON_ELF}" != "1" ] && command -v file >/dev/null 2>&1; then
  bin_desc="$(file -b "${CORE_BIN}" || true)"
  if ! printf '%s' "${bin_desc}" | grep -Eq 'ELF 64-bit.*x86-64'; then
    fail "Expected linux-x86_64 ELF binary at ${CORE_BIN} (got: ${bin_desc})"
  fi
fi

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    fail "Neither sha256sum nor shasum found."
  fi
}

STAGING_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "${STAGING_DIR}"
}
trap cleanup EXIT

mkdir -p "${STAGING_DIR}/bin" "${STAGING_DIR}/web" "${STAGING_DIR}/migrations" "${STAGING_DIR}/deploy"
cp -p "${CORE_BIN}" "${STAGING_DIR}/bin/genezis-core"
chmod 0755 "${STAGING_DIR}/bin/genezis-core"
cp -R "${WEB_DIR}/." "${STAGING_DIR}/web/"
cp -R "${MIGRATIONS_DIR}/." "${STAGING_DIR}/migrations/"
cp -R "${DEPLOY_DIR}/." "${STAGING_DIR}/deploy/"

# Fail-closed secret filename guard across all staged files.
secret_files="$(
  cd "${STAGING_DIR}"
  find . -type f | sed 's|^\./||' | grep -E '(^|/)(\.env(\..+)?|.*\.env|.*\.pem|.*\.key|.*\.p12|.*\.pfx|id_rsa.*|id_ed25519.*|platform_bot_token|platform_webhook_secret|owner_telegram_user_id|credentials\.json|secrets\.json)$' || true
)"
if [ -n "${secret_files}" ]; then
  printf 'ERROR: Forbidden secret file(s) detected in staging tree:\n%s\n' "${secret_files}" >&2
  exit 1
fi

# Fail-closed plaintext secret content guard across staged text files (deploy, migrations, web).
secret_hits="$(
  cd "${STAGING_DIR}"
  grep -rnE '(BEGIN [A-Z0-9 ]*PRIVATE KEY|TUNNEL_TOKEN=[A-Za-z0-9._=-]{20,}|[0-9]{8,12}:AA[A-Za-z0-9_-]{30,})' deploy migrations web 2>/dev/null || true
)"
if [ -n "${secret_hits}" ]; then
  printf 'ERROR: Suspected plaintext secret material detected in staged files.\n' >&2
  exit 1
fi

git_commit="unknown"
if command -v git >/dev/null 2>&1 && git -c safe.directory="${REPO_ROOT}" -C "${REPO_ROOT}" rev-parse HEAD >/dev/null 2>&1; then
  git_commit="$(git -c safe.directory="${REPO_ROOT}" -C "${REPO_ROOT}" rev-parse HEAD)"
fi
git_tree="unknown"
if [ "${git_commit}" != "unknown" ]; then
  git_tree="$(git -c safe.directory="${REPO_ROOT}" -C "${REPO_ROOT}" rev-parse 'HEAD^{tree}')"
fi

# Stable build metadata: explicit reproducible-build input, or source commit time.
# Never use the wall clock. This proves packaging for given inputs, not that two
# independent compiler executions produce the same genezis-core binary.
source_epoch="${SOURCE_DATE_EPOCH:-}"
if [ -z "${source_epoch}" ] && [ "${git_commit}" != "unknown" ]; then
  source_epoch="$(git -c safe.directory="${REPO_ROOT}" -C "${REPO_ROOT}" show -s --format=%ct HEAD)"
fi
[[ "${source_epoch}" =~ ^[0-9]{1,12}$ ]] || fail "Stable SOURCE_DATE_EPOCH or git source timestamp required."
source_epoch="$((10#${source_epoch}))"
[ "${source_epoch}" -le 253402300799 ] || fail "SOURCE_DATE_EPOCH outside supported UTC range."
built_at_utc="$(date -u -d "@${source_epoch}" +%Y-%m-%dT%H:%M:%SZ)" || fail "GNU date with epoch support required."
bin_sha256="$(sha256_file "${STAGING_DIR}/bin/genezis-core")"
web_file_count="$(find "${STAGING_DIR}/web" -type f | wc -l | tr -d ' ')"

migrations_json="$(
  cd "${STAGING_DIR}"
  find migrations -type f | LC_ALL=C sort | awk 'BEGIN{printf "["} NR>1{printf ","} {printf "\"%s\"", $0} END{printf "]"}'
)"
deploy_json="$(
  cd "${STAGING_DIR}"
  find deploy -type f | LC_ALL=C sort | awk 'BEGIN{printf "["} NR>1{printf ","} {printf "\"%s\"", $0} END{printf "]"}'
)"

cat >"${STAGING_DIR}/MANIFEST.json" <<EOF
{
  "format_version": 1,
  "release_version": "${VERSION}",
  "target": "x86_64-unknown-linux-gnu",
  "git_commit": "${git_commit}",
  "git_tree": "${git_tree}",
  "source_date_epoch": ${source_epoch},
  "built_at_utc": "${built_at_utc}",
  "stage": "FUNCTIONAL_TEST",
  "production_ready": false,
  "achieved_level": "NONE",
  "components": {
    "core_binary": {
      "path": "bin/genezis-core",
      "sha256": "${bin_sha256}"
    },
    "web_assets": {
      "root": "web",
      "file_count": ${web_file_count}
    },
    "migrations": ${migrations_json},
    "deploy": ${deploy_json}
  }
}
EOF

# Generate sorted SHA256SUMS for every packaged file including MANIFEST.json.
(
  cd "${STAGING_DIR}"
  find . -type f ! -name 'SHA256SUMS' | sed 's|^\./||' | LC_ALL=C sort | while IFS= read -r rel; do
    digest="$(sha256_file "${rel}")"
    printf '%s  %s\n' "${digest}" "${rel}"
  done >SHA256SUMS
)

mkdir -p "${OUT_DIR}"
OUT_DIR_ABS="$(cd "${OUT_DIR}" && pwd)"
ARCHIVE_NAME="genezis-release-${VERSION}-linux-x86_64.tar.gz"
ARCHIVE_PATH="${OUT_DIR_ABS}/${ARCHIVE_NAME}"

# Normalize staged permission bits independently of source umask/copied modes.
# Deploy shell scripts and the actual Core remain executable; data files do not.
find "${STAGING_DIR}" -type d -exec chmod 0755 {} +
find "${STAGING_DIR}" -type f -exec chmod 0644 {} +
find "${STAGING_DIR}" -type f -name '*.sh' -exec chmod 0755 {} +
chmod 0755 "${STAGING_DIR}/bin/genezis-core"

# Require the supported deterministic GNU tar path; no nondeterministic fallback.
# GNU format avoids variable PAX atime/ctime headers. Locale/order, uid/gid,
# modes and all member mtimes are fixed; gzip records neither name nor time.
tar_version="$(env -u TAR_OPTIONS -u POSIXLY_CORRECT tar --version)"
[[ "${tar_version}" == *"GNU tar"* ]] || fail "GNU tar required for deterministic packaging."
env -u TAR_OPTIONS -u POSIXLY_CORRECT tar \
  --format=gnu \
  --sort=name \
  --owner=0 \
  --group=0 \
  --numeric-owner \
  --mtime="@${source_epoch}" \
  -C "${STAGING_DIR}" \
  -cf - . | env -u GZIP gzip -n -9 >"${ARCHIVE_PATH}"

archive_sha256="$(sha256_file "${ARCHIVE_PATH}")"
printf '%s  %s\n' "${archive_sha256}" "${ARCHIVE_NAME}" >"${ARCHIVE_PATH}.sha256"

printf 'PACKAGED_OK: %s\n' "${ARCHIVE_PATH}"
printf 'SHA256: %s\n' "${archive_sha256}"
