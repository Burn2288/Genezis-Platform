"""Isolated synthetic installed custody; never execute candidate payload/SQL."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, '/tools')
from privacy import fixture_patterns, inspect, persist_checked

ROOT = Path('/run/genezis-s5/secrets')
CASES = ('valid', 'pilot', 'invalid_config', 'invalid_release', 'missing_secret')


def provision(case):
    from custody import provision as installed_provision
    material = json.loads(Path('/tools/material.json').read_bytes())
    # Accepted DEV05 provisioning only, no verifier/CLI substitution.
    installed = installed_provision(material, {'mutation': 'none'}, '/tools/runtime-tests')
    config = json.loads(Path('/tools/pilot-shape.json' if case == 'pilot' else '/tools/synthetic.json').read_bytes())
    config['deployment_id'] = installed['context']['deployment_id']
    ROOT.mkdir(parents=True, exist_ok=True)
    os.chown(ROOT, 10001, 10001)
    ROOT.chmod(0o700)
    count = 0
    for field, reference in config.items():
        if not field.endswith('_ref'):
            continue
        key, version = reference.removeprefix('file:///').split('?version=')
        assert key and all(p not in ('', '.', '..') for p in key.split('/'))
        directory = ROOT
        for part in key.split('/'):
            directory /= part
            directory.mkdir(exist_ok=True)
            os.chown(directory, 10001, 10001)
            directory.chmod(0o700)
        path = directory / version
        path.write_bytes(b'DEV06_S5_PRIVATE_STARTUP_SYNTHETIC\n')
        os.chown(path, 10001, 10001)
        path.chmod(0o600)
        count += 1
    if case in ('missing_secret', 'invalid_release', 'invalid_config'):
        (ROOT / 'database/1').unlink()
    if case in ('invalid_release', 'invalid_config'):
        Path('/opt/genezis/release/release.json').write_bytes(b'{}')
    if case == 'invalid_config':
        config = {}
    Path('/inputs/config.json').write_text(json.dumps(config))
    Path('/inputs/config.json').chmod(0o644)
    print(json.dumps({'provisioning_uid': os.getuid(), 'secret_uid': 10001, 'secret_mode': '0600', 'configured_refs': count, 'case': case, 'installed_context': installed['context']}))


def execute(case):
    patterns = fixture_patterns(Path('/tools/secret_cases.json'))
    trace = Path('/evidence/syscalls.txt')
    loader = '/tools/runtime-libs/ld-linux-x86-64.so.2'
    command = ['strace', '-f', '-qq', '-s', '256', '-o', str(trace), '-e', 'trace=file,process,network', loader,
               '--library-path', '/tools/runtime-libs', '/tools/runtime-tests', '--ignored', '--exact',
               'dev06_f_k_l_m_real_installed_startup_never_grants_ready', '--test-threads=1']
    env = os.environ.copy()
    env['DEV06_STARTUP_CASE'] = case
    env.update(GENEZIS_CONFIG='/never/use/environment-config.json', GENEZIS_DATABASE_REF='INVALID_ENV_REF', DATABASE_URL='INVALID_ENV_DATABASE', LOG_LEVEL='INVALID_ENV_LOG_LEVEL')
    ran = subprocess.run(command, env=env, capture_output=True, timeout=30)
    # Check both streams before writing either one or computing evidence hashes.
    inspect(ran.stdout, patterns)
    inspect(ran.stderr, patterns)
    raw_trace = trace.read_bytes()
    inspect(raw_trace, patterns)
    persist_checked(Path('/evidence/stdout.txt'), ran.stdout, patterns)
    persist_checked(Path('/evidence/stderr.txt'), ran.stderr, patterns)
    assert ran.returncode == 0, 'startup integration test failed'
    assert b'1 passed; 0 failed; 0 ignored' in ran.stdout, 'explicit startup test absent'
    text = raw_trace.decode()
    calls = re.findall(r'^(?:\d+\s+)?([a-zA-Z0-9_]+)\(', text, re.M)
    executions = [line for line in text.splitlines() if re.search(r'\bexecve(?:at)?\(', line)]
    assert len(executions) == 1 and 'execve("' + loader + '"' in executions[0], 'unexpected executable'
    network = {'socket', 'socketpair', 'connect', 'bind', 'listen', 'accept', 'accept4', 'sendto', 'sendmsg', 'recvfrom', 'recvmsg'}
    mutations = {'mkdir', 'mkdirat', 'unlink', 'unlinkat', 'rename', 'renameat', 'renameat2', 'chmod', 'fchmodat', 'chown', 'lchown', 'truncate', 'mknod', 'mknodat', 'link', 'linkat', 'symlink', 'symlinkat'}
    assert not (set(calls) & (network | mutations | {'fork', 'vfork'})), 'product side effect'
    assert not re.search(r'\b(?:open|openat|openat2)\(.*\b(?:O_WRONLY|O_RDWR|O_CREAT|O_TRUNC)\b', text), 'write-open attempt'
    for line in text.splitlines():
        if re.search(r'\bclone(?:3)?\(', line):
            assert 'CLONE_THREAD' in line, 'non-thread child'
    assert not Path('/tmp/dev05-payload-executed').exists(), 'candidate executed'
    context_seen = 'etc/genezis/release-verifier/context.json' in text
    secrets_seen = 'run/genezis-s5/secrets' in text
    assert context_seen == (case != 'invalid_config'), 'parse/release order'
    assert secrets_seen == (case not in ('invalid_config', 'invalid_release')), 'release/secrets order'
    print(json.dumps({'case': case, 'status': 'REAL_INSTALLED_STARTUP_CASE_PASS', 'uid': os.getuid(),
                      'release_verifier_reached': context_seen, 'secret_resolver_reached': secrets_seen,
                      'downstream': 'UNAVAILABLE', 'ready': False, 'exec_calls': 1, 'network_calls': 0,
                      'candidate_executed': False, 'sql_executed': False, 'write_open_attempts': 0}))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=('provision', 'execute'))
    parser.add_argument('case', choices=CASES)
    args = parser.parse_args()
    (provision if args.mode == 'provision' else execute)(args.case)
