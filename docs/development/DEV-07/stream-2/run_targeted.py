#!/usr/bin/env python3
"""Replay S2 SQL checks, with explicit scratch-only S1 module composition.

This is not Chief X7/full qualification and does not qualify TLS or installation.
Requires Docker, the pinned Rust toolchain, and both source commits locally.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import uuid

IMAGE = 'postgres@sha256:301bcb60b8a3ee4ab7e147932723e3abd1cef53516ce5210b39fd9fe5e3602ae'
PATHS = ['migrations/phase0.sql', 'crates/runtime/src/postgres/inspection.rs',
         'crates/runtime/src/postgres/inspection_tests.rs']
p = argparse.ArgumentParser()
p.add_argument('--source', required=True)
p.add_argument('--connection-source', required=True)
p.add_argument('--output', required=True)
a = p.parse_args()
repo = Path(subprocess.check_output(['git', 'rev-parse', '--show-toplevel'], text=True).strip())
output = Path(a.output).resolve()
output.mkdir(parents=True, exist_ok=True)
records = []

def run(label, args, *, cwd=repo, env=None, data=None, save=True, check=True):
    result = subprocess.run(args, cwd=cwd, env=env, input=data, capture_output=True)
    record = {'label': label, 'argv': [str(x) for x in args], 'exit_code': result.returncode}
    if save:
        for stream in ['stdout', 'stderr']:
            body = getattr(result, stream)
            path = output / (label + '.' + stream)
            path.write_bytes(body)
            record[stream] = {'path': path.name, 'sha256': hashlib.sha256(body).hexdigest()}
    records.append(record)
    if check and result.returncode:
        raise RuntimeError(label + ' failed; inspect bounded fixture evidence')
    return result

def git(*args):
    return subprocess.check_output(['git', *args], cwd=repo, text=True).strip()

source = git('rev-parse', a.source + '^{commit}')
connection = git('rev-parse', a.connection_source + '^{commit}')
scratch = Path(tempfile.mkdtemp(prefix='genezis-s2-integrated-'))
container = 'genezis-dev07-s2-' + uuid.uuid4().hex[:12]
started = False
result = {'status': 'NOT_RUN', 'source_commit': source, 'source_tree': git('rev-parse', source + '^{tree}'),
          'connection_source_commit': connection, 'connection_source_tree': git('rev-parse', connection + '^{tree}'),
          'image': IMAGE, 'scope': 'S2_TARGETED_LOCAL_COMPOSITION_NOT_X7',
          'direct_driver_fixture': True, 'tls_qualified': False,
          'installation_authorized': False, 'production_admission': 'CLOSED',
          'source_inputs': []}
try:
    archive = run('archive-connection-source', ['git', 'archive', connection], save=False).stdout
    run('unpack-scratch', ['tar', '-x', '-C', str(scratch)], data=archive)
    for path in PATHS:
        blob = subprocess.check_output(['git', 'show', source + ':' + path], cwd=repo)
        target = scratch / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
        result['source_inputs'].append({'path': path, 'git_entry': git('ls-tree', source, path),
                                        'sha256': hashlib.sha256(blob).hexdigest()})
    module = scratch / 'crates/runtime/src/postgres/mod.rs'
    original = module.read_bytes()
    glue = b'\npub mod inspection;\n' if b'mod inspection;' not in original else b''
    module.write_bytes(original + glue)
    result['scratch_only_module_composition'] = {
        'path': 'crates/runtime/src/postgres/mod.rs', 'appended_utf8': glue.decode(),
        'original_sha256': hashlib.sha256(original).hexdigest(),
        'composed_sha256': hashlib.sha256(original + glue).hexdigest(),
        'canonical_repository_edited': False}
    for tool, args in [('rustc-version', ['rustc', '--version']), ('cargo-version', ['cargo', '--version']),
                       ('docker-version', ['docker', '--version'])]:
        run(tool, args)
    run('image-identity', ['docker', 'image', 'inspect', IMAGE, '--format', '{{json .RepoDigests}}'])
    run('container-start', ['docker', 'run', '--name', container, '--rm', '-d',
                           '-e', 'POSTGRES_HOST_AUTH_METHOD=trust', '-p', '127.0.0.1::5432', IMAGE])
    started = True
    for _ in range(60):
        ready = subprocess.run(['docker', 'exec', container, 'pg_isready', '-U', 'postgres'], capture_output=True)
        if ready.returncode == 0:
            break
        time.sleep(0.25)
    else:
        raise RuntimeError('disposable PostgreSQL did not become ready')
    run('postgres-version', ['docker', 'exec', container, 'psql', '-X', '-U', 'postgres', '-t', '-A', '-c', 'SHOW server_version_num'])
    run('create-disposable-database', ['docker', 'exec', container, 'createdb', '-U', 'postgres', 'genezis_dev07_s2_disposable'])
    mapping = run('fixture-loopback-port', ['docker', 'port', container, '5432']).stdout.decode().strip()
    port = int(mapping.rsplit(':', 1)[1])
    env = dict(os.environ, GENEZIS_DEV07_S2_PORT=str(port))
    run('targeted-locked-tests', ['cargo', 'test', '-p', 'genezis-runtime', '--lib',
                                'postgres::inspection', '--locked', '--', '--include-ignored'], cwd=scratch, env=env)
    # The literal's final blank line is deliberate: exact D2 bytes take priority
    # over git's optional new-blank-at-EOF whitespace warning.
    literal = subprocess.check_output(['git', 'show', source + ':migrations/phase0.sql'], cwd=repo)
    norm = subprocess.check_output(['git', 'show', source + ':docs/d2/v2/OPERATIONAL_STORAGE.md'], cwd=repo)
    expected = norm.split(b'```sql\n', 1)[1].split(b'```', 1)[0]
    assert literal == expected
    result['literal_sql_sha256'] = hashlib.sha256(literal).hexdigest()
    result['literal_sql_equal_frozen_block'] = True
    result['status'] = 'PASS_SCOPED_TARGETED'
finally:
    if started:
        removed = run('container-remove', ['docker', 'rm', '-f', container], check=False)
        result['disposable_container_removed'] = removed.returncode == 0
    shutil.rmtree(scratch)
    result['scratch_removed'] = not scratch.exists()
    result['commands'] = records
    (output / 'RESULT.json').write_text(json.dumps(result, indent=2) + '\n')
print(result['status'])
