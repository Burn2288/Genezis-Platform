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
kit-signature continuous-input-check fixture-namespace-preflight ft-provisioning-single-scenario isolated-test-key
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
    # Preserve only bounded public startup state, never the raw snapshot.
    for line in raw[:32 * 1024 * 1024].splitlines():
        if len(line)>65536:
            continue
        if line.startswith(b'FT_REFRESH_METRICS='):
            try:
                data = json.loads(line.split(b'=',1)[1])
            except (ValueError, UnicodeError):
                continue
            fields = ('before_status during_status after_status ready_status request_start_ns request_end_ns '
                      'replace_start_ns replace_end_ns overlap_ns first_failure_ns recovered_ns recovery_ms '
                      'probe_count ready_probe_count read_method_post replace_failed').split()
            if isinstance(data, dict) and all(type(data.get(k)) is int and 0 <= data[k] < 2**64 for k in fields):
                observed = {k:data[k] for k in fields}
                for k in ('session_statuses','ready_statuses'):
                    statuses = data.get(k)
                    if isinstance(statuses,list) and len(statuses)<=8 and all(type(v) is int and 0<=v<=599 for v in statuses):
                        observed[k] = statuses
                if 'session_statuses' in observed:
                    observed['ok_count'] = observed['session_statuses'].count(200)
                    observed['failure_count'] = len(observed['session_statuses']) - observed['ok_count']
                result['refresh_metrics'] = observed
        failure = re.fullmatch(rb'FT_REFRESH_EXIT=(-1|[0-9]{1,3})', line)
        if failure:
            code = int(failure[1])
            names = ('MODULE','CONTEXT_TIME','REGISTRY_HASH','ISSUER','BINDINGS','PROOF_FILES',
                     'SIGNATURE','RENEW','WRITE','MOUNT_SWAP','READBACK','BACKING_FILES','MOUNT_IDENTITY')
            result['refresh_exit'] = code
            result['refresh_stage'] = names[code-40] if 40 <= code <= 52 else ('COMPLETE' if code==0 else 'UNCLASSIFIED')
        check = re.search(rb'(?:^|\s)FT_CHECK=([A-Z_]+)\s*$',line)
        if check:
            name = check[1].decode('ascii')
            checks = result.setdefault('checks', [])
            if name in ('RELEASE_PASS','RELEASE_FAIL','CONTEXT_PASS','CONTEXT_FAIL','POSTGRES_PASS','POSTGRES_FAIL','ACTIVE_PASS','ACTIVE_FAIL','CORE_READY','REFRESH_PASS','SESSION_PASS','RESTART_PASS','BAD_SIGNATURE_REJECTED') and name not in checks:
                checks.append(name)
        if b'LIVE_ACT_STARTUP_JSON=' not in line:
            continue
        try:
            snapshot = json.loads(line.split(b'LIVE_ACT_STARTUP_JSON=',1)[1])
        except (UnicodeError, ValueError):
            continue
        if isinstance(snapshot,dict):
            result['startup_state'] = {key: snapshot[key] for key in
                ('running','exit_code','signal','http_status','live_http_status',
                 'ready_request_failed','live_request_failed','diagnostic_evidence_gap','output_truncated')
                if key in snapshot and (snapshot[key] is None or type(snapshot[key]) is bool or
                (type(snapshot[key]) is int and 0 <= snapshot[key] <= 599))}
    projected = safe_diagnostics(raw)
    result['failure_codes'] = sorted(set(result.get('failure_codes', [])) | set(projected['failure_codes']))
    phases = result.setdefault('phases', [])
    for phase in projected['phases']:
        if phase not in phases and len(phases) < 64:
            phases.append(phase)


def scenario_wrapper(binary, helper, cli, module):
    return ('#!/bin/sh\nset -eu\nexport GENEZIS_FT_PROFILE=operator-v1\nexport GENEZIS_FT_INITIAL_MODE=single-owner-v1\nexport FT_CONTINUOUS_SCENARIO=1\nexport FT_CONTEXT_MODULE=' + shlex.quote(str(module)) + '\nexport FT_RETAINED_CLI=' + shlex.quote(str(cli)) + '\nexport FT_RETAINED_HELPER=' + shlex.quote(str(helper)) + '\nexec '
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
    result = dict(task='FT-CONTEXT-REFRESH-FINAL-CONFIRMATION', source=a.source, tree=a.tree,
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
        # Only fixed FT codes and phases present in these exact tracked sources.
        global SAFE_FAILURE_CODES, SAFE_PHASES
        for name in ('tests/ft_base.rs', 'tests/live_activation_fixture/mod.rs', 'tests/ft_provisioning.rs',
                     'src/bin/ft-initial-trust.rs', 'src/core_ops/ft_op.rs', 'src/core_ops/ft_active.rs', 'src/core_ops/ft_recovery.rs'):
            src = (repo / 'crates/runtime' / name).read_text()
            SAFE_FAILURE_CODES |= frozenset(re.findall(r'"(FT_[A-Z0-9_]{2,91})"', src))
            SAFE_PHASES |= frozenset(re.findall(r'diagnostic_phase[(]"([a-z][a-z0-9_]{1,63})"', src))
        labels = (repo / 'crates/runtime/tests/live_activation_fixture/mod.rs').read_text().split('pub const STARTUP_SAFE_LABELS: &str = r#"')[1].split('"#;')[0].split()
        SAFE_FAILURE_CODES |= frozenset(k for k in labels if re.fullmatch('[A-Z][A-Z0-9_]{2,95}', k))
        probe = {}
        ingest_diagnostics(probe, b'FT_CHECK=POSTGRES_PASS\nLIVE_ACT_STARTUP_JSON={"running":false,"http_status":null,"exit_code":78,"stderr_codes":["ARTIFACT_SIGNATURE_INVALID"],"private":"omitted"}')
        m.require(probe['startup_state']==dict(running=False,http_status=None,exit_code=78) and probe['checks']==['POSTGRES_PASS'] and 'ARTIFACT_SIGNATURE_INVALID' in probe['failure_codes'], 'diagnostic_projection_invalid')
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
        helpers = m.historical_utilities(repo)
        _, node, _, _ = helpers.ensure_pinned_node(private)
        # Never rebuild Web. Compare the complete set with accepted run 48989644065.
        expected = {
            'index.html': '0145f4408bc1d8d6aa7f7e31aa3b523b71948dc6d15ed0b57137175265694ee4',
            'assets/index-B9bLfAsM.css': 'c5f64f60e51f56d13cdbeeccac04e729838fdb13187c86990f67a0cf0a8d3748',
            'assets/index-N15Y-Qco.js': 'ceb9e2b773dd51d97cac7c82d3e9b337f8f0460d570faf88718c73d0dab8f49a',
            'vendor/telegram-web-app.js': 'baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267',
        }
        actual = {str(f.relative_to(retained)): hashlib.sha256(m.regular(f).read_bytes()).hexdigest()
                  for f in retained.rglob('*') if f.is_file()}
        m.require(actual == expected, 'retained_web_invalid')
        owns_web = True
        shutil.copytree(retained, web)
        helpers.verify_mini_app_dist(web)
        result.update(retained_web_artifact=16635840389, web_source='6f46b42c2f999e360b8327efe90f902ee7df8d6e', web_sha256=actual)
        shutil.copytree(web, output / 'web')
        bins = retained.parent / 'ft-accepted-bins'
        core_src = '9b1d4dc224087c324c4377fca06f1ec039e1d688'
        core_tree = '6c4c07663e9d38dde5d90efd2c58c7cb80c22523'
        sha = lambda f: hashlib.sha256(f.read_bytes()).hexdigest()
        provenance = m.regular(bins / 'PROVENANCE.json')
        m.require(sha(provenance)=='7138fd417bf85ef6b9f8bb6147ff6ed0d21cfd1539d16af840a5c8b5096be7a0', 'provenance_invalid')
        prior = json.loads(provenance.read_bytes())
        m.require(prior['core_source']==core_src and prior['core_tree']==core_tree and
                  {'ft-continuous','ft-provisioning'} <= set(prior['runtime_features']), 'runtime_features_invalid')
        result.update(retained_binaries_artifact=16635925201, retained_binaries_run=49017230113,
                      retained_provenance_sha256=sha(provenance), runtime_features=prior['runtime_features'],
                      feature_evidence='retained compiler-artifact 49017230113', build_profile='release')
        core, base, cli = (m.regular(bins / name) for name in ('genezis-core','genezis-ft-base','ft-initial-trust'))
        for tool, key in ((core,'core_sha256'),(base,'base_helper_sha256'),(cli,'trust_cli_sha256')):
            m.require(m.elf_x86_64(tool.read_bytes()[:64]) and sha(tool)==prior[key], 'retained_hash_invalid')
            tool.chmod(0o755)
        result.update(helper_source='5a1d398cd74e0309a7ea8aa1e112d6917af4909b', helper_tree='aae9c7a4ad52b09aebb9416cddad912f85f924ee',
                      retained_helper_artifact=16633808045, signed_window_checks='RETAINED_49013375182',
                      retained_cli_artifact=16630619346, cli_source='2463de698165e48017431c24db96fafc2ea12eb8',
                      cli_tree='fe813f809633a7a7edcfc1ef7d924572efa05b4c', initial_mode='single-owner-v1', continuous=True)
        binaries = output / 'binaries'
        binaries.mkdir()
        for name, source in [('genezis-core', core), ('genezis-ft-base', Path(base)), ('ft-initial-trust', cli)]:
            shutil.copyfile(source, binaries / name)
            (binaries / name).chmod(0o755)
        result.update(core_source=core_src, core_tree=core_tree, trust_cli_sha256=hashlib.sha256(cli.read_bytes()).hexdigest(),
                      core_sha256=hashlib.sha256(core.read_bytes()).hexdigest(),
                      base_helper_sha256=hashlib.sha256(Path(base).read_bytes()).hexdigest(), toolchain='1.85.0')
        (binaries / 'PROVENANCE.json').write_text(json.dumps(result, indent=2) + '\n')
        (binaries / 'SHA256SUMS').write_text(''.join(hashlib.sha256((binaries / name).read_bytes()).hexdigest() + '  ' + name + '\n' for name in ('genezis-core', 'genezis-ft-base', 'ft-initial-trust')))
        key = private / 'operator-test-key.pem'
        commands.call('isolated-test-key', ['openssl', 'genpkey', '-algorithm', 'ED25519', '-out', str(key)])
        key.chmod(0o600)
        public = output / 'ISOLATED_TEST_OPERATOR_PUBLIC.pem'
        commands.call('isolated-test-public', ['openssl', 'pkey', '-in', str(key), '-pubout', '-out', str(public)])
        schemas = m.schema_inputs(repo, [repo / 'docs/development/DEV-10/migrations/001_isolated_identity_session.sql', repo / 'docs/development/DEV-11/migrations/001_isolated_mfa.sql'])
        inputs = dict(repo=str(repo), core=str(core), core_sha256=result['core_sha256'], base_helper=str(base), initial_trust_cli=str(cli), initial_trust_cli_sha256=result["trust_cli_sha256"], base_helper_sha256=result["base_helper_sha256"], web=str(web),
                      phase0=str(unpack / 'migrations/phase0.sql'), schema10=str(schemas[0]), schema11=str(schemas[1]),
                      schema3=str(unpack / 'migrations/20261210_identity_bootstrap.sql'), operator_key=str(key),
                      deployment_id='ft-isolated-' + a.source[:12], release_id='ft-operator-' + a.source[:12],
                      source_commit=a.source, source_tree=a.tree, source_epoch=int(m.git(repo, 'show', '-s', '--format=%ct', a.source)))
        input_file = private / 'package-inputs.json'
        input_file.write_text(json.dumps(inputs))
        input_file.chmod(0o600)
        commands.call('operator-kit-package', [str(node), '--version'])
        package_env = dict(env, GENEZIS_FT_CONTINUOUS="1", GENEZIS_FT_INITIAL_MODE='single-owner-v1', GENEZIS_FT_PROFILE='operator-v1', PATH=str(Path(node).parent) + os.pathsep + env.get('PATH', ''))
        commands.call('operator-kit-package', ['bash', str(repo / 'scripts/release/ft_package.sh'), str(input_file), str(output / 'kit')], env=package_env, timeout=120)
        result.update(kit_retained=True, kit_archive_sha256=hashlib.sha256((output / 'kit.tar.gz').read_bytes()).hexdigest())
        commands.call('continuous-input-check', ['python3', str(Path(__file__).with_name('FT_CONTINUOUS_CHECKS.py').resolve()), str(repo), str(output / 'kit')], env=package_env)
        signed = private / 'verified-kit'
        signed.mkdir()
        with tarfile.open(output / 'kit.tar.gz','r:gz') as archive_kit:
            archive_kit.extractall(signed,filter='data')
        inventory, signature = signed / 'KIT_SHA256SUMS', signed / 'KIT_SIGNATURE'
        commands.call('kit-signature',['openssl','pkeyutl','-verify','-rawin','-pubin','-inkey',str(public),
                                      '-in',str(inventory),'-sigfile',str(signature)])
        entries = {}
        for line in inventory.read_text().splitlines():
            digest, rel = line.split('  ',1)
            f = signed / rel
            m.require(rel not in entries and f.resolve().is_relative_to(signed) and sha(m.regular(f))==digest,'kit_digest')
            entries[rel] = digest
        module = signed / 'deploy/vds/ft_context.py'
        m.require(entries['deploy/vds/ft_context.py']=='dec3d9f1337f4b6531f1f7e1c857abfc1a787c3dfaa28656758bd027acd18dcb'
                  and entries['signed/bin/genezis-core']==sha(core)
                  and entries['operator/genezis-ft-base']==sha(base)
                  and entries['operator/genezis-ft-initial-trust']==sha(cli), 'kit_binding')
        result.update(continuous_inputs='PASS', module_origin='verified kit.tar.gz/deploy/vds/ft_context.py',
                      module_sha256=sha(module),inventory_sha256=sha(inventory),signature_sha256=sha(signature),
                      kit_provenance_sha256=sha(signed/'operator/provenance.json'),kit_signature='PASS')
        namespace = m.fixture_namespace(commands, private)
        pg = m.tls_pg(commands, private, containers)
        work, shots = private / 'work', private / 'shots'
        work.mkdir()
        shots.mkdir()
        values = dict(pg, CORE_BIN=str(core), NODE_BIN=str(node), CHROME_BIN='/usr/bin/false', REPO_ROOT=str(repo), WORK_DIR=str(work), SCREENSHOT_DIR=str(shots), E2E_SCRIPT=str(repo / 'docs/development/LIVE-ACTIVATION-01/live_activation_browser.mjs'), SCHEMA_10=str(schemas[0]), SCHEMA_11=str(schemas[1]), RELEASE_ARCHIVE=str(archive), SOURCE_COMMIT=a.source, SOURCE_TREE=a.tree, PLATFORM_BOT_TOKEN='123456789:AA' + secrets.token_urlsafe(32), WEBHOOK_SECRET=secrets.token_urlsafe(32), OWNER_TELEGRAM_USER_ID='10001')
        m.require(values.keys() == m.ENV_CONTRACT.keys(), 'ft_env_contract_drift')
        # Compile exactly once outside masked /etc; execute only the resulting
        # absolute test binary inside the existing isolated namespace.
        # Test-only copy: Cargo otherwise builds every package binary for integration tests.
        harness = private / 'harness'
        for name in ('Cargo.toml','Cargo.lock','crates','apps/core'):
            dst = harness / name
            dst.parent.mkdir(parents=True, exist_ok=True)
            if (repo / name).is_dir():
                shutil.copytree(repo / name, dst)
            else:
                shutil.copyfile(repo / name, dst)
        for src in repo.iterdir():
            if src.is_dir() and not src.name.startswith('.') and src.name not in ('crates','target','apps'):
                (harness / src.name).symlink_to(src, target_is_directory=True)
        manifest = harness / 'crates/runtime/Cargo.toml'
        manifest.write_text(manifest.read_text().split('[[bin]]')[0].replace('[package]', '[package]\nautobins = false'))
        _, built, _ = commands.call('scenario-compile-only', ['cargo', '+1.85.0', 'test', '--locked', '-p', 'genezis-runtime', '--features', 'ft-provisioning', '--test', 'ft_provisioning', '--no-run', '--message-format=json'], cwd=harness, timeout=1200)
        scenario_binary = m.test_binary(built, 'ft_provisioning').resolve()
        wrapper = private / 'scenario-binary.sh'
        wrapper.write_text(scenario_wrapper(scenario_binary, base, cli, module))
        wrapper.chmod(0o700)
        code, out, err = commands.call('ft-provisioning-single-scenario', m.namespace_target(namespace, wrapper, 'ft_provisioning', work, shots), env=dict(env, **{'LIVE_ACT_' + k: v for k, v in values.items()}), timeout=600, check=False)
        result['module_unchanged'] = sha(module)==result['module_sha256']
        result['continuous_scenario_marker'] = b'FT_CONTINUOUS_SCENARIO=PASS' in out
        ingest_diagnostics(result, out)
        ingest_diagnostics(result, err)
        metrics = result.get('refresh_metrics',{})
        evidence = (result.get('refresh_exit')==0 and metrics.get('overlap_ns',0)>0 and
                    len(metrics.get('session_statuses',[]))==metrics.get('probe_count') and
                    len(metrics.get('ready_statuses',[]))==metrics.get('ready_probe_count'))
        passed = evidence and result['module_unchanged'] and code == 0 and b'FT_CONTINUOUS_SCENARIO=PASS' in out and b'FT_PROVISIONING_SCENARIO=PASS' in out and re.search(rb'test result: ok\. 1 passed; 0 failed;', out) is not None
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
