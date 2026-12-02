"""Actual R2 production acceptance with separately mounted readonly roots."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import uuid
from privacy import fixture_patterns, inspect, persist_checked

from r2_environment import A201
CASES = [('A201',case) for case in A201]+[('A202','lifecycle')]
MOUNTS = {'release': '/opt/genezis/release', 'context': '/etc/genezis/release-verifier',
          'registry': '/etc/genezis/release-trust', 'trusted': '/opt/genezis/trusted',
          'input': '/inputs', 'secrets_a': '/run/genezis-r2/secrets-a', 'secrets_b': '/run/genezis-r2/secrets-b', 'evidence': '/evidence'}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ('release-binary', 'secret-binary', 'material', 'output', 'repo'):
        p.add_argument('--' + key, type=Path, required=True)
    a = p.parse_args()
    assert platform.machine() == 'x86_64'
    out = a.output.resolve()
    assert not out.exists()
    out.mkdir(parents=True)
    tools = out / 'tools'
    tools.mkdir(mode=0o755)
    tools.chmod(0o755)
    base = a.repo.resolve() / 'docs/development/DEV-06'
    patterns = fixture_patterns(base / 'fixtures/secret_cases.json')
    sources = [a.material, base / 'evidence/r2_environment.py',
               base / 'evidence/privacy.py', base / 'fixtures/secret_cases.json',
               base / 'fixtures/synthetic.json', base / 'fixtures/pilot-shape.json',
               a.repo / 'docs/development/DEV-05/evidence/custody.py']
    for src in sources:
        name = 'r2-material.json' if src == a.material else src.name
        shutil.copyfile(src, tools / name)
        (tools / name).chmod(0o644)
    libs = tools / 'runtime-libs'
    libs.mkdir(mode=0o755)
    libs.chmod(0o755)
    for name in ('ld-linux-x86-64.so.2', 'libc.so.6', 'libm.so.6', 'libgcc_s.so.1'):
        shutil.copyfile(Path('/lib/x86_64-linux-gnu') / name, libs / name)
        (libs / name).chmod(0o755)
    result = {'status': 'UNAVAILABLE', 'cases': [], 'steps': [], 'production_ready': False,
              'binaries':{group:hashlib.sha256(binary.read_bytes()).hexdigest()for group,binary in [('A201',a.release_binary),('A202',a.secret_binary)]},
              'runtime_inputs': [{'path':p.relative_to(tools).as_posix(), 'sha256':hashlib.sha256(p.read_bytes()).hexdigest()}
                                 for p in sorted(tools.rglob('*')) if p.is_file()]}

    def run(id, command, folder=out, timeout=60, expected=(0,)):
        ran = subprocess.run(command, capture_output=True, timeout=timeout)
        inspect(ran.stdout, patterns)
        inspect(ran.stderr, patterns)
        for stream, data in (('stdout', ran.stdout), ('stderr', ran.stderr)):
            persist_checked(folder / (id + '.' + stream + '.txt'), data, patterns)
        result['steps'].append({'id':id, 'argv':command, 'actual_exit':ran.returncode, 'expected_exits':list(expected)})
        assert ran.returncode in expected, 'startup suite step failed: ' + id
        return ran.stdout

    try:
        image = json.loads(run('image', ['docker', 'image', 'inspect', 'genezis-dev05-s5-tools:bookworm']))[0]['Id']
        result['image_id'] = image
        for group,case in CASES:
            shutil.copyfile(a.release_binary if group=='A201'else a.secret_binary,tools/'runtime-tests')
            (tools/'runtime-tests').chmod(0o755)
            assert hashlib.sha256((tools/'runtime-tests').read_bytes()).hexdigest()==result['binaries'][group], 'test binary changed during fixture run'
            folder = out / 'cases' / (group+'-'+case)
            folder.mkdir(parents=True)
            name = 'genezis-dev06-startup-' + uuid.uuid4().hex
            volumes = {key:name + '-' + key for key in MOUNTS}
            created = []
            try:
                for key, volume in volumes.items():
                    run('volume_' + key, ['docker', 'volume', 'create', volume], folder)
                    created.append(volume)
                mount = ['--mount', 'type=bind,src=' + str(tools) + ',dst=/tools,readonly']
                for key, target in MOUNTS.items():
                    mount += ['--mount', 'type=volume,src=' + volumes[key] + ',dst=' + target]
                run('provision', ['docker', 'run', '--rm', '--network', 'none', '--user', '0:0', *mount,
                                  image, 'python3', '/tools/r2_environment.py', 'provision', group, case], folder)
                readonly = [s + ',readonly' if s.startswith('type=volume,') and 'dst=/evidence' not in s else s for s in mount]
                # UID0 custody stage requires read access to UID10001/0600 secrets.
                # No weakening of owner/mode and no production authority is added.
                try:
                    observed = json.loads(run('execute', ['docker', 'run', '--name', name, '--network', 'none',
                        '--read-only', '--cap-drop', 'ALL', '--cap-add', 'DAC_OVERRIDE', '--user', '0:0', *readonly,
                        image, 'python3', '/tools/r2_environment.py', 'execute', group, case], folder, timeout=160))
                finally:
                    # Preserve guarded failed child diagnostics as well; only
                    # the three declared files leave disposable custody.
                    for filename in ('stdout.txt','stderr.txt','syscalls.txt'):
                        copied = subprocess.run(['docker','cp',name+':/evidence/'+filename,str(folder/filename)],capture_output=True,timeout=30)
                        inspect(copied.stdout,patterns);inspect(copied.stderr,patterns)
                        if copied.returncode==0:
                            data=(folder/filename).read_bytes();inspect(data,patterns)
                assert observed['status'] == 'R2_REAL_INSTALLED_CASE_PASS' and not observed['ready']
                run('copy', ['docker', 'cp', name + ':/evidence/.', str(folder)], folder)
                for filename in ('stdout.txt', 'stderr.txt', 'syscalls.txt'):
                    inspect((folder / filename).read_bytes(), patterns)
                result['cases'].append(observed)
            finally:
                run('remove_container', ['docker', 'rm', '-f', name], folder, expected=(0,1))
                if created:
                    run('cleanup', ['docker', 'volume', 'rm', *created], folder)
        assert len(result['cases']) == len(CASES)
        result['status'] = 'R2_REAL_INSTALLED_ACCEPTANCE_COMPLETE'
    except Exception as error:
        result['failure'] = {'class':type(error).__name__, 'detail':'startup unavailable or failed; inspect guarded step logs'}
    finally:
        persist_checked(out / 'RESULT.json', (json.dumps(result, indent=2) + '\n').encode(), patterns)
    print(json.dumps({'status':result['status'], 'cases':len(result['cases']), 'ready':False}))
    return result['status'] != 'R2_REAL_INSTALLED_ACCEPTANCE_COMPLETE'


if __name__ == '__main__':
    raise SystemExit(main())
