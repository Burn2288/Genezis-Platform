"""S9 single DEV23 functional run: locked core_ops/regression tests, isolated TLS PG (blank), one body."""
import argparse
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import tempfile
import time
import uuid


SAFE_DIAG_TAG_RE = re.compile(r'^[A-Za-z0-9._-]{1,64}$')


def classify_safe_failure(stage, stdout_bytes, stderr_bytes, exc):
    """Return one strictly bounded [A-Za-z0-9._-]{1,64} diagnostic tag without raw paths or secrets."""
    fallback = type(exc).__name__
    msg = str(exc)
    if 'private material' in msg:
        return 'PRIVATE_OUTPUT_WITHHELD'
    if 'missing asserted criterion' in msg:
        return 'MISSING_CRITERION_MARKER'

    rendered_chunks = []
    for raw_line in (stdout_bytes or b'').splitlines():
        if raw_line.startswith(b'{'):
            try:
                obj = json.loads(raw_line)
            except Exception:
                continue
            if isinstance(obj, dict) and obj.get('reason') == 'compiler-message':
                msg_obj = obj.get('message')
                if isinstance(msg_obj, dict) and isinstance(msg_obj.get('rendered'), str):
                    rendered_chunks.append(msg_obj['rendered'])

    text = (
        '\n'.join(rendered_chunks)
        + '\n'
        + (stdout_bytes or b'').decode('utf-8', errors='replace')
        + '\n'
        + (stderr_bytes or b'').decode('utf-8', errors='replace')
    )

    m_panic = re.search(r'panicked at [^:\n]*?(?:^|[/\\\s])([A-Za-z0-9_.-]+\.rs):(\d+):', text, re.MULTILINE)
    m_test = re.search(r'test\s+([A-Za-z0-9_:]+)\s+\.\.\.\s+FAILED', text)

    tag = None
    if stage == 'functional' and m_panic:
        passed = re.findall(
            r'DEV23_CRITERION_(\d{2})=PASS',
            (stdout_bytes or b'').decode('utf-8', errors='replace'),
        )
        last_c = passed[-1] if passed else '00'
        tag = f'PANIC_C{last_c}_{m_panic.group(1)}_{m_panic.group(2)}'
    elif m_test:
        clean_name = m_test.group(1).replace('::', '.')
        if m_panic:
            candidate = f'TEST_{clean_name}_L{m_panic.group(2)}'
            tag = candidate if len(candidate) <= 64 else f'PANIC_{m_panic.group(1)}_{m_panic.group(2)}'
        else:
            tag = f'TEST_{clean_name}'
    elif m_panic:
        tag = f'PANIC_{m_panic.group(1)}_{m_panic.group(2)}'
    else:
        m_err_code = re.search(
            r'error\[(E\d{4})\][^\n]*\n\s*-->\s*(?:[^:\n]*[/\\])?([A-Za-z0-9_.-]+\.rs):(\d+)',
            text,
        )
        if m_err_code:
            tag = f'{m_err_code.group(1)}_{m_err_code.group(2)}_{m_err_code.group(3)}'
        else:
            m_err = re.search(
                r'error:[^\n]*\n\s*-->\s*(?:[^:\n]*[/\\])?([A-Za-z0-9_.-]+\.rs):(\d+)',
                text,
            )
            if m_err:
                tag = f'ERR_{m_err.group(1)}_{m_err.group(2)}'
            else:
                m_code_only = re.search(r'error\[(E\d{4})\]', text)
                if m_code_only:
                    tag = m_code_only.group(1)
                elif re.search(r'the lock file .* needs to be updated', text):
                    tag = 'CARGO_LOCK_OUTDATED'
                elif 'no matching package named' in text:
                    tag = 'CARGO_PKG_NOT_FOUND'
                elif 'failed to select a version' in text:
                    tag = 'CARGO_RESOLVE_FAILED'

    if tag is not None:
        tag = tag[:64]
        if SAFE_DIAG_TAG_RE.fullmatch(tag):
            return tag
    return fallback if SAFE_DIAG_TAG_RE.fullmatch(fallback) else 'RuntimeError'


def run(repo, output, schemas):
    if output.exists():
        raise ValueError('output already exists; preserve the prior attempt')
    output.mkdir(parents=True)
    steps = []
    containers = []
    created_network = None
    stage = 'preflight'
    last_cmd_stdout = b''
    last_cmd_stderr = b''
    result = dict(
        status='FAILED',
        production_ready=False,
        achieved_level='NONE',
        steps=steps,
    )
    private_values = [
        b'postgresql://',
        b'postgres://',
        b'-----BEGIN',
        b'PRIVATE KEY-----',
        b'DEV23_SECRET_LEAK',
        b'op_session_secret',
        b'server_mac_key_hex',
        b'op-sess-secret',
        b'op-jit-secret',
        b'op-appr-secret',
    ]

    def command(name, argv, data=None, check=True, public=False, timeout=120):
        nonlocal stage, last_cmd_stdout, last_cmd_stderr
        stage = name
        last_cmd_stdout = b''
        last_cmd_stderr = b''
        p = subprocess.run(argv, cwd=repo, input=data, capture_output=True, timeout=timeout)
        steps.append(dict(step=name, argv=argv, actual_exit=p.returncode))
        if public:
            if any(value in p.stdout or value in p.stderr for value in private_values):
                raise ValueError('private material in output; raw output withheld')
            (output / (name + '.stdout.txt')).write_bytes(p.stdout)
            (output / (name + '.stderr.txt')).write_bytes(p.stderr)
        if check and p.returncode:
            if not any(value in p.stdout or value in p.stderr for value in private_values):
                last_cmd_stdout = p.stdout
                last_cmd_stderr = p.stderr
            raise ValueError('command failed')
        return p

    def cargo_step(name, argv, env, timeout=1800):
        nonlocal stage, last_cmd_stdout, last_cmd_stderr
        stage = name
        last_cmd_stdout = b''
        last_cmd_stderr = b''
        p = subprocess.run(argv, cwd=repo, env=env, capture_output=True, timeout=timeout)
        steps.append(dict(step=name, argv=argv, actual_exit=p.returncode))
        (output / (name + '.stdout.txt')).write_bytes(p.stdout)
        (output / (name + '.stderr.txt')).write_bytes(p.stderr)
        if p.returncode:
            last_cmd_stdout = p.stdout
            last_cmd_stderr = p.stderr
            raise ValueError(name + ' failed')
        return p

    with tempfile.TemporaryDirectory(prefix='dev23-functional-private-') as tmp:
        private = Path(tmp)
        try:
            result['source'] = command('source', ['git', 'rev-parse', 'HEAD']).stdout.decode().strip()
            result['tree'] = command('tree', ['git', 'rev-parse', 'HEAD^{tree}']).stdout.decode().strip()
            if command('clean', ['git', 'status', '--porcelain']).stdout:
                raise ValueError('commit the composed inputs before the single run')
            for schema in schemas:
                if not schema.is_file() or schema.is_symlink():
                    raise ValueError('missing schema')

            env = dict(os.environ, CARGO_TARGET_DIR=str(private / 'target'), CARGO_INCREMENTAL='0')
            for key in ('RUSTFLAGS', 'RUSTDOCFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER'):
                env.pop(key, None)

            cargo_step(
                'unit-core',
                ['cargo', '+1.85.0', 'test', '-p', 'genezis-core', '--locked'],
                env,
            )
            cargo_step(
                'unit-core-ops',
                ['cargo', '+1.85.0', 'test', '-p', 'genezis-runtime', '--lib', 'core_ops', '--locked'],
                env,
            )
            cargo_step(
                'regression-dev20-22',
                [
                    'cargo', '+1.85.0', 'test',
                    '-p', 'genezis-runtime',
                    '--lib',
                    '--features', 'dev07-isolated-harness',
                    '--locked',
                    '--', 'support_tickets::', 'op_case::', 'privacy::',
                ],
                env,
            )

            p_core = cargo_step(
                'build-core',
                [
                    'cargo', '+1.85.0', 'build',
                    '--release',
                    '--bin', 'genezis-core',
                    '--locked',
                    '--message-format=json',
                ],
                env,
            )
            core_artifacts = [
                json.loads(line) for line in p_core.stdout.splitlines() if line.startswith(b'{')
            ]
            core_bins = {
                v['executable']
                for v in core_artifacts
                if v.get('reason') == 'compiler-artifact'
                and v.get('executable')
                and v['target']['name'] == 'genezis-core'
            }
            if len(core_bins) != 1:
                raise ValueError('expected one built genezis-core binary')
            core_bin = next(iter(core_bins))

            p_test = cargo_step(
                'build-functional',
                [
                    'cargo', '+1.85.0', 'test',
                    '-p', 'genezis-runtime',
                    '--test', 'dev23_functional',
                    '--features', 'dev07-isolated-harness',
                    '--locked',
                    '--no-run',
                    '--message-format=json',
                ],
                env,
            )
            test_artifacts = [
                json.loads(line) for line in p_test.stdout.splitlines() if line.startswith(b'{')
            ]
            probe_bins = {
                v['executable']
                for v in test_artifacts
                if v.get('reason') == 'compiler-artifact'
                and v.get('executable')
                and v['target']['name'] == 'dev23_functional'
            }
            if len(probe_bins) != 1:
                raise ValueError('expected one built dev23_functional test target')
            probe_bin = next(iter(probe_bins))

            suffix = uuid.uuid4().hex[:8]
            network, pg, probe = ['s9-dev23-' + part + '-' + suffix for part in ('net', 'pg', 'probe')]

            command(
                'ca',
                [
                    'openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(private / 'ca.key'),
                    '-out', str(private / 'ca.crt'),
                    '-days', '1',
                    '-subj', '/CN=DEV23 isolated synthetic CA',
                    '-addext', 'basicConstraints=critical,CA:TRUE',
                    '-addext', 'keyUsage=critical,keyCertSign,cRLSign',
                ],
            )
            command(
                'leaf',
                [
                    'openssl', 'req', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(private / 'server.key'),
                    '-out', str(private / 'server.csr'),
                    '-subj', '/CN=dev10-s4-db',
                ],
            )
            (private / 'ext').write_text(
                'subjectAltName=DNS:dev10-s4-db,DNS:dev11-db\nextendedKeyUsage=serverAuth\n',
                encoding='utf-8',
            )
            command(
                'sign',
                [
                    'openssl', 'x509', '-req',
                    '-in', str(private / 'server.csr'),
                    '-CA', str(private / 'ca.crt'),
                    '-CAkey', str(private / 'ca.key'),
                    '-CAcreateserial',
                    '-out', str(private / 'server.crt'),
                    '-days', '1',
                    '-extfile', str(private / 'ext'),
                ],
            )

            command('network', ['docker', 'network', 'create', '--internal', network])
            created_network = network

            command(
                'pg-create',
                [
                    'docker', 'create',
                    '--name', pg,
                    '--network', network,
                    '--network-alias', 'dev10-s4-db',
                    '--network-alias', 'dev11-db',
                    '--tmpfs', '/var/lib/postgresql/data',
                    '-e', 'POSTGRES_HOST_AUTH_METHOD=trust',
                    'postgres:16.8-alpine',
                    'sh', '-c',
                    'chown postgres:postgres /tmp/server.key /tmp/server.crt; '
                    'chmod 600 /tmp/server.key; '
                    'exec docker-entrypoint.sh postgres -c ssl=on '
                    '-c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key',
                ],
            )
            containers.append(pg)

            for name in ('server.key', 'server.crt'):
                command('pg-copy-' + name, ['docker', 'cp', str(private / name), pg + ':/tmp/' + name])
            command('pg-start', ['docker', 'start', pg])

            deadline = time.monotonic() + 30
            while command(
                'pg-ready',
                ['docker', 'exec', pg, 'pg_isready', '-h', '127.0.0.1', '-U', 'postgres'],
                check=False,
            ).returncode:
                if time.monotonic() > deadline:
                    raise ValueError('PG not ready')
                time.sleep(0.2)

            # DEV-23 Criterion 02 strictly requires a 100% blank default `postgres` DB (0 public tables).
            # Never apply pre-existing schema SQL to `postgres`.
            blank_check = command(
                'pg-blank-check',
                [
                    'docker', 'exec', pg,
                    'psql', '-h', '127.0.0.1', '-U', 'postgres', '-X', '-tAc',
                    "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public';",
                ],
            )
            if blank_check.stdout.decode().strip() != '0':
                raise ValueError('expected blank postgres database for DEV-23 install')

            db_secret = secrets.token_urlsafe(24)
            credential = 'postgresql://postgres:' + db_secret + '@dev10-s4-db:5432/postgres'
            adapter_secret = 'dev23-synth-adapter-' + secrets.token_urlsafe(24)
            private_values.extend([credential.encode(), db_secret.encode(), adapter_secret.encode()])

            command(
                'probe-create',
                [
                    'docker', 'create',
                    '--name', probe,
                    '--network', network,
                    '--tmpfs', '/run/dev23-secrets',
                    '--tmpfs', '/private:mode=0700',
                    'debian:trixie-slim',
                    'sleep', '600',
                ],
            )
            containers.append(probe)

            command('core-bin-copy', ['docker', 'cp', core_bin, probe + ':/usr/local/bin/genezis-core'])
            command('probe-bin-copy', ['docker', 'cp', probe_bin, probe + ':/probe'])
            command('ca-copy', ['docker', 'cp', str(private / 'ca.crt'), probe + ':/ca.crt'])
            command('probe-start', ['docker', 'start', probe])

            adapter_json = json.dumps({'token': adapter_secret})
            script = (
                'mkdir -p /run/dev23-secrets/database /private/dev23; '
                "printf %s '" + credential + "' > /run/dev23-secrets/database/1; "
                "printf %s '" + adapter_json + "' > /run/dev23-secrets/adapter.json; "
                'chown -R 10001:10001 /run/dev23-secrets /private; '
                'chmod 755 /run/dev23-secrets /probe /usr/local/bin/genezis-core; '
                'chmod 700 /run/dev23-secrets/database /private /private/dev23; '
                'chmod 600 /run/dev23-secrets/database/1 /run/dev23-secrets/adapter.json; '
                'chmod 644 /ca.crt'
            )
            command('private-provision', ['docker', 'exec', '-i', probe, 'sh', '-s'], data=script.encode())

            argv = [
                'docker', 'exec',
                '-e', 'DEV23_CORE_BIN=/usr/local/bin/genezis-core',
                '-e', 'DEV23_CA_CERT=/ca.crt',
                '-e', 'DEV23_DB_SECRET_FILE=/run/dev23-secrets/database/1',
                '-e', 'DEV23_ADAPTER_FILE=/run/dev23-secrets/adapter.json',
                '-e', 'DEV23_WORK_DIR=/private/dev23',
                '--user', '10001:10001',
                probe,
                '/probe',
                '--exact', 'dev23_functional',
                '--ignored',
                '--nocapture',
                '--test-threads=1',
            ]
            stage = 'functional'
            last_cmd_stdout = b''
            last_cmd_stderr = b''
            process = subprocess.Popen(argv, cwd=repo, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                stdout, stderr = process.communicate(timeout=300)
            finally:
                if process.poll() is None:
                    process.kill()
                    process.communicate()
            p = subprocess.CompletedProcess(argv, process.returncode, stdout, stderr)
            steps.append(dict(step='functional', argv=argv, actual_exit=p.returncode))

            if any(value in stdout or value in stderr for value in private_values):
                raise ValueError('private material in functional output; withheld')
            last_cmd_stdout = stdout
            last_cmd_stderr = stderr
            (output / 'functional.stdout.txt').write_bytes(stdout)
            (output / 'functional.stderr.txt').write_bytes(stderr)

            stage = 'functional'
            if p.returncode:
                raise ValueError('actual functional body failed')
            if not re.search(rb'test result: ok\. 1 passed; 0 failed; 0 ignored;', p.stdout):
                raise ValueError('no actual single test body')
            for number in range(1, 11):
                if ('DEV23_CRITERION_%02d=PASS' % number).encode() not in p.stdout:
                    raise ValueError('missing asserted criterion')

            result.update(
                status='FUNCTIONAL_SCENARIOS_PASSED',
                criteria={str(n): 'PASS' for n in range(1, 11)},
            )
        except Exception as error:
            diag_class = classify_safe_failure(stage, last_cmd_stdout, last_cmd_stderr, error)
            result.update(status='FAILED', failed_stage=stage, failure_class=diag_class)
        finally:
            clean = True
            for container in reversed(containers):
                try:
                    rc = command('cleanup-container', ['docker', 'rm', '-f', '-v', container], check=False).returncode
                    clean = (rc == 0) and clean
                except Exception:
                    clean = False
            if created_network:
                try:
                    rc = command('cleanup-network', ['docker', 'network', 'rm', created_network], check=False).returncode
                    clean = (rc == 0) and clean
                except Exception:
                    clean = False
            result['cleanup_ok'] = clean
            if not clean:
                result['status'] = 'FAILED'
                result.setdefault('failed_stage', 'cleanup')
                result.setdefault('failure_class', 'CleanupError')

    (output / 'RESULT.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')

    build_steps = ('unit-core', 'unit-core-ops', 'regression-dev20-22', 'build-core', 'build-functional')
    build_step_exits = [row['actual_exit'] for row in steps if row['step'] in build_steps]
    if not build_step_exits:
        build_exit = None
    elif any(code != 0 for code in build_step_exits):
        build_exit = next(code for code in build_step_exits if code != 0)
    elif len(build_step_exits) == len(build_steps):
        build_exit = 0
    else:
        build_exit = None

    functional_exits = [row['actual_exit'] for row in steps if row['step'] == 'functional']
    test_exit = functional_exits[-1] if functional_exits else None

    summary = {
        'status': result['status'],
        'source': result.get('source'),
        'tree': result.get('tree'),
        'failed_stage': result.get('failed_stage'),
        'failure_class': result.get('failure_class'),
        'cleanup_ok': result['cleanup_ok'],
        'production_ready': False,
        'achieved_level': 'NONE',
        'build_exit': build_exit,
        'test_exit': test_exit,
        'GUI_NOT_RUN': True,
    }
    if 'criteria' in result:
        summary['criteria'] = result['criteria']

    (output / 'RESULT_SUMMARY.json').write_text(json.dumps(summary, indent=2) + '\n', encoding='utf-8')
    print(json.dumps({key: value for key, value in result.items() if key != 'steps'}))
    return 0 if result['status'] == 'FUNCTIONAL_SCENARIOS_PASSED' else 1


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[3])
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--schema', type=Path, action='append', default=[])
    parser.add_argument('--run-once', action='store_true', required=True)
    args = parser.parse_args()
    raise SystemExit(
        run(args.repo.resolve(), args.output.resolve(), [p.resolve() for p in args.schema])
    )
