"""S9 single DEV22 functional run: locked target/example build, isolated TLS PG, one body."""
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


def run(repo, output, schemas):
    if output.exists():
        raise ValueError('output already exists; preserve the prior attempt')
    output.mkdir(parents=True)
    steps = []
    containers = []
    created_network = None
    stage = 'preflight'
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
        b'DEV22_CREDENTIAL_SECRET',
        b'DEV22_COOKIE_SECRET',
        b'DEV22_TOKEN_SECRET',
        b'DEV22_PRIVATE_EXPORT_LEAK',
    ]

    def command(name, argv, data=None, check=True, public=False, timeout=120):
        nonlocal stage
        stage = name
        p = subprocess.run(argv, cwd=repo, input=data, capture_output=True, timeout=timeout)
        steps.append(dict(step=name, argv=argv, actual_exit=p.returncode))
        if public:
            if any(value in p.stdout or value in p.stderr for value in private_values):
                raise ValueError('private material in output; raw output withheld')
            (output / (name + '.stdout.txt')).write_bytes(p.stdout)
            (output / (name + '.stderr.txt')).write_bytes(p.stderr)
        if check and p.returncode:
            raise ValueError('command failed')
        return p

    with tempfile.TemporaryDirectory(prefix='dev22-functional-private-') as tmp:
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

            default_check_argv = [
                'cargo', '+1.85.0', 'check',
                '-p', 'genezis-runtime',
                '--locked',
            ]
            stage = 'default-check'
            p_check = subprocess.run(default_check_argv, cwd=repo, env=env, capture_output=True, timeout=1800)
            steps.append(dict(step=stage, argv=default_check_argv, actual_exit=p_check.returncode))
            (output / 'default-check.stdout.txt').write_bytes(p_check.stdout)
            (output / 'default-check.stderr.txt').write_bytes(p_check.stderr)
            if p_check.returncode:
                raise ValueError('default-check failed')

            example_argv = [
                'cargo', '+1.85.0', 'build',
                '-p', 'genezis-runtime',
                '--example', 'dev22_privacy',
                '--features', 'dev07-isolated-harness',
                '--locked',
            ]
            stage = 'example-build'
            p_example = subprocess.run(example_argv, cwd=repo, env=env, capture_output=True, timeout=1800)
            steps.append(dict(step=stage, argv=example_argv, actual_exit=p_example.returncode))
            (output / 'example-build.stdout.txt').write_bytes(p_example.stdout)
            (output / 'example-build.stderr.txt').write_bytes(p_example.stderr)
            if p_example.returncode:
                raise ValueError('example-build failed')

            build_argv = [
                'cargo', '+1.85.0', 'test',
                '-p', 'genezis-runtime',
                '--test', 'dev22_functional',
                '--features', 'dev07-isolated-harness',
                '--locked',
                '--no-run',
                '--message-format=json',
            ]
            stage = 'build'
            p = subprocess.run(build_argv, cwd=repo, env=env, capture_output=True, timeout=1800)
            steps.append(dict(step=stage, argv=build_argv, actual_exit=p.returncode))
            (output / 'build.stdout.txt').write_bytes(p.stdout)
            (output / 'build.stderr.txt').write_bytes(p.stderr)
            if p.returncode:
                raise ValueError('build failed')

            artifacts = [json.loads(line) for line in p.stdout.splitlines() if line.startswith(b'{')]
            binaries = {
                v['executable']
                for v in artifacts
                if v.get('reason') == 'compiler-artifact'
                and v.get('executable')
                and v['target']['name'] == 'dev22_functional'
            }
            if len(binaries) != 1:
                raise ValueError('expected one built target')
            binary = next(iter(binaries))

            suffix = uuid.uuid4().hex[:8]
            network, pg, probe = ['s9-dev22-' + part + '-' + suffix for part in ('net', 'pg', 'probe')]

            command(
                'ca',
                [
                    'openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(private / 'ca.key'),
                    '-out', str(private / 'ca.crt'),
                    '-days', '1',
                    '-subj', '/CN=DEV11 isolated synthetic CA',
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

            for index, schema in enumerate(schemas):
                command(
                    'schema-' + str(index),
                    ['docker', 'exec', '-i', pg, 'psql', '-h', '127.0.0.1', '-U', 'postgres', '-X', '-v', 'ON_ERROR_STOP=1'],
                    data=schema.read_bytes(),
                )

            db_secret = secrets.token_urlsafe(24)
            credential = 'postgresql://postgres:' + db_secret + '@dev10-s4-db:5432/postgres'
            mac = base64.urlsafe_b64encode(secrets.token_bytes(32)).rstrip(b'=').decode()
            private_values.extend([credential.encode(), db_secret.encode(), mac.encode()])

            command(
                'probe-create',
                [
                    'docker', 'create',
                    '--name', probe,
                    '--network', network,
                    '--tmpfs', '/run/dev10-secrets',
                    '--tmpfs', '/private:mode=0700',
                    'debian:trixie-slim',
                    'sleep', '600',
                ],
            )
            containers.append(probe)

            command('binary-copy', ['docker', 'cp', binary, probe + ':/probe'])
            command('ca-copy', ['docker', 'cp', str(private / 'ca.crt'), probe + ':/ca.crt'])
            command('probe-start', ['docker', 'start', probe])

            script = (
                'mkdir -p /run/dev10-secrets/database /run/dev10-secrets/dev10_session_mac '
                '/private/byob /private/dev22; '
            )
            script += "printf %s '" + credential + "' > /run/dev10-secrets/database/1; "
            script += "printf %s '" + mac + "' > /run/dev10-secrets/dev10_session_mac/1; "
            script += (
                'chown -R 10001:10001 /run/dev10-secrets /private; '
                'chmod 755 /run/dev10-secrets /probe; '
                'chmod 700 /run/dev10-secrets/database /run/dev10-secrets/dev10_session_mac '
                '/private /private/byob /private/dev22; '
                'chmod 600 /run/dev10-secrets/database/1 /run/dev10-secrets/dev10_session_mac/1; '
                'chmod 644 /ca.crt'
            )
            command('private-provision', ['docker', 'exec', '-i', probe, 'sh', '-s'], data=script.encode())

            argv = [
                'docker', 'exec',
                '-e', 'DEV22_PRIVATE_STORAGE_DIR=/private/dev22',
                '--user', '10001:10001',
                probe,
                '/probe',
                '--exact', 'dev22_functional',
                '--ignored',
                '--nocapture',
                '--test-threads=1',
            ]
            stage = 'functional'
            process = subprocess.Popen(argv, cwd=repo, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                stdout, stderr = process.communicate(timeout=300)
            finally:
                if process.poll() is None:
                    process.kill()
                    process.communicate()
            p = subprocess.CompletedProcess(argv, process.returncode, stdout, stderr)
            steps.append(dict(step='functional', argv=argv, actual_exit=p.returncode))

            # Observe only private synthetic BYOB files in memory; never publish their bytes
            # or dump /private/dev22 files to stdout or output/.
            custody = command(
                'private-custody-observation',
                [
                    'docker', 'exec',
                    '--user', '10001:10001',
                    probe,
                    'sh', '-c',
                    'for f in /private/byob/*.token; do test -f "$f" || continue; cat "$f"; printf "\\000"; done',
                ],
            )
            tokens = [value for value in custody.stdout.split(b'\0') if value]
            private_values.extend(tokens)

            if any(value in stdout or value in stderr for value in private_values):
                raise ValueError('private material in functional output; withheld')
            (output / 'functional.stdout.txt').write_bytes(stdout)
            (output / 'functional.stderr.txt').write_bytes(stderr)

            stage = 'functional'
            if p.returncode:
                raise ValueError('actual functional body failed')
            if not re.search(rb'test result: ok\. 1 passed; 0 failed; 0 ignored;', p.stdout):
                raise ValueError('no actual single test body')
            for number in range(2, 11):
                if ('DEV22_CRITERION_%02d=PASS' % number).encode() not in p.stdout:
                    raise ValueError('missing asserted criterion')

            result.update(
                status='FUNCTIONAL_SCENARIOS_PASSED',
                criteria={str(n): 'PASS' for n in range(1, 11)},
            )
        except Exception as error:
            result.update(status='FAILED', failed_stage=stage, failure_class=type(error).__name__)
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

    # Full local command trace stays LOCAL. Publish only bounded allowlisted summary/stdout.
    build_step_exits = [
        row['actual_exit']
        for row in steps
        if row['step'] in ('default-check', 'example-build', 'build')
    ]
    if not build_step_exits:
        build_exit = None
    elif any(code != 0 for code in build_step_exits):
        build_exit = next(code for code in build_step_exits if code != 0)
    elif len(build_step_exits) == 3:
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
    parser.add_argument('--schema', type=Path, action='append', required=True)
    parser.add_argument('--run-once', action='store_true', required=True)
    args = parser.parse_args()
    raise SystemExit(run(args.repo.resolve(), args.output.resolve(), [p.resolve() for p in args.schema]))
