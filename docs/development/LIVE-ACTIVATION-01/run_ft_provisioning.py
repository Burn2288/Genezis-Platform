#!/usr/bin/env python3
"""ROOT-only single disposable FT scenario; retained kit uses an isolated test key.

Operator packaging uses ft_package.sh with an independently supplied real key.
The CI key is never a deployment authority and never leaves private storage.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import secrets
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile

sys.dont_write_bytecode = True
ORIGINAL_SOURCE = '638aba1dc20242ed5c0fbea901820aac131bf445'
ORIGINAL_TREE = 'be73ffcbc23e1158fb72f42ae055f332d454b488'
ARCHIVE_SHA = 'ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a'


# Closed source-reviewed enums: S3 fixture + scenario at 2e2d5902
# (132fdcbe plus 55658a44); no runtime strings extend this inventory.
SAFE_FAILURE_CODES = frozenset("""
FT_OWNER_CATALOG_OBSERVER_FAILED FT_IDENTITY_SCHEMA_MISSING FT_OWNER_RELATION_MISSING_AFTER_ADMISSION FT_OWNER_MARKER_MISSING_AFTER_ADMISSION
ACTIVE_CONFIG_BINDING_DRIFT ACTIVE_CONFIG_INVALID ACTIVE_CONFIG_MISSING ACTIVE_CONFIG_MISSING_OR_AMBIGUOUS ACTIVE_CONFIG_QUERY_FAILED
ACTIVE_CONFIG_STARTUP_BINDING_DRIFT ACTIVE_REVISION_JSON_CORRUPT ACTIVE_REVISION_MISSING ACTIVE_REVISION_QUERY_FAILED ACTIVE_REVISION_STATE_DRIFT
ACTIVE_VERSION_INVALID ADVISORY_LOCK_STATUS_QUERY_FAILED ARTIFACT_AUTHORIZATION_INVALID ARTIFACT_DIGEST_MISMATCH ARTIFACT_INCOMPATIBLE_SCHEMA
ARTIFACT_INTERNAL_INVARIANT ARTIFACT_INVALID_INPUT ARTIFACT_INVALID_MANIFEST ARTIFACT_INVALID_TRUST_REGISTRY ARTIFACT_IO_UNAVAILABLE
ARTIFACT_MISSING_FILE ARTIFACT_ROLLBACK_NOT_ALLOWED ARTIFACT_SIGNATURE_INVALID BOOTSTRAP_DEPLOYMENT_ID_INVALID BOOTSTRAP_GENERATION_INVALID
BOOTSTRAP_METADATA_INVALID BOOTSTRAP_METADATA_MISSING BOOTSTRAP_METADATA_QUERY_FAILED BOOTSTRAP_POLICY_UNAVAILABLE BOOTSTRAP_REGISTRATION_FAILED
BOOTSTRAP_REGISTRY_BUILD_FAILED BOOTSTRAP_RUNTIME_UNAVAILABLE BOOTSTRAP_STATE_NOT_READY BYOB_CUSTODY_ROOT_REQUIRED BYOB_CUSTODY_UNAVAILABLE
CANONICAL_MIGRATION_HISTORY_INVALID CLOCK_UNSAFE CONFIG_CANONICALIZATION_FAILED CONFIG_CANONICAL_UTF8_INVALID CONFIG_INVALID
CONFIG_NOT_JSON_OBJECT CONFIG_RELOAD_REJECTED CONFIG_TOO_LARGE DATABASE_AUTHORITY_UNAVAILABLE DB_CLOCK_QUERY_FAILED
DB_CONNECTED DB_INVALID DB_NOT_CONNECTED DB_PREREQUISITES_VERIFIED DB_REF_ENV_EMPTY
DB_REF_ENV_MISSING DB_REF_ENV_NAME_INVALID DB_REF_ENV_REQUIRED DB_UNAVAILABLE DEPENDENCY_UNAVAILABLE
DEPLOYMENT_ID_MISMATCH DSN_CONTROL_CHAR_REJECTED DSN_PERCENT_ENCODING_INVALID DSN_UTF8_INVALID EMPTY_PATH
EXPECTED_SCHEMA_ZERO EXTERNAL_EFFECTS_FORBIDDEN_IN_DEV23 FILE_NOT_FOUND FILE_READ_FAILED FILE_SYMLINK_OR_NOT_REGULAR
FILE_TOO_LARGE FT_ACTUAL_SESSION_REQUIRED FT_COMMITTED_OWNER_MARKER_MISSING FT_CURRENT_CSRF_MISSING FT_CURRENT_SESSION_NOT_REVOKED
FT_DISTINCT_INPUTS_REQUIRED FT_FIXTURE_BASE_VERSION_MISMATCH FT_FIXTURE_DUPLICATE_ID FT_FIXTURE_FEATURE_REQUIRED FT_FIXTURE_PARENT_PROFILE_REQUIRED
FT_FIXTURE_PROFILE_REQUIRED FT_HMAC_INPUT_INVALID FT_HMAC_INPUT_MISSING FT_HTML_INVALID FT_HTML_MISSING
FT_MEMBER_CSRF_MISSING FT_MOCK_INPUT_INVALID FT_MOCK_INPUT_UNREADABLE FT_OBSERVER_CLOSE_FAILED FT_OUTSIDER_ADMITTED
FT_OUTSIDER_CHANGED_OWNER FT_OUTSIDER_INPUT_MISSING FT_OWNER_INPUT_INVALID FT_OWNER_OBSERVER_FAILED FT_OWNER_SUBJECT_MISSING
FT_PERMANENT_OWNER_MARKER_CHANGED FT_PUBLIC_PROVISIONING_NOT_CLOSED FT_READY_OWNER_SEED_FORBIDDEN FT_REAL_HMAC_FIXTURE_FAILED FT_REAL_OWNER_ADMISSION_FAILED
FT_REVOCATION_TRANSFERRED_OWNER FT_REVOKED_LOGIN_ADMITTED FT_RUNTIME_PROFILE_INVALID FT_SESSION_COOKIE_HTTPONLY FT_SESSION_COOKIE_INVALID
FT_SESSION_COOKIE_MISSING FT_SESSION_COOKIE_POLICY FT_SIGNATURE_NOT_VERIFIED FT_SYNTHETIC_ENDPOINT_EXPOSED FT_UI_ASSET_MISSING
FT_UI_ASSET_UNAVAILABLE FT_UI_RUNTIME_UNAVAILABLE FURTHER_AUTHORITY_UNAVAILABLE HTTP_BIND_FAILED HTTP_DRAIN_TIMEOUT
HTTP_INVALID_ADAPTER_FILE HTTP_INVALID_LISTEN_ADDR HTTP_INVALID_RELEASE_DIR HTTP_REGISTRY_INIT_FAILED HTTP_RUNTIME_INIT_FAILED
HTTP_SIGNAL_HANDLER_FAILED INSTALLED_RELEASE_INVALID INVALID_CUSTODY_ROOT INVALID_DEPLOYMENT_ID INVALID_ISOLATED_TELEGRAM_API_URL
INVALID_LISTEN_ADDR INVALID_PROCESS_MODE INVALID_SECRETS_DIR INVALID_WORKER_DATABASE_REF INVALID_WORKER_PROFILE
ISOLATED_TELEGRAM_API_PROFILE_DENIED KEY_VERSION LIVE_ACT_ACTUAL_EFFECT_NOT_FOUND LIVE_ACT_AUDIENCE_MISSING LIVE_ACT_BROWSER_ALREADY_RUN
LIVE_ACT_BROWSER_ALREADY_STARTED LIVE_ACT_BROWSER_FAILED LIVE_ACT_BYOB_TOKEN_INVALID LIVE_ACT_CA_MISSING LIVE_ACT_CONTEXT_PROVISION_FAILED
LIVE_ACT_CORE_ALREADY_RUNNING LIVE_ACT_CORE_CAPTURE_FAILED LIVE_ACT_CORE_LIFECYCLE_INVALID LIVE_ACT_CORE_NOT_RUNNING LIVE_ACT_CORE_URL_MISSING
LIVE_ACT_CREATE_DB_FAILED LIVE_ACT_CREDENTIAL_MISSING LIVE_ACT_DISPOSABLE_MOUNT_NAMESPACE_REQUIRED LIVE_ACT_FIXTURE_OPERATION_FAILED LIVE_ACT_HTTP_OUTPUT_INVALID
LIVE_ACT_HTTP_REQUEST_FAILED LIVE_ACT_INITIAL_BASE_NOT_BLANK LIVE_ACT_INPUT_MISSING LIVE_ACT_ISSUER_INPUT_MISSING LIVE_ACT_MOCK_EXITED
LIVE_ACT_MOCK_READY_INVALID LIVE_ACT_MOCK_TIMEOUT LIVE_ACT_NEW_BOOTSTRAP_NOT_ABSENT LIVE_ACT_NODE_PROVISIONING_FAILED LIVE_ACT_NON_LOOPBACK_DB
LIVE_ACT_PACKAGE_LIMIT LIVE_ACT_PACKAGING_FAILED LIVE_ACT_PACKAGING_MISMATCH LIVE_ACT_PACKAGING_MISSING LIVE_ACT_PRIVATE_PATH_OUTSIDE_TARGET
LIVE_ACT_PROVIDER_MODE_FAILED LIVE_ACT_PROVIDER_MODE_INVALID LIVE_ACT_R1_INPUT_MISSING LIVE_ACT_READONLY_VERIFIER_MOUNT_FAILED LIVE_ACT_REAL_CORE_NOT_READY
LIVE_ACT_REAL_START_FAILED LIVE_ACT_REAL_START_NOT_OBSERVED LIVE_ACT_SECRET_CUSTODY_INVALID LIVE_ACT_SESSION_ADAPTER_FORBIDDEN LIVE_ACT_SIGNED_BASE_BYTES_MISMATCH
LIVE_ACT_SIGNED_BASE_PAYLOAD_MISSING LIVE_ACT_SIGNED_BASE_SELECTION_INVALID LIVE_ACT_SIGNED_SNAPSHOT_SPECIAL LIVE_ACT_SOURCE_EPOCH_FAILED LIVE_ACT_SPKI_MISSING
LIVE_ACT_TARGET_INVALID LIVE_ACT_TRUSTED_NAMESPACE_ROOT_REQUIRED LIVE_ACT_UNKNOWN_INPUT LIVE_ACT_VERIFIER_UNMOUNT_FAILED LIVE_ACT_WEBAPP_WIRE_MISSING
LIVE_ADAPTER_UNAVAILABLE LIVE_PROVIDER_UNAVAILABLE MIGRATION_INVALID MIGRATION_IN_PROGRESS NEGATIVE_BOOTSTRAP_VERSION
NEGATIVE_MIGRATION_VERSION NOT_READY ORIGIN_OR_HOST_MISMATCH PARENT_VERSION_INVALID PATH_EMPTY
PATH_TRAVERSAL_REJECTED PENDING_CONFIG_AUTO_ACTIVATED PENDING_REVISION_QUERY_FAILED PENDING_VERSION_INVALID PHASE0_BINDING_DRIFT
PHASE0_TABLES_MISSING PILOT_AUTH_PORT_UNAVAILABLE PILOT_PORTS_PROFILE_MISMATCH POSTGRES_ACQUIRE_FAILED POSTGRES_CONNECT_FAILED
POSTGRES_DSN_DB_MISSING POSTGRES_DSN_FIELDS_INCOMPLETE POSTGRES_DSN_HOST_MISSING POSTGRES_DSN_INVALID POSTGRES_DSN_PARSE_FAILED
POSTGRES_SSLMODE_INVALID PROCESS_MODE_MISMATCH RECOVERY_CASE_INCOMPLETE RECOVERY_CONTROL_UNVERIFIED RECOVERY_FENCE_INVALID
RECOVERY_GENERATION_INVALID RECOVERY_HISTORY_CONTRADICTION RECOVERY_READY_ACK_REQUIRED RECOVERY_RECEIPT_FENCE_MISMATCH RECOVERY_TARGETS_UNVERIFIED
RELEASE_INVALID RESTORE_BARRIER_CLOSED RESTORE_WATERMARK_UNAVAILABLE RUNTIME_INIT_FAILED RUNTIME_UNAVAILABLE
SCHEMA_AHEAD_OF_TARGET SCHEMA_BEHIND_TARGET SCHEMA_INCOMPATIBLE SCHEMA_INSPECT_FAILED SCHEMA_MIGRATIONS_QUERY_FAILED
SCHEMA_VERSION_DRIFT SECRET_UNAVAILABLE SHUTTING_DOWN_DRAIN SIGNED_MIGRATION_HISTORY_DRIFT SOCKET_BIND_FAILED
SOCKET_CHMOD_0600_FAILED SOCKET_MODE_NOT_0600 SOCKET_NONBLOCK_FAILED SOCKET_PARENT_MISSING SOCKET_PARENT_NOT_REAL_DIR
SOCKET_PARENT_UNAVAILABLE SOCKET_PATH_SYMLINK_OR_DIR SOCKET_STAT_FAILED SSL_ROOT_CERT_EMPTY SSL_ROOT_CERT_INVALID
STALE_SOCKET_REMOVE_FAILED STARTUP_PROFILE_QUERY_FAILED STORAGE_UNAVAILABLE SYNTHETIC_SESSION_ADAPTER_FORBIDDEN SYSTEM_CLOCK_INVALID
SYSTEM_CLOCK_OVERFLOW TELEGRAM_API_CONFIG_INVALID TRUSTED_CONTEXT_INVALID TRUSTED_CONTEXT_UNAVAILABLE UNKNOWN_OR_MIXED_STARTUP_PROFILE
""".split())
SAFE_PHASES = frozenset("""
functional_cleanup functional_prepare functional_scenario namespace_collect namespace_etc
namespace_inputs namespace_mount namespace_target prepare_complete prepare_config
prepare_ft_operator_base prepare_core_ready prepare_core_start prepare_database prepare_external prepare_legacy_base
prepare_mock prepare_namespace prepare_pilot prepare_recovery prepare_release
prepare_resolver prepare_signed_apply prepare_tools prepare_verifier_mounts prepare_webapp_wire
sec_byob_scope sec_cleanup sec_factor_review sec_oidc_trust sec_prepare
sec_provider_outcome sec_request_boundary sec_reviewer sec_secret_outputs sec_webapp_replay
sec_webhook
""".split())
SAFE_STAGES = frozenset("""
mini-app-lock mini-app-build fixture-namespace-preflight ft-provisioning-single-scenario isolated-test-key
isolated-test-public operator-kit-package pg-copy pg-create pg-init
pg-port pg-ready pg-start preflight scenario-compile-only
tls-ca tls-leaf tls-sign
""".split())


def safe_diagnostics(raw):
    """Project bounded private output onto exact closed tokens and phases only."""
    codes, phases = set(), []
    for line in raw[:32 * 1024 * 1024].splitlines():
        if len(line) > 65536:
            continue
        text = line.decode('utf-8', errors='replace')
        for token in re.findall(r'(?<![A-Za-z0-9_])[A-Z][A-Z0-9_]{2,95}(?![A-Za-z0-9_])', text):
            if token in SAFE_FAILURE_CODES:
                codes.add(token)
        match = re.search(r'(?:^|\s)LIVE_ACT_PHASE=([a-z][a-z0-9_]{1,95})\s*$', text)
        if match and match[1] in SAFE_PHASES and match[1] not in phases and len(phases) < 64:
            phases.append(match[1])
    return dict(failure_codes=sorted(codes), phases=phases)


def ingest_diagnostics(result, raw):
    projected = safe_diagnostics(raw)
    result['failure_codes'] = sorted(set(result.get('failure_codes', [])) | set(projected['failure_codes']))
    phases = result.setdefault('phases', [])
    for phase in projected['phases']:
        if phase not in phases and len(phases) < 64:
            phases.append(phase)


def scenario_wrapper(binary):
    return ('#!/bin/sh\nset -eu\nexport GENEZIS_FT_PROFILE=operator-v1\nexec '
            + shlex.quote(str(binary)) + ' --nocapture --test-threads=1\n')


def main(a):
    repo, output = Path(a.repo).resolve(), Path(a.output).resolve()
    spec = importlib.util.spec_from_file_location('liveact_tools', repo / 'docs/development/LIVE-ACTIVATION-01/run_live_activation_ci.py')
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    m.require(not output.exists() and not output.is_relative_to(repo), 'unsafe_ft_output')
    output.mkdir(parents=True, mode=0o700)
    private = Path(tempfile.mkdtemp(prefix='ft-provisioning-private-'))
    private.chmod(0o700)
    containers, namespace, owns_web = [], None, False
    web = repo / 'apps/mini-app/dist'
    env = dict(os.environ, CARGO_TARGET_DIR=str(private / 'target'), CARGO_INCREMENTAL='0', RUSTUP_TOOLCHAIN='1.85.0', PYTHONDONTWRITEBYTECODE='1')
    for key in ('RUSTFLAGS', 'RUSTDOCFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER', 'PYTHONPATH'):
        env.pop(key, None)
    commands = m.Commands(repo, private, env)
    result = dict(task='FT-PROVISIONING-FINAL-CONFIRMATION', source=a.source, tree=a.tree,
                  original_archive_source=ORIGINAL_SOURCE, original_archive_tree=ORIGINAL_TREE,
                  original_archive_sha256=ARCHIVE_SHA, original_archive_run=48617983071,
                  status='FAILED', scenario='NOT_RUN', cleanup_ok=False, failure_codes=[], phases=[],
                  signing_profile='ISOLATED_CI_TEST_KEY_NOT_DEPLOYMENT_AUTHORITY', real_telegram_gui='NOT_RUN', production_ready=False)

    def persist():
        temp = output / 'FT_PROVISIONING.json.tmp'
        temp.write_text(json.dumps(result, indent=2) + '\n')
        temp.replace(output / 'FT_PROVISIONING.json')

    try:
        m.provenance(repo, a.source, a.tree)
        archive = m.regular(Path(a.archive).resolve())
        m.require(hashlib.sha256(archive.read_bytes()).hexdigest() == ARCHIVE_SHA, 'original_archive_checksum')
        m.verify_archive(archive, repo, ORIGINAL_SOURCE, ORIGINAL_TREE)
        unpack = private / 'original'
        unpack.mkdir()
        with tarfile.open(archive, 'r:gz') as tar:
            tar.extractall(unpack, filter='data')
        # Reuse verified frontend bytes and SQL only; no npm or frontend build.
        for path in (unpack / 'migrations').rglob('*'):
            if path.is_file():
                m.require(path.read_bytes() == (repo / 'migrations' / path.relative_to(unpack / 'migrations')).read_bytes(), 'original_sql_changed')
        for rel in ('docs/development/DEV-10/migrations/001_isolated_identity_session.sql', 'docs/development/DEV-11/migrations/001_isolated_mfa.sql'):
            m.require((repo / rel).read_bytes() == subprocess.check_output(['git', '-C', str(repo), 'show', ORIGINAL_SOURCE + ':' + rel]), 'prior_sql_changed')
        m.require(not web.exists(), 'preserve_existing_web')
        template = (repo / 'deploy/vds/config.pilot.json').read_bytes()
        cfg = json.loads(template)
        origin = 'https://genezis-platform.jcmir.ru'
        m.require(cfg['public_origin'] == origin and cfg['allowed_browser_origins'] == [origin]
                  and cfg['webauthn_rp_id'] == 'genezis-platform.jcmir.ru'
                  and cfg['op_public_origin'] != origin, 'deployment_template_origin')
        result.update(template_sha256=hashlib.sha256(template).hexdigest(), deployment_origin=origin)
        retained = Path(a.retained).resolve()
        core = m.regular(retained / 'genezis-core')
        base = m.regular(retained / 'genezis-ft-base')
        for path, digest in (
            (core, '9bbc2a3cbe29fd4ca932bcdfd41858786e4effe32d709380984651b344462dd0'),
            (base, '67e0242159f106a8667447fab4e5037b5014366fd768156bcc08e218d136f590'),
        ):
            data = path.read_bytes()
            m.require(hashlib.sha256(data).hexdigest() == digest and m.elf_x86_64(data[:64]), 'retained_binary_invalid')
            path.chmod(0o755)
        helpers = m.historical_utilities(repo)
        node_dir, node, npm, _ = helpers.ensure_pinned_node(private)
        web_env = dict(env, PATH=str(node_dir) + os.pathsep + env.get('PATH', ''))
        owns_web = True
        commands.call('mini-app-lock', [str(npm), 'ci', '--engine-strict'], cwd=web.parent, env=web_env, timeout=300)
        commands.call('mini-app-build', [str(npm), 'run', 'build'], cwd=web.parent, env=web_env, timeout=300)
        helpers.verify_mini_app_dist(web)
        files = {str(f.relative_to(web)): f.read_bytes() for f in web.rglob('*') if f.is_file()}
        m.require(all(b'genezis.jcmir.ru' not in data for data in files.values()) and
                  any(b'https://genezis-platform.jcmir.ru/app/' in data for data in files.values()), 'web_origin_invalid')
        result.update(retained_artifact=16615690313, web_source=a.source,
                      web_sha256={k: hashlib.sha256(v).hexdigest() for k,v in files.items()})
        shutil.copytree(web, output / 'web')
        binaries = output / 'binaries'
        binaries.mkdir()
        for name, source in [('genezis-core', core), ('genezis-ft-base', Path(base))]:
            shutil.copyfile(source, binaries / name)
            (binaries / name).chmod(0o755)
        result.update(core_source='447d91ab40a982438a605f409487f581081aaa2b', core_tree='5afd90bed2e219f7ddaf346a66df1cb980410c16',
                      core_sha256=hashlib.sha256(core.read_bytes()).hexdigest(),
                      base_helper_sha256=hashlib.sha256(Path(base).read_bytes()).hexdigest(), toolchain='1.85.0')
        (binaries / 'PROVENANCE.json').write_text(json.dumps(result, indent=2) + '\n')
        (binaries / 'SHA256SUMS').write_text(''.join(hashlib.sha256((binaries / name).read_bytes()).hexdigest() + '  ' + name + '\n' for name in ('genezis-core', 'genezis-ft-base')))
        key = private / 'operator-test-key.pem'
        commands.call('isolated-test-key', ['openssl', 'genpkey', '-algorithm', 'ED25519', '-out', str(key)])
        key.chmod(0o600)
        public = output / 'ISOLATED_TEST_OPERATOR_PUBLIC.pem'
        commands.call('isolated-test-public', ['openssl', 'pkey', '-in', str(key), '-pubout', '-out', str(public)])
        schemas = m.schema_inputs(repo, [repo / 'docs/development/DEV-10/migrations/001_isolated_identity_session.sql', repo / 'docs/development/DEV-11/migrations/001_isolated_mfa.sql'])
        inputs = dict(repo=str(repo), core=str(core), base_helper=str(base), web=str(web),
                      phase0=str(unpack / 'migrations/phase0.sql'), schema10=str(schemas[0]), schema11=str(schemas[1]),
                      schema3=str(unpack / 'migrations/20261210_identity_bootstrap.sql'), operator_key=str(key),
                      deployment_id='ft-isolated-' + a.source[:12], release_id='ft-operator-' + a.source[:12],
                      source_commit=a.source, source_tree=a.tree, source_epoch=int(m.git(repo, 'show', '-s', '--format=%ct', 'HEAD')))
        input_file = private / 'package-inputs.json'
        input_file.write_text(json.dumps(inputs))
        input_file.chmod(0o600)
        commands.call('operator-kit-package', [str(node), '--version'])
        package_env = dict(env, PATH=str(Path(node).parent) + os.pathsep + env.get('PATH', ''))
        commands.call('operator-kit-package', ['bash', str(repo / 'scripts/release/ft_package.sh'), str(input_file), str(output / 'kit')], env=package_env, timeout=120)
        result.update(kit_retained=True, kit_archive_sha256=hashlib.sha256((output / 'kit.tar.gz').read_bytes()).hexdigest())
        namespace = m.fixture_namespace(commands, private)
        pg = m.tls_pg(commands, private, containers)
        work, shots = private / 'work', private / 'shots'
        work.mkdir()
        shots.mkdir()
        values = dict(pg, CORE_BIN=str(core), NODE_BIN=str(node), CHROME_BIN='/usr/bin/false', REPO_ROOT=str(repo), WORK_DIR=str(work), SCREENSHOT_DIR=str(shots), E2E_SCRIPT=str(repo / 'docs/development/LIVE-ACTIVATION-01/live_activation_browser.mjs'), SCHEMA_10=str(schemas[0]), SCHEMA_11=str(schemas[1]), RELEASE_ARCHIVE=str(archive), SOURCE_COMMIT=a.source, SOURCE_TREE=a.tree, PLATFORM_BOT_TOKEN='123456789:AA' + secrets.token_urlsafe(32), WEBHOOK_SECRET=secrets.token_urlsafe(32), OWNER_TELEGRAM_USER_ID='10001')
        m.require(values.keys() == m.ENV_CONTRACT.keys(), 'ft_env_contract_drift')
        # Compile exactly once outside masked /etc; execute only the resulting
        # absolute test binary inside the existing isolated namespace.
        _, built, _ = commands.call('scenario-compile-only', ['cargo', '+1.85.0', 'test', '--locked', '-p', 'genezis-runtime', '--features', 'ft-provisioning', '--test', 'ft_provisioning', '--no-run', '--message-format=json'], timeout=1200)
        scenario_binary = m.test_binary(built, 'ft_provisioning').resolve()
        wrapper = private / 'scenario-binary.sh'
        wrapper.write_text(scenario_wrapper(scenario_binary))
        wrapper.chmod(0o700)
        code, out, err = commands.call('ft-provisioning-single-scenario', m.namespace_target(namespace, wrapper, 'ft_provisioning', work, shots), env=dict(env, **{'LIVE_ACT_' + k: v for k, v in values.items()}), timeout=240, check=False)
        ingest_diagnostics(result, out)
        ingest_diagnostics(result, err)
        passed = code == 0 and b'FT_PROVISIONING_SCENARIO=PASS' in out and re.search(rb'test result: ok\. 1 passed; 0 failed;', out) is not None
        result.update(scenario='PASS' if passed else 'FAILED', scenario_exit=code, status='SCENARIO_PASSED' if passed else 'SCENARIO_FAILED')
    except Exception:
        # Never publish captured compiler/runtime output or exception values.
        result['failure_class'] = 'FT_PREPARATION_OR_SCENARIO_FAILED'
    finally:
        result['last_stage'] = commands.stage if commands.stage in SAFE_STAGES else 'UNKNOWN_STAGE'
        # Timeout/exception must retain safe diagnostics emitted before failure.
        if commands.stage == 'ft-provisioning-single-scenario' and commands.steps:
            index = len(commands.steps) - 1
            for suffix in ('out', 'err'):
                capture = private / f'{index}.{suffix}'
                if capture.is_file():
                    try:
                        with capture.open('rb') as stream:
                            ingest_diagnostics(result, stream.read(32 * 1024 * 1024))
                    except OSError:
                        result['diagnostic_capture_failed'] = True
        persist()  # Application evidence survives even a cleanup timeout.
        errors = []
        def clean(label, action):
            try:
                if action() is False:
                    errors.append(label)
            except Exception:
                errors.append(label)
        for name in containers:
            clean('CONTAINER_CLEANUP', lambda name=name: subprocess.run(['docker', 'rm', '-f', name], capture_output=True, timeout=30).returncode == 0)
        if namespace:
            clean('NAMESPACE_CLEANUP', lambda: subprocess.run(namespace['prefix'] + ['rm', '-rf', '--', str(namespace['root'])], capture_output=True, timeout=30).returncode == 0)
        if owns_web:
            clean('WEB_CLEANUP', lambda: shutil.rmtree(web))
        # Fixture ran as root in namespace; remove only this owned tempdir.
        prefix = [] if os.geteuid() == 0 else ['sudo', '-n']
        clean('PRIVATE_CLEANUP', lambda: subprocess.run(prefix + ['rm', '-rf', '--', str(private)], capture_output=True, timeout=30).returncode == 0)
        result.update(cleanup_ok=not errors, cleanup_errors=errors)
        if errors:
            result['status'] = 'CLEANUP_FAILED'
        persist()
    print(json.dumps(dict(status=result['status'], scenario=result['scenario'], cleanup_ok=result['cleanup_ok'])))
    return 0 if result['status'] == 'SCENARIO_PASSED' and result['cleanup_ok'] else 1


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('repo', 'retained', 'archive', 'output', 'source', 'tree'):
        parser.add_argument('--' + name, required=True)
    raise SystemExit(main(parser.parse_args()))
