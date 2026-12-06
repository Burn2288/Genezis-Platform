"""S9 single DEV24 functional run: locked unit/domain regressions, release genezis-core, isolated TLS PG (blank postgres + dev24_core), dev23_functional + dev24_functional."""
import argparse
import base64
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

    stdout_text = (stdout_bytes or b'').decode('utf-8', errors='replace')
    stderr_text = (stderr_bytes or b'').decode('utf-8', errors='replace')
    text = '\n'.join(rendered_chunks) + '\n' + stdout_text + '\n' + stderr_text

    m_panic = re.search(
        r'panicked at [^:\n]*?(?:^|[/\\\s])([A-Za-z0-9_.-]+\.rs):(\d+):',
        text,
        re.MULTILINE,
    )
    m_test = re.search(r'test\s+([A-Za-z0-9_:]+)\s+\.\.\.\s+FAILED', text)

    tag = None
    if stage in ('dev23-functional', 'dev24-functional') and m_panic:
        prefix = '23' if stage == 'dev23-functional' else '24'
        marker_pat = r'DEV' + prefix + r'_CRITERION_(\d{2})=PASS'
        passed = re.findall(marker_pat, stdout_text)
        last_c = passed[-1] if passed else '00'
        tag = f'PANIC_{prefix}_C{last_c}_{m_panic.group(1)}_{m_panic.group(2)}'
    elif m_test:
        clean_name = m_test.group(1).replace('::', '.')
        if m_panic:
            candidate = f'TEST_{clean_name}_L{m_panic.group(2)}'
            tag = (
                candidate
                if len(candidate) <= 64
                else f'PANIC_{m_panic.group(1)}_{m_panic.group(2)}'
            )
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


def resolve_dev10_11_schemas(repo, schemas):
    """Resolve DEV-10 & DEV-11 isolated migration files (non-symlink regular files)."""
    default_10 = repo / 'docs/development/DEV-10/migrations/001_isolated_identity_session.sql'
    default_11 = repo / 'docs/development/DEV-11/migrations/001_isolated_mfa.sql'
    schema_10 = None
    schema_11 = None
    for s in schemas:
        if not s.is_file() or s.is_symlink():
            raise ValueError('missing schema')
        name = s.name.lower()
        if 'identity' in name or 'dev-10' in str(s).lower():
            schema_10 = s
        elif 'mfa' in name or 'dev-11' in str(s).lower():
            schema_11 = s
    if schema_10 is None:
        schema_10 = schemas[0] if len(schemas) >= 1 else default_10
    if schema_11 is None:
        schema_11 = schemas[1] if len(schemas) >= 2 else default_11
    for s in (schema_10, schema_11):
        if not s.is_file() or s.is_symlink():
            raise ValueError('missing schema')
    return schema_10, schema_11


def extract_single_artifact_exe(stdout_bytes, target_name):
    artifacts = [
        json.loads(line) for line in stdout_bytes.splitlines() if line.startswith(b'{')
    ]
    bins = {
        v['executable']
        for v in artifacts
        if v.get('reason') == 'compiler-artifact'
        and v.get('executable')
        and v['target']['name'] == target_name
    }
    if len(bins) != 1:
        raise ValueError(f'expected one built {target_name} binary')
    return next(iter(bins))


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
        b'DEV24_SENSITIVE_TICKET_BODY_SECRET',
        b'DEV24_STAFF_ONLY_SECRET_NOTE',
        b'DEV24_PRIVATE_CUSTODY_NOTE_ONLY',
        b'DEV24_MARKER_CRED_A',
        b'DEV24_CREDENTIAL_SECRET',
        b'op_session_secret',
        b'server_mac_key_hex',
        b'op-sess-secret',
        b'op-jit-secret',
        b'op-appr-secret',
        b'X-Worker-Session-Cookie',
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

    def run_probe_binary(step_name, argv, timeout_secs):
        nonlocal stage, last_cmd_stdout, last_cmd_stderr
        stage = step_name
        last_cmd_stdout = b''
        last_cmd_stderr = b''
        process = subprocess.Popen(argv, cwd=repo, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            stdout, stderr = process.communicate(timeout=timeout_secs)
        finally:
            if process.poll() is None:
                process.kill()
                process.communicate()
        p = subprocess.CompletedProcess(argv, process.returncode, stdout, stderr)
        steps.append(dict(step=step_name, argv=argv, actual_exit=p.returncode))
        last_cmd_stdout = stdout
        last_cmd_stderr = stderr
        return p

    with tempfile.TemporaryDirectory(prefix='dev24-functional-private-') as tmp:
        private = Path(tmp)
        try:
            result['source'] = command('source', ['git', 'rev-parse', 'HEAD']).stdout.decode().strip()
            result['tree'] = command('tree', ['git', 'rev-parse', 'HEAD^{tree}']).stdout.decode().strip()
            if command('clean', ['git', 'status', '--porcelain']).stdout:
                raise ValueError('commit the composed inputs before the single run')
            schema_10, schema_11 = resolve_dev10_11_schemas(repo, schemas)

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
                'regression-domains',
                [
                    'cargo', '+1.85.0', 'test',
                    '-p', 'genezis-runtime',
                    '--lib',
                    '--features', 'dev07-isolated-harness',
                    '--locked',
                    '--',
                    'support_tickets::', 'op_case::', 'privacy::',
                    'project_team::', 'byob::', 'event_inbox::',
                    'effect_outbox::', 'rules::', 'rule_automation::',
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
            core_bin = extract_single_artifact_exe(p_core.stdout, 'genezis-core')

            p_test23 = cargo_step(
                'build-dev23-functional',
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
            probe23_bin = extract_single_artifact_exe(p_test23.stdout, 'dev23_functional')

            p_test24 = cargo_step(
                'build-dev24-functional',
                [
                    'cargo', '+1.85.0', 'test',
                    '-p', 'genezis-runtime',
                    '--test', 'dev24_functional',
                    '--features', 'dev07-isolated-harness',
                    '--locked',
                    '--no-run',
                    '--message-format=json',
                ],
                env,
            )
            probe24_bin = extract_single_artifact_exe(p_test24.stdout, 'dev24_functional')

            suffix = uuid.uuid4().hex[:8]
            network, pg, probe = ['s9-dev24-' + part + '-' + suffix for part in ('net', 'pg', 'probe')]

            command(
                'ca',
                [
                    'openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(private / 'ca.key'),
                    '-out', str(private / 'ca.crt'),
                    '-days', '1',
                    '-subj', '/CN=DEV24 isolated synthetic CA',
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

            # Verify blank `postgres` DB (0 public tables) for DEV-23 Criterion 02 install.
            blank_pg = command(
                'pg-blank-postgres',
                [
                    'docker', 'exec', pg,
                    'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'postgres', '-X', '-tAc',
                    "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public';",
                ],
            )
            if blank_pg.stdout.decode().strip() != '0':
                raise ValueError('expected blank postgres database for DEV-23 install')

            # Create dedicated `dev24_core` DB and verify 0 public tables for DEV-24 Criterion 01 install.
            command(
                'pg-create-dev24-db',
                [
                    'docker', 'exec', pg,
                    'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'postgres', '-X', '-v', 'ON_ERROR_STOP=1',
                    '-c', 'CREATE DATABASE dev24_core;',
                ],
            )
            blank_24 = command(
                'pg-blank-dev24-core',
                [
                    'docker', 'exec', pg,
                    'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'dev24_core', '-X', '-tAc',
                    "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public';",
                ],
            )
            if blank_24.stdout.decode().strip() != '0':
                raise ValueError('expected blank dev24_core database for DEV-24 install')

            db_secret_23 = secrets.token_urlsafe(24)
            cred_23 = 'postgresql://postgres:' + db_secret_23 + '@dev10-s4-db:5432/postgres'
            mac_23 = base64.urlsafe_b64encode(secrets.token_bytes(32)).rstrip(b'=').decode()
            adapter_23 = 'dev23-synth-adapter-' + secrets.token_urlsafe(24)

            db_secret_24 = secrets.token_urlsafe(24)
            cred_24 = 'postgresql://postgres:' + db_secret_24 + '@dev10-s4-db:5432/dev24_core'
            mac_24 = base64.urlsafe_b64encode(secrets.token_bytes(32)).rstrip(b'=').decode()
            adapter_24 = 'dev24-synth-adapter-' + secrets.token_urlsafe(24)

            private_values.extend([
                cred_23.encode(), db_secret_23.encode(), mac_23.encode(), adapter_23.encode(),
                cred_24.encode(), db_secret_24.encode(), mac_24.encode(), adapter_24.encode(),
            ])

            command(
                'probe-create',
                [
                    'docker', 'create',
                    '--name', probe,
                    '--network', network,
                    '--tmpfs', '/run/dev23-secrets',
                    '--tmpfs', '/run/dev24-secrets',
                    '--tmpfs', '/private:mode=0700',
                    'debian:trixie-slim',
                    'sleep', '900',
                ],
            )
            containers.append(probe)

            command('core-bin-copy', ['docker', 'cp', core_bin, probe + ':/usr/local/bin/genezis-core'])
            command('probe23-bin-copy', ['docker', 'cp', probe23_bin, probe + ':/probe23'])
            command('probe24-bin-copy', ['docker', 'cp', probe24_bin, probe + ':/probe24'])
            command('ca-copy', ['docker', 'cp', str(private / 'ca.crt'), probe + ':/ca.crt'])
            command('probe-start', ['docker', 'start', probe])

            command('schemas-mkdir', ['docker', 'exec', probe, 'mkdir', '-p', '/schemas'])
            command('schema10-copy', ['docker', 'cp', str(schema_10), probe + ':/schemas/001_dev10.sql'])
            command('schema11-copy', ['docker', 'cp', str(schema_11), probe + ':/schemas/001_dev11.sql'])

            adapter_23_json = json.dumps({'token': adapter_23})
            adapter_24_json = json.dumps({'token': adapter_24})
            script = (
                'mkdir -p /run/dev23-secrets/database /run/dev23-secrets/dev10_session_mac '
                '/run/dev24-secrets/database /run/dev24-secrets/dev10_session_mac '
                '/private/dev23 /private/byob23 /private/dev24 /private/byob24 /private/dev24-storage; '
                "printf %s '" + cred_23 + "' > /run/dev23-secrets/database/1; "
                "printf %s '" + mac_23 + "' > /run/dev23-secrets/dev10_session_mac/1; "
                "printf %s '" + adapter_23_json + "' > /run/dev23-secrets/adapter.json; "
                "printf %s '" + cred_24 + "' > /run/dev24-secrets/database/1; "
                "printf %s '" + mac_24 + "' > /run/dev24-secrets/dev10_session_mac/1; "
                "printf %s '" + adapter_24_json + "' > /run/dev24-secrets/adapter.json; "
                'chown -R 10001:10001 /run/dev23-secrets /run/dev24-secrets /private; '
                'chmod 755 /run/dev23-secrets /run/dev24-secrets /schemas /probe23 /probe24 /usr/local/bin/genezis-core; '
                'chmod 700 /run/dev23-secrets/database /run/dev23-secrets/dev10_session_mac '
                '/run/dev24-secrets/database /run/dev24-secrets/dev10_session_mac '
                '/private /private/dev23 /private/byob23 /private/dev24 /private/byob24 /private/dev24-storage; '
                'chmod 600 /run/dev23-secrets/database/1 /run/dev23-secrets/dev10_session_mac/1 '
                '/run/dev23-secrets/adapter.json /run/dev24-secrets/database/1 '
                '/run/dev24-secrets/dev10_session_mac/1 /run/dev24-secrets/adapter.json; '
                'chmod 644 /ca.crt /schemas/001_dev10.sql /schemas/001_dev11.sql'
            )
            command('private-provision', ['docker', 'exec', '-i', probe, 'sh', '-s'], data=script.encode())

            # 1. Run DEV-23 functional suite (updated with real B23-04 handlers).
            argv23 = [
                'docker', 'exec',
                '-e', 'DEV23_CORE_BIN=/usr/local/bin/genezis-core',
                '-e', 'DEV23_CA_CERT=/ca.crt',
                '-e', 'DEV23_DB_SECRET_FILE=/run/dev23-secrets/database/1',
                '-e', 'DEV23_ADAPTER_FILE=/run/dev23-secrets/adapter.json',
                '-e', 'DEV23_WORK_DIR=/private/dev23',
                '-e', 'DEV23_BOOTSTRAP_SECRETS_DIR=/run/dev23-secrets',
                '-e', 'DEV23_BYOB_CUSTODY_ROOT=/private/byob23',
                '-e', 'DEV23_SCHEMA_10=/schemas/001_dev10.sql',
                '-e', 'DEV23_SCHEMA_11=/schemas/001_dev11.sql',
                '-e', 'DEV13_CA_FILE=/ca.crt',
                '-e', 'DEV13_DB_HOST=dev10-s4-db',
                '-e', 'DEV13_DB_PORT=5432',
                '-e', 'DEV13_DB_NAME=postgres',
                '-e', 'DEV13_SECRET_ROOT=/run/dev23-secrets',
                '-e', 'DEV14_CUSTODY_ROOT=/private/byob23',
                '--user', '10001:10001',
                probe,
                '/probe23',
                '--exact', 'dev23_functional',
                '--ignored',
                '--nocapture',
                '--test-threads=1',
            ]
            p23 = run_probe_binary('dev23-functional', argv23, timeout_secs=360)

            # 2. Run DEV-24 unified 10-criterion Core acceptance suite (only if dev23 passed).
            p24 = None
            if p23.returncode == 0:
                argv24 = [
                    'docker', 'exec',
                    '-e', 'DEV24_CORE_BIN=/usr/local/bin/genezis-core',
                    '-e', 'DEV24_CA_CERT=/ca.crt',
                    '-e', 'DEV24_DB_SECRET_FILE=/run/dev24-secrets/database/1',
                    '-e', 'DEV24_ADAPTER_FILE=/run/dev24-secrets/adapter.json',
                    '-e', 'DEV24_WORK_DIR=/private/dev24',
                    '-e', 'DEV24_BOOTSTRAP_SECRETS_DIR=/run/dev24-secrets',
                    '-e', 'DEV24_BYOB_CUSTODY_ROOT=/private/byob24',
                    '-e', 'DEV24_SCHEMA_10=/schemas/001_dev10.sql',
                    '-e', 'DEV24_SCHEMA_11=/schemas/001_dev11.sql',
                    '-e', 'DEV13_CA_FILE=/ca.crt',
                    '-e', 'DEV13_DB_HOST=dev10-s4-db',
                    '-e', 'DEV13_DB_PORT=5432',
                    '-e', 'DEV13_DB_NAME=dev24_core',
                    '-e', 'DEV13_SECRET_ROOT=/run/dev24-secrets',
                    '-e', 'DEV14_CUSTODY_ROOT=/private/byob24',
                    '-e', 'DEV22_PRIVACY_STORAGE_ROOT=/private/dev24-storage',
                    '-e', 'DEV22_PRIVATE_STORAGE_DIR=/private/dev24-storage',
                    '--user', '10001:10001',
                    probe,
                    '/probe24',
                    '--exact', 'dev24_functional',
                    '--ignored',
                    '--nocapture',
                    '--test-threads=1',
                ]
                p24 = run_probe_binary('dev24-functional', argv24, timeout_secs=420)

            # Collect any BYOB custody `.token` secrets generated inside /private/byob23 & /private/byob24.
            tok_scan = subprocess.run(
                [
                    'docker', 'exec', probe, 'sh', '-c',
                    'for f in /private/byob23/*.token /private/byob24/*.token; do '
                    '[ -f "$f" ] && cat "$f" && printf "\\n"; done',
                ],
                cwd=repo,
                capture_output=True,
                timeout=30,
            )
            for tok_line in tok_scan.stdout.splitlines():
                tok = tok_line.strip()
                if len(tok) >= 8:
                    private_values.append(tok)

            combined_stdout = p23.stdout + (b'\n' + p24.stdout if p24 is not None else b'')
            combined_stderr = p23.stderr + (b'\n' + p24.stderr if p24 is not None else b'')

            if any(value in combined_stdout or value in combined_stderr for value in private_values):
                stage = 'dev24-functional' if p24 is not None else 'dev23-functional'
                last_cmd_stdout = b''
                last_cmd_stderr = b''
                raise ValueError('private material in functional output; withheld')

            (output / 'functional.stdout.txt').write_bytes(combined_stdout)
            (output / 'functional.stderr.txt').write_bytes(combined_stderr)

            stage = 'dev23-functional'
            last_cmd_stdout = p23.stdout
            last_cmd_stderr = p23.stderr
            if p23.returncode:
                raise ValueError('dev23_functional failed')
            if not re.search(rb'test result: ok\. 1 passed; 0 failed; 0 ignored;', p23.stdout):
                raise ValueError('no actual single dev23 test body')
            for number in range(1, 11):
                if ('DEV23_CRITERION_%02d=PASS' % number).encode() not in p23.stdout:
                    raise ValueError('missing asserted criterion')

            stage = 'dev24-functional'
            last_cmd_stdout = p24.stdout
            last_cmd_stderr = p24.stderr
            if p24.returncode:
                raise ValueError('dev24_functional failed')
            if not re.search(rb'test result: ok\. 1 passed; 0 failed; 0 ignored;', p24.stdout):
                raise ValueError('no actual single dev24 test body')
            for number in range(1, 11):
                if ('DEV24_CRITERION_%02d=PASS' % number).encode() not in p24.stdout:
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
                    rc = command(
                        'cleanup-container',
                        ['docker', 'rm', '-f', '-v', container],
                        check=False,
                    ).returncode
                    clean = (rc == 0) and clean
                except Exception:
                    clean = False
            if created_network:
                try:
                    rc = command(
                        'cleanup-network',
                        ['docker', 'network', 'rm', created_network],
                        check=False,
                    ).returncode
                    clean = (rc == 0) and clean
                except Exception:
                    clean = False
            result['cleanup_ok'] = clean
            if not clean:
                result['status'] = 'FAILED'
                result.setdefault('failed_stage', 'cleanup')
                result.setdefault('failure_class', 'CleanupError')

    (output / 'RESULT.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')

    build_steps = (
        'unit-core',
        'unit-core-ops',
        'regression-domains',
        'build-core',
        'build-dev23-functional',
        'build-dev24-functional',
    )
    build_step_exits = [row['actual_exit'] for row in steps if row['step'] in build_steps]
    if not build_step_exits:
        build_exit = None
    elif any(code != 0 for code in build_step_exits):
        build_exit = next(code for code in build_step_exits if code != 0)
    elif len(build_step_exits) == len(build_steps):
        build_exit = 0
    else:
        build_exit = None

    func_steps = ('dev23-functional', 'dev24-functional')
    func_exits = [row['actual_exit'] for row in steps if row['step'] in func_steps]
    if not func_exits:
        test_exit = None
    elif any(code != 0 for code in func_exits):
        test_exit = next(code for code in func_exits if code != 0)
    elif len(func_exits) == len(func_steps):
        test_exit = 0
    else:
        test_exit = None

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

    (output / 'RESULT_SUMMARY.json').write_text(
        json.dumps(summary, indent=2) + '\n',
        encoding='utf-8',
    )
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
