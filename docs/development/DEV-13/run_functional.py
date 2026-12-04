"""S5 single DEV13 functional run: locked target build, isolated TLS PG, one body."""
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
    network = None
    stage = 'preflight'
    result = dict(status='FAILED', production_ready=False, achieved_level='NONE', steps=steps)
    private_values = []

    def command(name, argv, data=None, check=True, public=False, timeout=120):
        nonlocal stage
        stage = name
        p = subprocess.run(argv, cwd=repo, input=data, capture_output=True, timeout=timeout)
        steps.append(dict(step=name, argv=argv, actual_exit=p.returncode))
        if public:
            if any(value in p.stdout or value in p.stderr for value in private_values):
                raise ValueError('private material in output; raw output withheld')
            (output/(name+'.stdout.txt')).write_bytes(p.stdout)
            (output/(name+'.stderr.txt')).write_bytes(p.stderr)
        if check and p.returncode:
            raise ValueError('command failed')
        return p

    with tempfile.TemporaryDirectory(prefix='dev13-functional-private-') as tmp:
        private = Path(tmp)
        try:
            result['source'] = command('source', ['git', 'rev-parse', 'HEAD']).stdout.decode().strip()
            result['tree'] = command('tree', ['git', 'rev-parse', 'HEAD^{tree}']).stdout.decode().strip()
            if command('clean', ['git', 'status', '--porcelain']).stdout:
                raise ValueError('commit the composed inputs before the single run')
            for schema in schemas:
                if not schema.is_file() or schema.is_symlink():
                    raise ValueError('missing schema')
            env = dict(os.environ, CARGO_TARGET_DIR=str(private/'target'), CARGO_INCREMENTAL='0')
            for key in ('RUSTFLAGS', 'RUSTDOCFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER'):
                env.pop(key, None)
            argv = ['cargo', '+1.85.0', 'test', '-p', 'genezis-runtime', '--test', 'dev13_functional', '--features', 'dev07-isolated-harness', '--locked', '--no-run', '--message-format=json']
            stage = 'build'
            p = subprocess.run(argv, cwd=repo, env=env, capture_output=True, timeout=1800)
            steps.append(dict(step=stage, argv=argv, actual_exit=p.returncode))
            (output/'build.stdout.txt').write_bytes(p.stdout)
            (output/'build.stderr.txt').write_bytes(p.stderr)
            if p.returncode:
                raise ValueError('build failed')
            artifacts = [json.loads(line) for line in p.stdout.splitlines() if line.startswith(b'{')]
            binaries = {v['executable'] for v in artifacts if v.get('reason') == 'compiler-artifact' and v.get('executable') and v['target']['name'] == 'dev13_functional'}
            if len(binaries) != 1:
                raise ValueError('expected one built target')
            binary = next(iter(binaries))
            suffix = uuid.uuid4().hex[:8]
            network, pg, probe = ['s5-dev13-'+part+'-'+suffix for part in ('net', 'pg', 'probe')]
            command('ca', ['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', str(private/'ca.key'), '-out', str(private/'ca.crt'), '-days', '1', '-subj', '/CN=DEV11 isolated synthetic CA'])
            command('leaf', ['openssl', 'req', '-newkey', 'rsa:2048', '-nodes', '-keyout', str(private/'server.key'), '-out', str(private/'server.csr'), '-subj', '/CN=dev10-s4-db'])
            (private/'ext').write_text('subjectAltName=DNS:dev10-s4-db,DNS:dev11-db\nextendedKeyUsage=serverAuth\n')
            command('sign', ['openssl', 'x509', '-req', '-in', str(private/'server.csr'), '-CA', str(private/'ca.crt'), '-CAkey', str(private/'ca.key'), '-CAcreateserial', '-out', str(private/'server.crt'), '-days', '1', '-extfile', str(private/'ext')])
            command('network', ['docker', 'network', 'create', '--internal', network])
            containers.append(pg)
            command('pg-create', ['docker', 'create', '--name', pg, '--network', network, '--network-alias', 'dev10-s4-db', '--network-alias', 'dev11-db', '--tmpfs', '/var/lib/postgresql/data', '-e', 'POSTGRES_HOST_AUTH_METHOD=trust', 'postgres:16.8-alpine', 'sh', '-c', 'chown postgres:postgres /tmp/server.key /tmp/server.crt; chmod 600 /tmp/server.key; exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key'])
            for name in ('server.key', 'server.crt'):
                command('pg-copy-'+name, ['docker', 'cp', str(private/name), pg+':/tmp/'+name])
            command('pg-start', ['docker', 'start', pg])
            deadline = time.monotonic()+30
            while command('pg-ready', ['docker', 'exec', pg, 'pg_isready', '-h', '127.0.0.1', '-U', 'postgres'], check=False).returncode:
                if time.monotonic() > deadline:
                    raise ValueError('PG not ready')
                time.sleep(.2)
            for index, schema in enumerate(schemas):
                command('schema-'+str(index), ['docker', 'exec', '-i', pg, 'psql', '-h', '127.0.0.1', '-U', 'postgres', '-X', '-v', 'ON_ERROR_STOP=1'], data=schema.read_bytes())
            credential = 'postgresql://postgres:'+secrets.token_urlsafe(24)+'@dev10-s4-db:5432/postgres'
            mac = base64.urlsafe_b64encode(secrets.token_bytes(32)).rstrip(b'=').decode()
            private_values.extend([credential.encode(), mac.encode()])
            containers.append(probe)
            command('probe-create', ['docker', 'create', '--name', probe, '--network', network, '--tmpfs', '/run/dev10-secrets', '--tmpfs', '/private:mode=0700', 'debian:trixie-slim', 'sleep', '600'])
            command('binary-copy', ['docker', 'cp', binary, probe+':/probe'])
            command('ca-copy', ['docker', 'cp', str(private/'ca.crt'), probe+':/ca.crt'])
            command('probe-start', ['docker', 'start', probe])
            script = 'mkdir -p /run/dev10-secrets/database /run/dev10-secrets/dev10_session_mac; '
            script += "printf %s '"+credential+"' > /run/dev10-secrets/database/1; "
            script += "printf %s '"+mac+"' > /run/dev10-secrets/dev10_session_mac/1; "
            script += 'chown -R 10001:10001 /run/dev10-secrets /private; chmod 755 /run/dev10-secrets /probe; chmod 700 /run/dev10-secrets/database /run/dev10-secrets/dev10_session_mac /private; chmod 600 /run/dev10-secrets/database/1 /run/dev10-secrets/dev10_session_mac/1; chmod 644 /ca.crt'
            command('private-provision', ['docker', 'exec', '-i', probe, 'sh', '-s'], data=script.encode())
            argv = ['docker', 'exec', '--user', '10001:10001', probe, '/probe', '--exact', 'dev13_functional', '--ignored', '--nocapture', '--test-threads=1']
            stage = 'functional'
            process = subprocess.Popen(argv, cwd=repo, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                # One private bootstrap read: actual session selectors -> actual
                # established subject IDs for the SERVER-installed fixture roster.
                deadline = time.monotonic()+35
                while process.poll() is None:
                    selectors = command('fixture-selectors', ['docker', 'exec', probe, 'cat', '/private/sessions.json'], check=False)
                    if selectors.returncode == 0:
                        ids = json.loads(selectors.stdout)
                        if not (type(ids) is list and len(ids) == 4 and len(set(ids)) == 4 and all(type(v) is str and re.fullmatch(r'[A-Za-z0-9._:-]{1,128}', v) for v in ids)):
                            raise ValueError('invalid actual Session selectors')
                        fields = ','.join("'%s',(SELECT subject_id FROM dev10_identity.session WHERE id='%s' AND state IN ('ACTIVE','BOOTSTRAP'))" % (role, session) for role, session in zip(('target','reviewer_one','reviewer_two','invited'), ids))
                        sql = ('SELECT json_build_object('+fields+');').encode()
                        raw = command('fixture-roster-read', ['docker', 'exec', '-i', pg, 'psql', '-h', '127.0.0.1', '-U', 'postgres', '-X', '-v', 'ON_ERROR_STOP=1', '-At'], data=sql).stdout
                        roster = json.loads(raw)
                        if not all(type(v) is str and v for v in roster.values()) or len(set(roster.values())) != 4:
                            raise ValueError('four actual established identities required')
                        command('fixture-roster-install', ['docker', 'exec', '-i', probe, 'sh', '-c', 'cat > /private/roster.tmp && chmod 644 /private/roster.tmp && mv /private/roster.tmp /private/roster.json'], data=raw)
                        result['actual_distinct_identity_count'] = 4
                        break
                    if time.monotonic() > deadline:
                        raise ValueError('fixture rendezvous timed out')
                    time.sleep(.1)
                stage = 'functional'
                stdout, stderr = process.communicate(timeout=300)
            finally:
                if process.poll() is None:
                    process.kill()
                    process.communicate()
            p = subprocess.CompletedProcess(argv, process.returncode, stdout, stderr)
            steps.append(dict(step='functional', argv=argv, actual_exit=p.returncode))
            if any(value in stdout or value in stderr for value in private_values):
                raise ValueError('private material in functional output; withheld')
            (output/'functional.stdout.txt').write_bytes(stdout)
            (output/'functional.stderr.txt').write_bytes(stderr)
            if p.returncode:
                raise ValueError('actual functional body failed')
            if not re.search(rb'test result: ok\. 1 passed; 0 failed; 0 ignored;', p.stdout):
                raise ValueError('no actual single test body')
            for number in range(2, 11):
                if ('DEV13_CRITERION_%02d=PASS' % number).encode() not in p.stdout:
                    raise ValueError('missing asserted criterion')
            result.update(status='FUNCTIONAL_SCENARIOS_PASSED', criteria={str(n): 'PASS' for n in range(1, 11)})
        except Exception as error:
            result.update(status='FAILED', failed_stage=stage, failure_class=type(error).__name__)
        finally:
            clean = True
            for container in reversed(containers):
                clean = command('cleanup-container', ['docker', 'rm', '-f', '-v', container], check=False).returncode == 0 and clean
            if network:
                clean = command('cleanup-network', ['docker', 'network', 'rm', network], check=False).returncode == 0 and clean
            result['cleanup_ok'] = clean
            if not clean:
                result['status'] = 'FAILED'
    (output/'RESULT.json').write_text(json.dumps(result, indent=2)+'\n')
    # Full local command trace stays LOCAL. Publish only bounded summary/stdout.
    exits = {row['step']: row['actual_exit'] for row in steps if row['step'] in ('build', 'functional')}
    summary = {key: result[key] for key in ('status', 'source', 'tree', 'criteria', 'cleanup_ok', 'production_ready', 'achieved_level') if key in result}
    summary.update(build_exit=exits.get('build'), test_exit=exits.get('functional'), GUI_NOT_RUN=True)
    (output/'RESULT_SUMMARY.json').write_text(json.dumps(summary, indent=2)+'\n')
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
