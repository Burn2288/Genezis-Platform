#!/usr/bin/env python3
"""Bounded LIVE-ACTIVATION-01 runner (mock only, never VDS/live Telegram).

Protected functional-test-ci.yml calls: --repo PATH --output NEW_PATH
--schema DEV10_SQL --schema DEV11_SQL --run-once. Source pins come from
INPUT_SOURCE_COMMIT/INPUT_SOURCE_TREE or explicit --source/--tree. Only its
allowlisted RESULT_SUMMARY.json, functional.stdout.txt and sanitized PNGs are
public; raw child output, credentials and database state stay private/deleted.

Wave3 executable seam (not implemented/qualified by this Wave2 file):
* Build ONLY live_activation_security.rs and live_activation_functional.rs;
  execute each target once with --include-ignored --nocapture --test-threads=1.
* LIVE_ACT_{CORE_BIN,NODE_BIN,CHROME_BIN,REPO_ROOT,WORK_DIR,SCREENSHOT_DIR,
  E2E_SCRIPT,DB_DSN,PG_HOST,PG_PORT,PG_DB,PG_USER,PG_PASSWORD,PG_CA_PATH,
  SCHEMA_10,SCHEMA_11,RELEASE_ARCHIVE,SOURCE_COMMIT,SOURCE_TREE,
  PLATFORM_BOT_TOKEN,WEBHOOK_SECRET,OWNER_TELEGRAM_USER_ID} are private env.
  Tokens are generated disposable mock values; tests may write them ONLY into
  their private fixture secret files with strict ownership/modes, never output.
* Functional target owns the connected fixture: loopback mock Bot API, genuine
  release Core in pilot WITHOUT session adapter, and Node invocation of absolute
  LIVE_ACT_E2E_SCRIPT (live_activation_browser.mjs). No second browser journey.
  It must stop Core/mock/browser on completion. Parent also kills its process
  group and removes its own disposable TLS-PG container and private directory.
* Functional stdout must contain exactly one LIVE_ACT_CRITERION_01=PASS through
  10=PASS and one LIVE_ACT_MATRIX_JSON=<JSON>. Matrix schema is exactly:
  {criteria:{"1":"PASS",...,"10":"PASS"}, stage:"FUNCTIONAL_TEST",
   production_ready:false, achieved_level:"NONE",
   audit_2:"NOT_REQUIRED_FOR_FUNCTIONAL_TEST", TELEGRAM_LIVE_GUI_NOT_RUN:true,
   observation_mode:"OBSERVED_ONLY", "FC-PLAN-PAYMENTS":"PROPOSED",
   billing_payments_enabled:false, GUI_NOT_RUN:false, mock_bot_api:true,
   core_mode:"pilot", release_core:true, session_adapter:false, cleanup_ok:true}.
  Wave3 assertions, not this runner, supply domain/browser evidence. Exit0 alone
  or zero tests/omitted matrix/omitted screenshots NEVER yields functional PASS.

--release-only uses the SAME fresh locked release/web build and S7 packager,
then verifies the actual ELF, complete archive/checksums/source binding, secrets
and deterministic source-epoch timestamp. It is not a functional-test result.
Packager ownership transferred to physical Stream4 by approved L01-B03. The
source-epoch check remains mandatory; packaging determinism is not binary
reproducibility and neither is evidence of live Telegram or a passed E2E run.
"""
import argparse
import datetime
import hashlib
import importlib.util
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import secrets
import shutil
import signal
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.parse
import uuid

sys.dont_write_bytecode = True
CRITERIA = tuple(str(i) for i in range(1, 11))
WAVE3 = (
    'crates/runtime/tests/live_activation_security.rs',
    'crates/runtime/tests/live_activation_functional.rs',
    'docs/development/LIVE-ACTIVATION-01/live_activation_browser.mjs',
)
INVARIANTS = {
    'stage': 'FUNCTIONAL_TEST', 'production_ready': False, 'achieved_level': 'NONE',
    'audit_2': 'NOT_REQUIRED_FOR_FUNCTIONAL_TEST', 'TELEGRAM_LIVE_GUI_NOT_RUN': True,
    'observation_mode': 'OBSERVED_ONLY', 'FC-PLAN-PAYMENTS': 'PROPOSED',
    'billing_payments_enabled': False,
}
# Published machine-readable contract: --print-contract never inspects secrets,
# starts a process, builds, or executes tests. Wave3 consumes this exact set.
ENV_CONTRACT = {
    'CORE_BIN': 'fresh real release genezis-core, built without isolated feature',
    'NODE_BIN': 'checksum-pinned Node22.14.0 executable',
    'CHROME_BIN': 'installed headless Chromium executable',
    'REPO_ROOT': 'exact clean Source checkout',
    'WORK_DIR': 'private empty fixture directory; Wave3 owns fixture lifecycle',
    'SCREENSHOT_DIR': 'private raw PNG output,1..20 bounded safe-named images',
    'E2E_SCRIPT': 'absolute live_activation_browser.mjs; functional target invokes Node once',
    'DB_DSN': 'private disposable TLS verify-full PostgreSQL DSN; never print',
    'PG_HOST': '127.0.0.1', 'PG_PORT': 'random loopback-only published test port',
    'PG_DB': 'liveact_core', 'PG_USER': 'postgres',
    'PG_PASSWORD': 'random private test credential; never print',
    'PG_CA_PATH': 'private disposable CA certificate path',
    'SCHEMA_10': 'verified supplied isolated Identity SQL path',
    'SCHEMA_11': 'verified supplied isolated MFA SQL path',
    'RELEASE_ARCHIVE': 'verified actual package path, kept private for criterion09',
    'SOURCE_COMMIT': 'exact40hex reviewed commit', 'SOURCE_TREE': 'exact40hex reviewed tree',
    'PLATFORM_BOT_TOKEN': 'generated disposable mock token; never print/use with Telegram',
    'WEBHOOK_SECRET': 'generated disposable mock webhook secret; never print',
    'OWNER_TELEGRAM_USER_ID': '10001, synthetic configured-owner fixture only',
}


def expected_matrix():
    return dict(INVARIANTS, criteria={k: 'PASS' for k in CRITERIA}, GUI_NOT_RUN=False,
                mock_bot_api=True, core_mode='pilot', release_core=True,
                session_adapter=False, cleanup_ok=True)


def public_contract():
    return dict(schema='LIVE_ACT_RUNNER_CONTRACT_V1', env_prefix='LIVE_ACT_',
                env=ENV_CONTRACT, expected_matrix=expected_matrix(),
                cli=['--repo', '--output', '--schema', '--schema', '--run-once'],
                pin_inputs=['--source/INPUT_SOURCE_COMMIT', '--tree/INPUT_SOURCE_TREE'],
                marker_format='LIVE_ACT_CRITERION_01..10=PASS, one of each',
                matrix_format='LIVE_ACT_MATRIX_JSON=<exact closed matrix object>',
                execution='security target then functional target, each once; browser launched by functional target',
                schema_application='Wave3 fixture applies supplied SQL paths through its genuine Core setup',
                browser_fixture='Wave3 functional owner supplies dynamic loopback URL/private signed initData to its browser child; never stdout',
                public_files=['RESULT_SUMMARY.json', 'functional.stdout.txt', 'screenshots/*.png'],
                missing_inputs='FAILED, all criteria SKIPPED, exit1; never fixture PASS')


SENSITIVE = re.compile(
    rb'(?:postgres(?:ql)?://|-----BEGIN [A-Z0-9 ]*PRIVATE KEY|'
    rb'gh[pousr]_[A-Za-z0-9_]{20,}|github_pat_[A-Za-z0-9_]{20,}|'
    rb'[0-9]{8,12}:AA[A-Za-z0-9_-]{30,}|'
    rb'(?i:authorization\s*:\s*bearer|set-cookie\s*:|cookie\s*:))'
)
# Compiled HTTP/SQL code legitimately contains header/protocol literals. For
# archive members, detect credential VALUES/material rather than bare labels.
ARTIFACT_SECRET = re.compile(
    rb'(?:gh[pousr]_[A-Za-z0-9_]{20,}|github_pat_[A-Za-z0-9_]{20,}|'
    rb'[0-9]{8,12}:AA[A-Za-z0-9_-]{30,}|'
    rb'TUNNEL_TOKEN=[A-Za-z0-9._=-]{20,}|'
    rb'-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----\r?\n[A-Za-z0-9+/=\r\n]{64,}|'
    rb"postgres(?:ql)?://[^\s\"'<>:]+:[^\s\"'<>@]+@)"
)
def artifact_secret_present(data):
    """Scan every member; distinguish a shell password reference from a value."""
    for match in ARTIFACT_SECRET.finditer(data):
        if match.group().startswith((b'postgres://', b'postgresql://')):
            # Accept a reference only as the ENTIRE password in a complete,
            # shell assignment. Literal/mixed passwords, bare DSNs
            # and compiled strings spanning NUL remain credential findings.
            start = data.rfind(b'\n', 0, match.start()) + 1
            end = data.find(b'\n', match.end())
            if end < 0:
                end = len(data)
            line = data[start:end]
            assignment = re.fullmatch(
                rb'[ \t]*(?:export[ \t]+)?[A-Za-z_][A-Za-z0-9_]*=(?P<quote>"?)'
                rb'postgres(?:ql)?://([^\x00-\x20\x7f"<>:@/?#]+):'
                rb'(\$\{[A-Za-z_][A-Za-z0-9_]*\}|\$[A-Za-z_][A-Za-z0-9_]*)'
                rb'@[^\x00-\x20\x7f"`]+(?P=quote)[ \t]*', line,
            )
            if assignment and line.find(b'postgres') == match.start() - start:
                continue
        return True
    return False


SECRET_NAME = re.compile(
    r'(?i)(?:\.env(?:\..*)?|.*\.(?:env|pem|key|p12|pfx)|id_rsa.*|id_ed25519.*|'
    r'platform_bot_token|platform_webhook_secret|owner_telegram_user_id|'
    r'credentials\.json|secrets\.json)\Z'
)


class Failure(Exception):
    """Fixed safe code only. Never stringify a child exception or command output."""


def require(ok, code):
    if not ok:
        raise Failure(code)


def strict_json(raw):
    def pairs(items):
        out = {}
        for key, value in items:
            require(key not in out, 'duplicate_json_key')
            out[key] = value
        return out
    def constant(_):
        raise Failure('nonfinite_json')
    return json.loads(raw, object_pairs_hook=pairs, parse_constant=constant)


def sensitive(raw, values=()):
    return bool(SENSITIVE.search(raw)) or any(value and value in raw for value in values)


def regular(path):
    require(path.is_file() and not path.is_symlink(), 'missing_or_unsafe_input')
    for parent in path.parents:
        require(not parent.is_symlink(), 'symlink_input_parent')
    return path


def git(repo, *args):
    proc = subprocess.run(['git', '-C', str(repo), *args], capture_output=True, timeout=30)
    require(proc.returncode == 0, 'git_failed')
    return proc.stdout.decode('ascii').strip()


def provenance(repo, source, tree):
    require(bool(re.fullmatch('[0-9a-f]{40}', source or '')), 'missing_source_pin')
    require(bool(re.fullmatch('[0-9a-f]{40}', tree or '')), 'missing_tree_pin')
    require(git(repo, 'rev-parse', 'HEAD') == source, 'source_mismatch')
    require(git(repo, 'rev-parse', 'HEAD^{tree}') == tree, 'tree_mismatch')
    require(not git(repo, 'status', '--porcelain'), 'dirty_checkout')


def elf_x86_64(raw):
    return (len(raw) >= 64 and raw[:4] == b'\x7fELF' and raw[4:6] == b'\x02\x01'
            and struct.unpack_from('<H', raw, 18)[0] == 62)


def verify_archive(archive, repo, source, tree):
    """Read-only bounded validation: never extract an untrusted release archive."""
    regular(archive)
    require(archive.stat().st_size <= 256 * 1024 * 1024, 'archive_too_large')
    regular(Path(str(archive) + '.sha256'))
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    require(Path(str(archive) + '.sha256').read_text().strip() ==
            digest + '  ' + archive.name, 'archive_checksum_mismatch')
    contents = {}
    total = 0
    with tarfile.open(archive, 'r:gz') as bundle:
        for member in bundle:
            name = member.name.removeprefix('./')
            if name in ('', '.') and member.isdir():
                continue
            parts = PurePosixPath(name).parts
            require(parts and not name.startswith('/') and '\\' not in name
                    and not any(p in ('.', '..') for p in parts)
                    and not any(ord(c) < 32 for c in name), 'unsafe_archive_path')
            require(parts[0] in ('bin', 'web', 'migrations', 'deploy', 'MANIFEST.json',
                                 'SHA256SUMS'), 'unexpected_archive_root')
            require(not any(SECRET_NAME.fullmatch(p) for p in parts), 'secret_archive_name')
            if member.isdir():
                continue
            require(member.isfile() and name not in contents, 'unsafe_archive_member')
            total += member.size
            require(member.size <= 256 * 1024 * 1024 and total <= 512 * 1024 * 1024
                    and len(contents) < 10000, 'archive_content_limit')
            stream = bundle.extractfile(member)
            require(stream is not None, 'unreadable_archive_member')
            data = stream.read(member.size + 1)
            require(len(data) == member.size, 'archive_member_size_mismatch')
            require(not artifact_secret_present(data), 'secret_archive_content')
            contents[name] = data
    required = {'MANIFEST.json', 'SHA256SUMS', 'bin/genezis-core', 'web/index.html'}
    require(required <= contents.keys(), 'archive_component_missing')
    require(any(n.startswith('migrations/') and n.endswith('.sql') for n in contents),
            'archive_migrations_missing')
    require(any(n.startswith('deploy/vds/') for n in contents), 'archive_deploy_missing')
    require(not any(n.endswith('.map') for n in contents), 'release_sourcemap')
    require(elf_x86_64(contents['bin/genezis-core']), 'release_not_x86_64_elf')
    for required_file in ('deploy/vds/genezis-core.service', 'deploy/vds/genezis-cloudflared.service',
                          'deploy/vds/docker-compose.pg.yml', 'deploy/vds/config.pilot.json'):
        require(required_file in contents, 'release_isolation_asset_missing')
    core_unit = contents['deploy/vds/genezis-core.service'].decode('utf-8')
    tunnel_unit = contents['deploy/vds/genezis-cloudflared.service'].decode('utf-8')
    pg_config = contents['deploy/vds/docker-compose.pg.yml'].decode('utf-8')
    require('--listen 127.0.0.1:18080' in core_unit and '--functional-session-adapter' not in core_unit,
            'release_core_isolation_mismatch')
    require('127.0.0.1:55433:5432' in pg_config and '172.30.0.0/24' in pg_config,
            'release_pg_isolation_mismatch')
    require(re.search(r'^(?:Alias|Conflicts|Requires|PartOf)=.*\bcloudflared\.service\b',
                      tunnel_unit, re.M) is None and 'SyslogIdentifier=genezis-cloudflared' in tunnel_unit,
            'release_tunnel_isolation_mismatch')
    pilot_config = strict_json(contents['deploy/vds/config.pilot.json'])
    require(pilot_config.get('environment') == 'pilot' and
            pilot_config.get('ingress_bind') == '127.0.0.1:18080', 'release_pilot_config_mismatch')

    checksums = {}
    for line in contents['SHA256SUMS'].decode('utf-8').splitlines():
        require(bool(re.fullmatch(r'[0-9a-f]{64}  [^\r\n]+', line)), 'invalid_checksum_line')
        sha, name = line.split('  ', 1)
        require(name not in checksums, 'duplicate_checksum')
        checksums[name] = sha
    require(set(checksums) == set(contents) - {'SHA256SUMS'}, 'checksum_inventory_mismatch')
    for name, sha in checksums.items():
        require(hashlib.sha256(contents[name]).hexdigest() == sha, 'member_checksum_mismatch')
    manifest = strict_json(contents['MANIFEST.json'])
    require(manifest.get('git_commit') == source and manifest.get('git_tree') == tree and
            git(repo, 'rev-parse', source + '^{tree}') == tree, 'manifest_source_mismatch')
    require(manifest.get('target') == 'x86_64-unknown-linux-gnu'
            and manifest.get('stage') == 'FUNCTIONAL_TEST'
            and manifest.get('production_ready') is False
            and manifest.get('achieved_level') == 'NONE', 'manifest_boundary_mismatch')
    components = manifest.get('components', {})
    require(components.get('core_binary', {}).get('path') == 'bin/genezis-core' and
            components.get('core_binary', {}).get('sha256') == checksums['bin/genezis-core'],
            'manifest_binary_mismatch')
    require(components.get('web_assets', {}).get('root') == 'web' and
            components.get('web_assets', {}).get('file_count') ==
            len([name for name in contents if name.startswith('web/')]), 'manifest_web_mismatch')
    for component in ('migrations', 'deploy'):
        require(sorted(components.get(component, [])) ==
                sorted(name for name in contents if name.startswith(component + '/')),
                'manifest_inventory_mismatch')
    epoch = int(git(repo, 'show', '-s', '--format=%ct', source))
    require(type(manifest.get('source_date_epoch')) is int and
            manifest['source_date_epoch'] == epoch, 'manifest_epoch_mismatch')
    expected_time = datetime.datetime.fromtimestamp(epoch, datetime.timezone.utc).strftime(
        '%Y-%m-%dT%H:%M:%SZ')
    require(manifest.get('built_at_utc') == expected_time, 'packager_nondeterministic_timestamp')
    return dict(source=source, tree=tree, archive=archive.name, sha256=digest,
                file_count=len(contents), target='x86_64-unknown-linux-gnu',
                build_host='ubuntu-24.04-x86_64', **INVARIANTS)


def validate_matrix(stdout):
    require(len(stdout) <= 1024 * 1024, 'functional_output_limit')
    markers = [line.rstrip(b'\r') for line in stdout.splitlines()
               if line.startswith(b'LIVE_ACT_CRITERION_')]
    require(sorted(markers) == [f'LIVE_ACT_CRITERION_{i:02}=PASS'.encode() for i in range(1, 11)],
            'missing_or_duplicate_criteria')
    lines = re.findall(rb'^LIVE_ACT_MATRIX_JSON=(.+)\r?$', stdout, re.M)
    require(len(lines) == 1 and len(lines[0]) < 16384, 'missing_or_duplicate_matrix')
    matrix = strict_json(lines[0])
    expected = expected_matrix()
    require(type(matrix) is dict and matrix.keys() == expected.keys(), 'matrix_fields_mismatch')
    # Python equality treats False==0; demand exact JSON types as well.
    for key, value in expected.items():
        require(type(matrix[key]) is type(value) and matrix[key] == value,
                'matrix_assertion_failed')
    return expected


# Closed protocol: only these exact stderr lines can affect failure_class.
# No captured text, regex group, FixtureError body or context is published.
DIAGNOSTIC_PHASES = (
    'namespace_mount',
    'namespace_etc',
    'namespace_inputs',
    'namespace_target',
    'namespace_collect',
    'prepare_namespace',
    'prepare_database',
    'prepare_tools',
    'prepare_external',
    'prepare_mock',
    'prepare_release',
    'prepare_pilot',
    'prepare_legacy_base',
    'prepare_config',
    'prepare_resolver',
    'prepare_verifier_mounts',
    'prepare_signed_apply',
    'prepare_recovery',
    'prepare_core_start',
    'prepare_core_ready',
    'prepare_webapp_wire',
    'prepare_complete',
    'sec_prepare',
    'sec_reviewer',
    'sec_webhook',
    'sec_webapp_replay',
    'sec_oidc_trust',
    'sec_request_boundary',
    'sec_factor_review',
    'sec_byob_scope',
    'sec_provider_outcome',
    'sec_secret_outputs',
    'sec_cleanup',
    'functional_prepare',
    'functional_scenario',
    'functional_cleanup',
)
DIAGNOSTIC_FAILURES = {
    ("LIVE_ACT_PHASE=" + phase).encode(): "live_act_" + phase
    for phase in DIAGNOSTIC_PHASES
}

def target_failure_class(stderr):
    failure = "live_act_namespace_entry"
    for line in stderr.splitlines():
        if line in DIAGNOSTIC_FAILURES:
            failure = DIAGNOSTIC_FAILURES[line]
    return failure


class Commands:
    def __init__(self, repo, private, env):
        self.repo, self.private, self.env = repo, private, env
        self.steps = []
        self.stage, self.last_exit = 'preflight', None
        self.deadline = time.monotonic() + 2100

    def call(self, stage, argv, *, timeout=120, data=None, check=True, env=None, cwd=None):
        self.stage, self.last_exit = stage, None
        index = len(self.steps)
        started = time.monotonic()
        timeout = min(timeout, max(0, self.deadline - started))
        require(timeout > 0, 'runner_deadline')
        out, err = self.private / f'{index}.out', self.private / f'{index}.err'
        with out.open('wb') as stdout, err.open('wb') as stderr:
            process = subprocess.Popen(argv, cwd=cwd or self.repo, env=env or self.env,
                                       stdin=subprocess.PIPE, stdout=stdout, stderr=stderr,
                                       start_new_session=True)
            try:
                if data:
                    process.stdin.write(data)
                process.stdin.close()
                while process.poll() is None:
                    require(time.monotonic() - started < timeout, 'command_timeout')
                    require(out.stat().st_size + err.stat().st_size <= 32 * 1024 * 1024,
                            'command_output_limit')
                    time.sleep(0.1)
                self.last_exit = process.returncode
            finally:
                # Also reap any Core/mock/Chromium descendants after parent exit.
                try:
                    os.killpg(process.pid, signal.SIGTERM)
                    if process.poll() is None:
                        process.wait(timeout=3)
                except ProcessLookupError:
                    pass
                except subprocess.TimeoutExpired:
                    pass
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                process.wait(timeout=5)
                self.steps.append(dict(stage=stage, exit=process.returncode,
                                       elapsed_ms=int((time.monotonic() - started) * 1000)))
        if check and self.last_exit != 0:
            if stage in ('live_activation_security', 'live_activation_functional'):
                raise Failure(target_failure_class(err.read_bytes()))
            raise Failure('command_failed')
        return self.last_exit, out.read_bytes(), err.read_bytes()


def stage_screenshots(helpers, raw, output):
    require(raw.is_dir() and not raw.is_symlink(), 'browser_screenshots_missing')
    entries = sorted(raw.iterdir())
    require(1 <= len(entries) <= 20, 'screenshot_count_invalid')
    staged, total = [], 0
    for path in entries:
        regular(path)
        require(re.fullmatch('[a-z0-9_-]{1,64}\\.png', path.name) is not None,
                'screenshot_filename_invalid')
        require(path.stat().st_size <= 2 * 1024 * 1024, 'screenshot_too_large')
        clean, meta = helpers.validate_and_strip_png_bytes(path.read_bytes(), path.name, 100, 100)
        total += len(clean)
        require(total <= 20 * 1024 * 1024, 'screenshots_total_limit')
        staged.append((path.name, clean, meta))
    output.mkdir()
    for name, clean, _ in staged:
        (output / name).write_bytes(clean)
    return [meta for _, _, meta in staged]


def historical_utilities(repo):
    # Read-only reuse of accepted Node checksum/PNG validation helpers. Never run
    # the historical runner or any historical qualification suite.
    path = regular(repo / 'docs/development/DEV-36/run_functional.py')
    spec = importlib.util.spec_from_file_location('liveact_existing_utilities', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def schema_inputs(repo, schemas):
    expected = [repo / f'docs/development/DEV-{n}/migrations/001_isolated_{name}.sql'
                for n, name in ((10, 'identity_session'), (11, 'mfa'))]
    require(len(schemas) == 2 and {p.resolve() for p in schemas} == set(expected),
            'schema_inputs_mismatch')
    return [regular(p) for p in expected]


def platform_check():
    require(sys.platform == 'linux' and platform.machine() == 'x86_64', 'linux_x86_64_required')
    release = Path('/etc/os-release').read_text()
    require(re.search(r'^ID=ubuntu$', release, re.M) is not None and
            re.search(r'^VERSION_ID="24\.04"$', release, re.M) is not None,
            'ubuntu_24_04_required')


def build_release(repo, private, env, commands, helpers, source, tree):
    platform_check()
    node_dir, node, npm, _ = helpers.ensure_pinned_node(private)
    env['PATH'] = str(node_dir) + os.pathsep + env.get('PATH', '')
    require(commands.call('node-version', [str(node), '--version'])[1].strip() == b'v22.14.0',
            'node_version_mismatch')
    require(commands.call('rust-version', ['rustc', '+1.85.0', '--version'])[1]
            .startswith(b'rustc 1.85.0 '), 'rust_version_mismatch')
    commands.call('mini-app-lock', [str(npm), 'ci', '--engine-strict'],
                  cwd=repo / 'apps/mini-app', timeout=300)
    commands.call('mini-app-build', [str(npm), 'run', 'build'],
                  cwd=repo / 'apps/mini-app', timeout=300)
    helpers.verify_mini_app_dist(repo / 'apps/mini-app/dist')
    commands.call('release-core-build', ['cargo', '+1.85.0', 'build', '--locked', '--release',
                  '--bin', 'genezis-core'], timeout=1200)
    core = regular(private / 'target/release/genezis-core')
    with core.open('rb') as binary:
        require(elf_x86_64(binary.read(64)), 'built_core_not_x86_64_elf')
    commands.call('release-package', ['bash', str(repo / 'scripts/release/package_linux_x86_64.sh'),
                  '--version', 'live01-' + source[:12], '--binary', str(core),
                  '--web-dir', str(repo / 'apps/mini-app/dist'), '--out-dir', str(private / 'release')],
                  timeout=180)
    archive = private / 'release' / f'genezis-release-live01-{source[:12]}-linux-x86_64.tar.gz'
    commands.stage = 'release-verification'
    proof = verify_archive(archive, repo, source, tree)
    provenance(repo, source, tree)
    return core, node, archive, proof


def tls_pg(commands, private, containers):
    name = 'liveact-pg-' + uuid.uuid4().hex[:12]
    commands.call('tls-ca', ['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes',
                  '-keyout', str(private / 'ca.key'), '-out', str(private / 'ca.crt'),
                  '-days', '1', '-subj', '/CN=LIVEACT isolated test CA'])
    commands.call('tls-leaf', ['openssl', 'req', '-newkey', 'rsa:2048', '-nodes',
                  '-keyout', str(private / 'server.key'), '-out', str(private / 'server.csr'),
                  '-subj', '/CN=localhost'])
    (private / 'extensions').write_text('subjectAltName=DNS:localhost,IP:127.0.0.1\n'
                                      'extendedKeyUsage=serverAuth\n')
    commands.call('tls-sign', ['openssl', 'x509', '-req', '-in', str(private / 'server.csr'),
                  '-CA', str(private / 'ca.crt'), '-CAkey', str(private / 'ca.key'),
                  '-CAcreateserial', '-out', str(private / 'server.crt'), '-days', '1',
                  '-extfile', str(private / 'extensions')])
    # Register ownership BEFORE docker create, so timeout still attempts cleanup.
    containers.append(name)
    commands.call('pg-create', ['docker', 'create', '--name', name,
                  '--tmpfs', '/var/lib/postgresql/data', '-p', '127.0.0.1:0:5432',
                  '-e', 'POSTGRES_HOST_AUTH_METHOD=trust', 'postgres:16.8-alpine', 'sh', '-c',
                  'chown postgres:postgres /tmp/server.key /tmp/server.crt; '
                  'chmod 600 /tmp/server.key; exec docker-entrypoint.sh postgres '
                  '-c ssl=on -c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key'],
                  timeout=180)
    for filename in ('server.key', 'server.crt'):
        commands.call('pg-copy', ['docker', 'cp', str(private / filename), name + ':/tmp/' + filename])
    commands.call('pg-start', ['docker', 'start', name])
    ready = False
    for _ in range(50):
        if commands.call('pg-ready', ['docker', 'exec', name, 'pg_isready', '-h', '127.0.0.1',
                         '-U', 'postgres'], check=False)[0] == 0:
            ready = True
            break
        time.sleep(0.2)
    require(ready, 'pg_not_ready')
    port_raw = commands.call('pg-port', ['docker', 'port', name, '5432/tcp'])[1].strip()
    match = re.fullmatch(rb'127\.0\.0\.1:([0-9]{1,5})', port_raw)
    require(match is not None, 'pg_not_loopback')
    port = match[1].decode()
    password = secrets.token_urlsafe(24)
    commands.call('pg-init', ['docker', 'exec', '-i', name, 'psql', '-X', '-v',
                  'ON_ERROR_STOP=1', '-U', 'postgres'],
                  data=(f"ALTER USER postgres PASSWORD '{password}';\n"
                        'CREATE DATABASE liveact_core;\n').encode())
    dsn = (f'postgresql://postgres:{password}@127.0.0.1:{port}/liveact_core?'
           f'sslmode=verify-full&sslrootcert={urllib.parse.quote(str(private / "ca.crt"))}')
    return dict(PG_HOST='127.0.0.1', PG_PORT=port, PG_DB='liveact_core', PG_USER='postgres',
                PG_PASSWORD=password, PG_CA_PATH=str(private / 'ca.crt'), DB_DSN=dsn)


def fixture_namespace(commands, private):
    """Explicit disposable-only privilege preflight; never a product-ready flag."""
    prefix = [] if os.geteuid() == 0 else ['sudo', '-n']
    require(not prefix or shutil.which('sudo') is not None, 'fixture_namespace_sudo_unavailable')
    require(shutil.which('unshare') is not None and shutil.which('mount') is not None
            and shutil.which('setpriv') is not None,
            'fixture_namespace_tools_unavailable')
    code, _, _ = commands.call('fixture-namespace-preflight', prefix +
        ['unshare', '--mount', '--pid', '--fork', '--kill-child=SIGKILL', '--mount-proc',
         'sh', '-ec', 'mount --make-rprivate /; setpriv --reuid=10001 --regid=10001 --clear-groups --inh-caps=+dac_read_search --ambient-caps=+dac_read_search true'], check=False, timeout=30)
    require(code == 0, 'fixture_namespace_cap_sys_admin_unavailable')
    root = Path('/run/liveact-' + uuid.uuid4().hex[:16])
    script = private / 'fixture-namespace.sh'
    # Positional arguments are public paths/UID only. All 22 private values stay
    # in the preserved process environment, never interpolated into shell/argv.
    script.write_text(r'''#!/bin/sh
set -eu
binary="$1"; host_work="$2"; host_shots="$3"; root="$4"; target="$5"; collector_uid="$6"
umask 077
printf 'LIVE_ACT_PHASE=namespace_mount\n' >&2
mount --make-rprivate /
mkdir -m 0711 "$root"
mount -t tmpfs -o mode=0711,nosuid,nodev tmpfs "$root"
cp -L /etc/ssl/openssl.cnf "$root/openssl.cnf"
if [ -d /etc/fonts ]; then cp -a /etc/fonts "$root/fonts"; fi
# Mask only this owned mount namespace's /etc, never edit host /etc/VDS.
printf 'LIVE_ACT_PHASE=namespace_etc\n' >&2
mount -t tmpfs -o mode=0755,nosuid,nodev tmpfs /etc
mkdir -m 0755 /etc/ssl
cp "$root/openssl.cnf" /etc/ssl/openssl.cnf
# Public OpenSSL configuration must remain readable by dropped UID10001.
# cp under umask077 otherwise creates root0600 and Node exits before mock CLI.
chmod 0644 /etc/ssl/openssl.cnf
if [ -d "$root/fonts" ]; then cp -a "$root/fonts" /etc/fonts; fi
printf '127.0.0.1 localhost\n::1 localhost\n' > /etc/hosts
printf 'hosts: files dns\npasswd: files\ngroup: files\n' > /etc/nsswitch.conf
printf 'root:x:0:0:fixture:/nonexistent:/bin/false\ngenezis:x:10001:10001:fixture:/nonexistent:/bin/false\n' > /etc/passwd
printf 'root:x:0:\ngenezis:x:10001:\n' > /etc/group
printf 'LIVE_ACT_PHASE=namespace_inputs\n' >&2
mkdir -m 0755 "$root/work" "$root/screenshots"
mkdir -m 0700 "$root/tmp"
# Standard process temporary files (Chromium profile/Node) stay on owned tmpfs.
export TMPDIR="$root/tmp"
export LIVE_ACT_WORK_DIR="$root/work"
export LIVE_ACT_SCREENSHOT_DIR="$root/screenshots"
if [ "$target" = live_activation_functional ] && [ -f "$host_work/security-result.json" ] && [ ! -L "$host_work/security-result.json" ]; then
    cp "$host_work/security-result.json" "$root/work/security-result.json"
    chmod 0600 "$root/work/security-result.json"
fi
printf 'LIVE_ACT_PHASE=namespace_target\n' >&2
set +e
"$binary" --include-ignored --nocapture --test-threads=1
result=$?
set -e
# A failed target keeps its last inner phase; successful targets may then fail collection.
if [ "$result" -eq 0 ]; then printf 'LIVE_ACT_PHASE=namespace_collect\n' >&2; fi
# Only closed source-bound security receipt and bounded PNGs may cross back.
if [ "$result" -eq 0 ] && [ "$target" = live_activation_security ] && [ -f "$root/work/security-result.json" ] && [ ! -L "$root/work/security-result.json" ]; then
    test "$(wc -c < "$root/work/security-result.json")" -le 65536
    cp "$root/work/security-result.json" "$host_work/security-result.json"
    chmod 0600 "$host_work/security-result.json"
    chown "$collector_uid" "$host_work/security-result.json"
fi
if [ "$result" -eq 0 ] && [ "$target" = live_activation_functional ]; then
    count=0
    for shot in "$root/screenshots"/*.png; do
        [ -f "$shot" ] && [ ! -L "$shot" ] || continue
        count=$((count+1)); test "$count" -le 20
        test "$(wc -c < "$shot")" -le 2097152
        name="${shot##*/}"
        cp "$shot" "$host_shots/$name"
        chmod 0600 "$host_shots/$name"
        chown "$collector_uid" "$host_shots/$name"
    done
fi
exit "$result"
''')
    script.chmod(0o700)
    return dict(prefix=prefix, root=root, script=script)


def namespace_target(namespace, binary, target, work, shots):
    preserve = ','.join('LIVE_ACT_' + name for name in ENV_CONTRACT)
    prefix = namespace['prefix']
    if prefix:
        prefix = prefix + ['--preserve-env=' + preserve]
    return prefix + ['unshare', '--mount', '--pid', '--fork', '--kill-child=SIGKILL',
                     '--mount-proc', 'sh', str(namespace['script']), str(binary),
                     str(work), str(shots), str(namespace['root']), target, str(os.getuid())]


def test_binary(raw, target):
    found = []
    for line in raw.splitlines():
        try:
            record = json.loads(line)
        except (ValueError, UnicodeDecodeError):
            continue
        if record.get('reason') == 'compiler-artifact' and record.get('target', {}).get('name') == target:
            if record.get('executable') and record.get('profile', {}).get('test') is True:
                found.append(record['executable'])
    require(len(set(found)) == 1, 'test_binary_missing_or_ambiguous')
    return regular(Path(found[0]))


def execute(repo, output, schemas, source, tree, release_only):
    require(not output.exists() and not output.is_symlink(), 'output_exists_preserve_attempt')
    for parent in output.parents:
        require(not parent.is_symlink(), 'output_symlink_parent')
    require(not output.is_relative_to(repo), 'output_must_be_outside_checkout')
    output.mkdir(parents=True, mode=0o700)
    summary = dict(status='FAILED', source=git(repo, 'rev-parse', 'HEAD'),
                   tree=git(repo, 'rev-parse', 'HEAD^{tree}'), criteria={k: 'SKIPPED' for k in CRITERIA},
                   cleanup_ok=False, production_ready=False, achieved_level='NONE',
                   build_exit=None, test_exit=None, GUI_NOT_RUN=True,
                   failed_stage='preflight', failure_class=None)
    containers, steps, matrix = [], [], None
    namespace = None
    success, cleanup_ok = False, True
    old_umask = os.umask(0o077)
    private = Path(tempfile.mkdtemp(prefix='liveact-private-'))
    env = dict(os.environ, CARGO_TARGET_DIR=str(private / 'target'), CARGO_INCREMENTAL='0',
               PYTHONDONTWRITEBYTECODE='1', RUSTUP_TOOLCHAIN='1.85.0')
    for key in ('RUSTFLAGS', 'RUSTDOCFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER',
                'PYTHONPATH', 'PYTHONOPTIMIZE', 'ALLOW_NON_ELF', 'CORE_BIN', 'WEB_DIR',
                'MIGRATIONS_DIR', 'DEPLOY_DIR', 'OUT_DIR', 'RELEASE_VERSION'):
        env.pop(key, None)
    commands = Commands(repo, private, env)
    try:
        provenance(repo, source, tree)
        if not release_only:
            require(all((repo / name).is_file() and not (repo / name).is_symlink()
                        for name in WAVE3), 'missing_wave3_inputs')
            schema10, schema11 = schema_inputs(repo, schemas)
        env['SOURCE_DATE_EPOCH'] = git(repo, 'show', '-s', '--format=%ct', source)
        helpers = historical_utilities(repo)
        core, node, archive, proof = build_release(repo, private, env, commands, helpers, source, tree)
        summary['build_exit'] = 0
        if release_only:
            for path in (archive, Path(str(archive) + '.sha256')):
                shutil.copyfile(path, output / path.name)
            (output / 'RELEASE_VERIFICATION.json').write_text(json.dumps(proof, sort_keys=True) + '\n')
            summary['status'] = 'RELEASE_PACKAGE_VERIFIED'
        else:
            built = commands.call('test-build', ['cargo', '+1.85.0', 'test', '--locked', '--no-run',
                '-p', 'genezis-runtime', '--test', 'live_activation_security', '--test',
                'live_activation_functional', '--features', 'dev07-isolated-harness',
                '--message-format=json'], timeout=900)[1]
            chrome = helpers.locate_chromium()
            namespace = fixture_namespace(commands, private)
            pg = tls_pg(commands, private, containers)
            work, shots = private / 'work', private / 'raw-screenshots'
            work.mkdir()
            shots.mkdir()
            values = dict(pg, CORE_BIN=str(core), NODE_BIN=str(node), CHROME_BIN=str(chrome),
                REPO_ROOT=str(repo), WORK_DIR=str(work), SCREENSHOT_DIR=str(shots),
                E2E_SCRIPT=str(repo / WAVE3[2]), SCHEMA_10=str(schema10), SCHEMA_11=str(schema11),
                RELEASE_ARCHIVE=str(archive), SOURCE_COMMIT=source, SOURCE_TREE=tree,
                PLATFORM_BOT_TOKEN='123456789:AA' + secrets.token_urlsafe(32),
                WEBHOOK_SECRET=secrets.token_urlsafe(32), OWNER_TELEGRAM_USER_ID='10001')
            require(values.keys() == ENV_CONTRACT.keys(), 'runner_env_contract_drift')
            test_env = dict(env, **{'LIVE_ACT_' + k: v for k, v in values.items()})
            for target in ('live_activation_security', 'live_activation_functional'):
                binary = test_binary(built, target)
                _, stdout, stderr = commands.call(target, namespace_target(namespace, binary, target, work, shots),
                    env=test_env, timeout=600)
                summary['test_exit'] = 0
                require(not sensitive(stdout + stderr, [values[k].encode() for k in
                        ('PG_PASSWORD', 'DB_DSN', 'PLATFORM_BOT_TOKEN', 'WEBHOOK_SECRET')]), 'private_test_output_detected')
                require(re.search(rb'test result: ok\. [1-9][0-9]* passed; 0 failed;', stdout)
                        is not None, 'empty_or_failed_test_target')
                if target == 'live_activation_functional':
                    matrix = validate_matrix(stdout)
                commands.call('fixture-namespace-mountpoint-cleanup',
                              namespace['prefix'] + ['rmdir', str(namespace['root'])], timeout=15)
            # Accepted validator removes text metadata and enforces bounded PNGs.
            commands.stage = 'browser-evidence'
            metadata = stage_screenshots(helpers, shots, output / 'screenshots')
            require(bool(metadata), 'browser_screenshots_missing')
            summary['GUI_NOT_RUN'] = False
            summary['criteria'] = matrix['criteria']
            summary['status'] = 'FUNCTIONAL_SCENARIOS_PASSED'
        provenance(repo, source, tree)
        success = True
        summary['failed_stage'] = None
    except Exception as error:
        summary['failed_stage'] = commands.stage
        summary['failure_class'] = str(error) if isinstance(error, Failure) else 'unexpected_failure'
        if commands.stage.endswith('build'):
            summary['build_exit'] = commands.last_exit
        if commands.stage in ('live_activation_security', 'live_activation_functional'):
            summary['test_exit'] = commands.last_exit
    finally:
        for container in containers:
            try:
                result = subprocess.run(['docker', 'rm', '-f', '-v', container], capture_output=True,
                                        timeout=30, env=env)
                # A timed-out create may never have made the container. Inspect
                # its exact random name to confirm absence without touching peers.
                inspect = subprocess.run(['docker', 'ps', '-a', '--filter', 'name=^/' + container + '$',
                                          '--format', '{{.Names}}'], capture_output=True, timeout=15, env=env)
                cleanup_ok = cleanup_ok and inspect.returncode == 0 and not inspect.stdout.strip()
            except Exception:
                cleanup_ok = False
        if namespace is not None:
            try:
                result = subprocess.run(namespace['prefix'] + ['rmdir', str(namespace['root'])],
                                        capture_output=True, timeout=15, env=env)
                cleanup_ok = cleanup_ok and (result.returncode == 0 or not namespace['root'].exists())
            except Exception:
                cleanup_ok = False
        steps = commands.steps
        try:
            shutil.rmtree(private)
            cleanup_ok = cleanup_ok and not private.exists()
        except Exception:
            cleanup_ok = False
        os.umask(old_umask)
    summary['cleanup_ok'] = cleanup_ok
    if not cleanup_ok:
        success = False
        summary.update(status='FAILED', failed_stage='cleanup', failure_class='cleanup_failed')
    if not success:
        # Never leave uploadable archive/screenshot proof after a failed run.
        for entry in output.iterdir():
            if entry.is_dir():
                shutil.rmtree(entry)
            else:
                entry.unlink()
    public = [f'LIVE_ACT_CRITERION_{int(k):02}={summary["criteria"][k]}' for k in CRITERIA]
    public += ['LIVE_ACT_STEP_JSON=' + json.dumps(s, sort_keys=True) for s in steps]
    if matrix is not None and success:
        public.append('LIVE_ACT_MATRIX_JSON=' + json.dumps(matrix, sort_keys=True))
    else:
        public.append('LIVE_ACT_STATUS_JSON=' + json.dumps(INVARIANTS, sort_keys=True))
    public.append('LIVE_ACT_RUN_JSON=' + json.dumps(dict(status=summary['status'],
                  cleanup_ok=cleanup_ok, failed_stage=summary['failed_stage'],
                  failure_class=summary['failure_class']), sort_keys=True))
    (output / 'functional.stdout.txt').write_text('\n'.join(public) + '\n')
    (output / 'RESULT_SUMMARY.json').write_text(json.dumps(summary, indent=2, sort_keys=True) + '\n')
    # Raw output/arguments/env/exception text are deliberately never printed.
    print(json.dumps(dict(status=summary['status'], cleanup_ok=cleanup_ok,
                          failed_stage=summary['failed_stage'], failure_class=summary['failure_class'])))
    return 0 if success else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[3])
    parser.add_argument('--output', type=Path)
    parser.add_argument('--schema', type=Path, action='append', default=[])
    parser.add_argument('--source', default=os.environ.get('INPUT_SOURCE_COMMIT'))
    parser.add_argument('--tree', default=os.environ.get('INPUT_SOURCE_TREE'))
    parser.add_argument('--run-once', action='store_true')
    parser.add_argument('--release-only', action='store_true')
    parser.add_argument('--print-contract', action='store_true')
    args = parser.parse_args()
    if args.print_contract:
        print(json.dumps(public_contract(), indent=2, sort_keys=True))
        return 0
    if args.output is None or not args.run_once:
        parser.error('--output and --run-once are required for execution')
    try:
        return execute(args.repo.resolve(), args.output.absolute(), args.schema,
                       args.source, args.tree, args.release_only)
    except Exception:
        print('{"status":"FAILED","failure_class":"unsafe_or_unavailable_output"}')
        return 1


if __name__ == '__main__':
    sys.exit(main())
