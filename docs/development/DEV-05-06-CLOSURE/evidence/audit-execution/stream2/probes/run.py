"""Cross-review probes on exact X6; never edits candidate source or grants audit PASS."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time
import tomllib
import uuid

X = 'ec2534650b3b61b9c6fa7c281153ac7987bee980'
TREE = 'c7b66b4970b93c7e907778cf18e05d4d1dd427c1'
M = '4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d'
MTREE = '6e463651be01d19db030affff3b3eef8b977489a'
BASE_IMAGE = 'debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e'


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--source', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--cargo', type=Path, required=True)
    args = p.parse_args()
    if not __debug__:
        p.error('Assertions must remain enabled')
    source = args.source.resolve(); out = args.output.resolve()
    assert not out.exists(); out.mkdir(parents=True)
    probe = Path(__file__).resolve().parent
    def git(*args):
        return subprocess.check_output(['git', '-C', str(source), *args]).decode().strip()
    assert git('rev-parse', 'HEAD') == X and git('rev-parse', 'HEAD^{tree}') == TREE
    assert git('rev-parse', M + '^{tree}') == MTREE
    assert not git('status', '--porcelain')
    assert not git('diff', '--name-only', X, M, '--', 'crates/runtime', 'crates/contracts', 'Cargo.toml', 'Cargo.lock', 'docs/d2/v2')
    work = Path(tempfile.mkdtemp(prefix='genezis-cross-s2-'))
    shutil.copytree(probe/'src', work/'src'); shutil.copyfile(probe/'build.rs', work/'build.rs')
    shutil.copyfile(source/'Cargo.lock', work/'Cargo.lock')
    (work/'Cargo.toml').write_text('[package]\nname="closure-cross-s2"\nversion="0.0.0"\nedition="2024"\n[dependencies]\n'
        + 'genezis-runtime={path='+json.dumps(str(source/'crates/runtime'))+'}\n'
        + 'genezis-contracts={path='+json.dumps(str(source/'crates/contracts'))+'}\n'
        + 'rustix={version="=1.0.8",default-features=false,features=["fs"]}\n')
    env = os.environ.copy(); env.update(CROSS_X6_ROOT=str(source), CARGO_TARGET_DIR=str(work/'target'), CARGO_INCREMENTAL='0')
    forbidden = set()
    for path in [probe/'src/main.rs', probe/'provision.sh', probe/'repair.sh']:
        forbidden.update(re.findall(rb'CROSS_S2_PRIVATE_[A-Z]+', path.read_bytes()))
    assert len(forbidden) == 3
    steps = []
    def run(name, argv, timeout=600):
        start = time.monotonic()
        r = subprocess.run(argv, cwd=work, env=env, capture_output=True, timeout=timeout)
        if any(secret in stream for secret in forbidden for stream in (r.stdout, r.stderr)):
            raise RuntimeError('PRIVATE_OUTPUT_BLOCKED')
        hashes = {}
        for stream, data in [('stdout', r.stdout), ('stderr', r.stderr)]:
            (out/(name+'.'+stream)).write_bytes(data)
            hashes[stream+'_sha256'] = hashlib.sha256(data).hexdigest()
        steps.append(dict(id=name, argv=argv, actual_exit=r.returncode, expected_exit=0,
                          elapsed_seconds=round(time.monotonic()-start, 3), **hashes))
        assert r.returncode == 0, 'Probe step failed; inspect guarded logs'
        return r.stdout
    result = dict(status='INCOMPLETE', source=X, source_tree=TREE, merge_subject=M, merge_tree=MTREE,
                  steps=steps, audit2_pass=False, production_ready=False, self_review_excluded=['contracts', 'effective_config'])
    name = 'genezis-cross-s2-' + uuid.uuid4().hex
    image = name + ':probe'; volumes = [name+'-data', name+'-control']; created = []
    try:
        run('build', [str(args.cargo), 'build', '--offline'])
        original = tomllib.loads((source/'Cargo.lock').read_text())['package']
        actual = tomllib.loads((work/'Cargo.lock').read_text())['package']
        key = lambda q:(q['name'], q['version'], q.get('source'))
        assert set(map(key, actual)) - set(map(key, original)) == {('closure-cross-s2', '0.0.0', None)}
        run('snapshot_races', [str(args.cargo), 'test', '--locked', '--offline', 'cross_two_', '--', '--test-threads=1'])
        context = work/'docker'; context.mkdir()
        shutil.copyfile(work/'target/debug/closure-cross-s2', context/'probe'); (context/'probe').chmod(0o755)
        libs = context/'libs'; libs.mkdir()
        for filename in ['ld-linux-x86-64.so.2', 'libc.so.6', 'libm.so.6', 'libgcc_s.so.1']:
            shutil.copyfile(Path('/lib/x86_64-linux-gnu')/filename, libs/filename); (libs/filename).chmod(0o755)
        for filename in ['provision.sh', 'repair.sh']: shutil.copyfile(probe/filename, context/filename)
        (context/'Dockerfile').write_text('FROM '+BASE_IMAGE+'\nCOPY probe /probe\nCOPY libs /libs\nCOPY provision.sh repair.sh /\n')
        run('docker_build', ['docker', 'build', '--tag', image, str(context)])
        result['image_id'] = run('image', ['docker', 'image', 'inspect', '--format', '{{.Id}}', image]).decode().strip()
        for i, volume in enumerate(volumes):
            run('volume_'+str(i), ['docker', 'volume', 'create', volume]); created.append(volume)
        mount = ['--mount', 'type=volume,src='+volumes[0]+',dst=/data', '--mount', 'type=volume,src='+volumes[1]+',dst=/control']
        run('provision', ['docker','run','--rm','--network=none',*mount,image,'sh','/provision.sh'])
        readonly = ['--mount', 'type=volume,src='+volumes[0]+',dst=/data,readonly', '--mount', 'type=volume,src='+volumes[1]+',dst=/control']
        reader = ['docker','run','--rm','--network=none','--read-only','--cap-drop=ALL','--user=10001:10001',*readonly,image,'/libs/ld-linux-x86-64.so.2','--library-path','/libs','/probe']
        for case in ['fd','epochs','filesystem']: run(case, reader+[case], timeout=90)
        with ThreadPoolExecutor(max_workers=1) as pool:
            writer = pool.submit(run, 'test_writer', ['docker','run','--rm','--network=none',*mount,image,'sh','/repair.sh'], 90)
            run('negative_cache', reader+['negative-cache'], timeout=90)
            writer.result()
        result['binary_sha256'] = hashlib.sha256((context/'probe').read_bytes()).hexdigest()
        result['abi_inputs'] = {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in libs.iterdir()}
        public_ids = []
        for case in ['fd','epochs','filesystem','negative_cache']:
            public_ids.extend(json.loads(line)['id'] for line in (out/(case+'.stdout')).read_text().splitlines())
        assert len(public_ids) == len(set(public_ids)) == 6
        assert b'2 passed; 0 failed' in (out/'snapshot_races.stdout').read_bytes()
        result.update(status='BOUNDED_CROSS_REVIEW_PROBES_COMPLETE', public_cases=public_ids, snapshot_race_tests=2,
                      prior14_reexecuted=False, ttl_reexecuted=False, base_image=BASE_IMAGE)
        shutil.copyfile(work/'Cargo.toml',out/'Cargo.toml'); shutil.copyfile(work/'Cargo.lock',out/'Cargo.lock')
        shutil.copyfile(context/'Dockerfile',out/'Dockerfile')
    except Exception as error:
        result['failure_class'] = type(error).__name__
    finally:
        if created:
            try: run('cleanup_volumes', ['docker','volume','rm',*created], 90)
            except Exception: result['cleanup_failure'] = True
        if git('status', '--porcelain'):
            result.update(status='INCOMPLETE', candidate_changed=True)
        result['input_objects']={path:git('rev-parse', X+':'+path) for path in ['crates/runtime','crates/contracts','Cargo.toml','Cargo.lock','docs/d2/v2']}
        result['artifact_sha256']={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in out.iterdir() if p.is_file()}
        (out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps({key:result[key] for key in ['status','source','audit2_pass','production_ready']}))
    return result['status'] != 'BOUNDED_CROSS_REVIEW_PROBES_COMPLETE'


if __name__ == '__main__':
    raise SystemExit(main())
