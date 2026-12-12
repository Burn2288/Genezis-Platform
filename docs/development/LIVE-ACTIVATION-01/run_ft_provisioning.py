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
    result = dict(task='FT-SIMPLIFIED-PROVISIONING-01', source=a.source, tree=a.tree,
                  original_archive_source=ORIGINAL_SOURCE, original_archive_tree=ORIGINAL_TREE,
                  original_archive_sha256=ARCHIVE_SHA, original_archive_run=48617983071,
                  status='FAILED', scenario='NOT_RUN', cleanup_ok=False,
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
        shutil.copytree(unpack / 'web', web)
        owns_web = True
        helpers = m.historical_utilities(repo)
        _, node, _, _ = helpers.ensure_pinned_node(private)
        # The non-default feature changes product code. Exactly one Core build.
        commands.call('feature-core-build', ['cargo', '+1.85.0', 'build', '--locked', '--release', '-p', 'genezis-core', '--features', 'genezis-runtime/ft-provisioning'], timeout=1200)
        core = m.regular(private / 'target/release/genezis-core')
        m.require(m.elf_x86_64(core.read_bytes()[:64]), 'feature_core_not_elf')
        # Build only S5 operator entry, never execute its ignored initializer here.
        _, built, _ = commands.call('base-helper-build', ['cargo', '+1.85.0', 'test', '--locked', '--release', '-p', 'genezis-runtime', '--features', 'ft-provisioning', '--test', 'ft_base', '--no-run', '--message-format=json'], timeout=1200)
        base = m.test_binary(built, 'ft_base')
        m.require(m.elf_x86_64(Path(base).read_bytes()[:64]), 'base_helper_not_elf')
        binaries = output / 'binaries'
        binaries.mkdir()
        for name, source in [('genezis-core', core), ('genezis-ft-base', Path(base))]:
            shutil.copyfile(source, binaries / name)
            (binaries / name).chmod(0o755)
        result.update(core_source=a.source, core_tree=a.tree,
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
        inputs = dict(repo=str(repo), core=str(core), base_helper=str(base), web=str(unpack / 'web'),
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
        # Compile outside masked /etc, then invoke the requested single cargo test
        # inside the same isolated namespace using this populated target cache.
        commands.call('scenario-compile-only', ['cargo', '+1.85.0', 'test', '--locked', '-p', 'genezis-runtime', '--features', 'ft-provisioning', '--test', 'ft_provisioning', '--no-run'], timeout=1200)
        cargo = subprocess.check_output(['rustup', 'which', '--toolchain', '1.85.0', 'cargo'], text=True).strip()
        rustc = subprocess.check_output(['rustup', 'which', '--toolchain', '1.85.0', 'rustc'], text=True).strip()
        wrapper = private / 'scenario-cargo.sh'
        exports = dict(CARGO_HOME=env.get('CARGO_HOME', str(Path.home() / '.cargo')), RUSTUP_HOME=env.get('RUSTUP_HOME', str(Path.home() / '.rustup')), CARGO_TARGET_DIR=str(private / 'target'), RUSTC=rustc, RUSTUP_TOOLCHAIN='1.85.0', CARGO_INCREMENTAL='0', GENEZIS_FT_PROFILE='operator-v1')
        wrapper.write_text('#!/bin/sh\nset -eu\n' + ''.join('export ' + k + '=' + shlex.quote(v) + '\n' for k, v in exports.items()) + 'export PATH=' + shlex.quote(str(Path(cargo).parent)) + ':"$PATH"\nexec ' + shlex.quote(cargo) + ' test --locked -p genezis-runtime --features ft-provisioning --test ft_provisioning -- --nocapture --test-threads=1\n')
        wrapper.chmod(0o700)
        code, out, err = commands.call('ft-provisioning-single-scenario', m.namespace_target(namespace, wrapper, 'ft_provisioning', work, shots), env=dict(env, **{'LIVE_ACT_' + k: v for k, v in values.items()}), timeout=240, check=False)
        passed = code == 0 and b'FT_PROVISIONING_SCENARIO=PASS' in out and re.search(rb'test result: ok\. 1 passed; 0 failed;', out) is not None
        result.update(scenario='PASS' if passed else 'FAILED', scenario_exit=code, status='SCENARIO_PASSED' if passed else 'SCENARIO_FAILED')
    except Exception:
        # Never publish captured compiler/runtime output or exception values.
        result['failure_class'] = 'FT_PREPARATION_OR_SCENARIO_FAILED'
    finally:
        result['last_stage'] = commands.stage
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
        # Cargo scenario ran as root in namespace; remove only this owned tempdir.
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
    for name in ('repo', 'archive', 'output', 'source', 'tree'):
        parser.add_argument('--' + name, required=True)
    raise SystemExit(main(parser.parse_args()))
