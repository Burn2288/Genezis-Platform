"""Chief-authorized exact-X DEV06 qualification; no execution before fixed X."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
from privacy import fixture_patterns, inspect, persist_checked

HERE = 'docs/development/DEV-06/'
LEGACY = 'docs/development/DEV-05/CORRECTION-R1/'
BASE = '9faa5a302d0565a30c634a0612ebbe4a145cdcdd'
D2 = 'edc8f929ceea476e7a3a269e6417b69d10247f5f'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('repo', 'output', 'cargo-home', 'rustup-home', 'signing-python'):
        parser.add_argument('--' + key, type=Path, required=True)
    for key in ('source-sha', 'source-tree', 'checker-sha'):
        parser.add_argument('--' + key, required=True)
    parser.add_argument('--qualification-authorized', action='store_true')
    a = parser.parse_args()
    if not __debug__ or not a.qualification_authorized or a.source_sha != a.checker_sha:
        parser.error('Wait for Chief exact X; assertions enabled and source/checker identical required')
    assert all(re.fullmatch('[0-9a-f]{40}', value) for value in (a.source_sha, a.source_tree, a.checker_sha))
    repo = a.repo.resolve()

    def git(*args):
        return subprocess.check_output(['git', '-C', str(repo), *args])

    assert git('rev-parse', a.source_sha + '^{commit}').decode().strip() == a.source_sha
    assert git('rev-parse', a.source_sha + '^{tree}').decode().strip() == a.source_tree
    assert git('rev-parse', a.source_sha + ':docs/d2/v2').decode().strip() == D2
    assert git('merge-base', '--is-ancestor', BASE, a.source_sha) == b''
    for stage in range(1,6):
        assert git('diff','--exit-code',BASE,a.source_sha,'--',f'docs/development/DEV-{stage:02d}') == b'', 'accepted legacy documents changed'
    # Full legacy source program stays byte-identical to accepted base, including
    # saved probes. Invocation on new X is its existing supported final mode.
    legacy_paths = json.loads(git('show', BASE + ':' + LEGACY + 'evidence/program_paths.json'))
    for path in legacy_paths:
        assert git('show', a.source_sha + ':' + path) == git('show', BASE + ':' + path), 'legacy program changed'
    base = Path(__file__).resolve().parent.parent
    paths = json.loads(git('show', a.checker_sha + ':' + HERE + 'evidence/program_paths.json'))
    pins = {}
    for path in paths:
        data = git('show', a.checker_sha + ':' + path)
        pins[path] = sha(data)
        if path.startswith(HERE):
            assert (base / path.removeprefix(HERE)).read_bytes() == data, 'checker input differs from X'
    assert Path(__file__).read_bytes() == git('show', a.checker_sha + ':' + HERE + 'evidence/run_checks.py')
    requirements = json.loads((base / 'evidence/test_requirements.json').read_bytes())
    allow = json.loads((base / 'evidence/artifact_paths.json').read_bytes())['final_paths']
    relative = [path.removeprefix(HERE + 'evidence/final/') for path in allow]
    assert all(path != original for path, original in zip(relative, allow))
    assert len(relative) == len(set(relative))
    out = a.output.resolve()
    assert not out.exists()
    out.mkdir(parents=True)
    patterns = fixture_patterns(base / 'fixtures/secret_cases.json')
    env = {key:value for key,value in os.environ.items() if not key.startswith(('CARGO_', 'RUSTUP_')) and key not in ('RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER')}
    env.update(PYTHONDONTWRITEBYTECODE='1', CARGO_HOME=str(a.cargo_home.resolve()), RUSTUP_HOME=str(a.rustup_home.resolve()), CARGO_INCREMENTAL='0')
    env['PATH'] = str(a.cargo_home.resolve() / 'bin') + os.pathsep + env.get('PATH','')
    result = {'status':'CHANGES_REQUIRED', 'source_sha':a.source_sha, 'source_tree':a.source_tree,
              'checker_sha':a.checker_sha, 'checker_inputs':pins, 'steps':[], 'production_ready':False,
              'audit_1':'R2_REAUDIT_PENDING', 'audit_2':'INDEPENDENT_REVIEW_PENDING', 'achieved_level':'NONE', 'authority_ports':'UNAVAILABLE'}
    root = None

    def run(id, command, cwd=None, timeout=600):
        ran = subprocess.run(command, cwd=cwd or out, env=env, capture_output=True, timeout=timeout)
        inspect(ran.stdout, patterns)
        inspect(ran.stderr, patterns)
        for stream,data in (('stdout',ran.stdout),('stderr',ran.stderr)):
            persist_checked(out / 'logs' / (id + '.' + stream + '.txt'), data, patterns)
        result['steps'].append({'id':id,'argv':command,'actual_exit':ran.returncode,'expected_exit':0,
                                'stdout_sha256':sha(ran.stdout),'stderr_sha256':sha(ran.stderr)})
        assert ran.returncode == 0, 'qualification step failed: ' + id
        return ran.stdout

    try:
        signing = a.signing_python.absolute()
        assert signing == signing.resolve(), 'Python3.12 venv --copies required'
        versions = json.loads(run('signing_versions',[str(signing),'-c',"import sys,importlib.metadata,json; assert sys.version_info[:2]==(3,12); assert sys.prefix!=sys.base_prefix;print(json.dumps({n:importlib.metadata.version(n)for n in ['cryptography','rfc8785','cffi','pycparser']}))"]))
        assert versions == requirements['signing_dependencies']
        legacy_runner = repo / LEGACY / 'evidence/run_checks.py'
        assert legacy_runner.read_bytes() == git('show', a.source_sha + ':' + LEGACY + 'evidence/run_checks.py')
        run('legacy', [sys.executable,str(legacy_runner),'--repo',str(repo),'--source-sha',a.source_sha,
            '--source-tree',a.source_tree,'--checker-sha',a.checker_sha,'--mode','final','--qualification-authorized',
            '--output',str(out/'legacy'),'--cargo-home',str(a.cargo_home.resolve()),'--rustup-home',str(a.rustup_home.resolve()),
            '--signing-python',str(signing)], timeout=7200)
        legacy = json.loads((out/'legacy/RESULT.json').read_bytes())
        assert legacy['status'] == 'S5_DEV05_R1_ENGINEERING_CHECKS_COMPLETE'
        result['legacy_counts'] = verify_legacy(legacy)
        root = out / 'legacy' / Path(*(['regression'] * 7)) / 'source'
        assert (root / 'Cargo.toml').is_file(), 'fresh source extraction missing'
        target = root.parent / 'target'
        env['CARGO_TARGET_DIR'] = str(target)
        cargo = [str(a.cargo_home.resolve()/'bin/cargo'),'+1.85.0']
        raw = (out/'legacy/regression/logs/workspace_tests.stdout.txt').read_bytes()
        inspect(raw, patterns)
        passed = re.findall(rb'^test (\S+) \.\.\. ok$',raw,re.M)
        passed = [name.decode() for name in passed]
        old = requirements['accepted209_tests']
        assert len(old) == 209 and not (Counter(old)-Counter(passed)), 'accepted209 test execution lost'
        listing = run('test_inventory',cargo+['test','--workspace','--locked','--','--list'],cwd=root)
        all_names = re.findall(r'^(\S+): test$',listing.decode(),re.M)
        isolated = requirements['isolated_tests']
        assert all(name in all_names for name in isolated)
        r2_isolated = requirements['r2_isolated_tests']
        assert all(Counter(all_names)[name]==1 for name in r2_isolated.values())
        ordinary = Counter(all_names)-Counter(isolated)-Counter(r2_isolated.values())
        assert ordinary == Counter(passed), 'ordinary execution and actual inventory differ'
        assert len(passed)==requirements['r2_expected_inventory']['ordinary'] and len(all_names)==requirements['r2_expected_inventory']['discovered'], 'actual inventory differs from reviewed denominators'
        assert not (Counter(requirements['historical254_tests'])-Counter(passed)), 'historical254 execution lost'
        result['rust_tests']={'accepted209_verified':209,'ordinary_passed':len(passed),'discovered_total':len(all_names),
                              'isolated_tests':isolated,'ordinary_names':passed,'r2_isolated_tests':r2_isolated}
        artifacts = run('integration_binary',cargo+['test','-p','genezis-runtime','--test','dev06_config_runtime',
                         '--no-run','--locked','--message-format=json'],cwd=root)
        binaries = [json.loads(line)['executable'] for line in artifacts.splitlines() if line.startswith(b'{')
                    and json.loads(line).get('reason')=='compiler-artifact' and json.loads(line).get('executable')
                    and json.loads(line).get('target',{}).get('name')=='dev06_config_runtime']
        assert len(binaries)==1
        binary = binaries[0]
        run('real_secrets',[sys.executable,str(root/HERE/'evidence/check_secret_environment.py'),'--output',str(out/'secrets'),
                           '--runtime-binary',binary,'--with-ttl'],timeout=180)
        secrets = json.loads((out/'secrets/RESULT.json').read_bytes())
        assert secrets['status']=='REAL_UID10001_RESOLVER_COMPONENT_PASS' and secrets['real_ttl_60_seconds']=='PASS'
        # Fresh independently signed material for DEV06, not historical expired evidence.
        clock = run('startup_clock',['docker','run','--rm','--network','none','--read-only','genezis-dev05-s5-tools:bookworm',
            'python3','-c',"from datetime import datetime,timezone;print(datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))"]).decode().strip()
        run('startup_material',[str(signing),str(root/'docs/development/DEV-05/fixtures/generate.py'),
                                '--utc',clock,'--output',str(out/'startup-material')])
        run('startup',[sys.executable,str(root/HERE/'evidence/startup_suite.py'),'--repo',str(root),'--runtime-binary',binary,
                       '--material',str(out/'startup-material/material.json'),'--output',str(out/'startup')],timeout=600)
        startup = json.loads((out/'startup/RESULT.json').read_bytes())
        assert startup['status']=='REAL_INSTALLED_STARTUP_CASES_COMPLETE' and len(startup['cases'])==5
        assert startup['image_id']==secrets['image_id']==legacy['clean_regression']['installed_CLI']['image_id']
        result['isolated_executions']={'resolver':1,'ttl':1,'startup':5,'ready':False}
        binaries_r2={}
        for label,target_name in [('release','dev06_r2_release_binding'),('secret','dev06_r2_secret_port')]:
            raw_binary=run('r2_binary_'+label,cargo+['test','-p','genezis-runtime','--test',target_name,'--no-run','--locked','--message-format=json'],cwd=root)
            found=[json.loads(line)['executable']for line in raw_binary.splitlines()if line.startswith(b'{')and json.loads(line).get('reason')=='compiler-artifact'and json.loads(line).get('executable')and json.loads(line).get('target',{}).get('name')==target_name]
            assert len(found)==1
            binaries_r2[label]=found[0]
        run('r2_material',[str(signing),str(root/HERE/'evidence/r2_material.py'),'--material',str(out/'startup-material/material.json'),'--output',str(out/'r2-material.json')])
        run('r2_acceptance',[sys.executable,str(root/HERE/'evidence/r2_suite.py'),'--repo',str(root),'--release-binary',binaries_r2['release'],'--secret-binary',binaries_r2['secret'],'--material',str(out/'r2-material.json'),'--output',str(out/'r2')],timeout=600)
        from r2_acceptance import evaluate_r2
        r2=json.loads((out/'r2/RESULT.json').read_bytes())
        r2_rows=evaluate_r2(r2,result['legacy_counts'])
        persist_checked(out/'R2_ACCEPTANCE_RESULTS.json',(json.dumps(r2_rows,indent=2)+'\n').encode(),patterns)
        assert len(r2_rows)==14 and all(row['actual']=='PASS'for row in r2_rows)
        result['r2_acceptance']={'cases':len(r2['cases']),'rows':14,'actual':'PASS','ready':False}
        entries=[]
        for record in git('ls-tree','-r','-z',a.source_sha).split(b'\0'):
            if not record:continue
            metadata,path=record.split(b'\t',1);mode,kind,oid=metadata.split();name=path.decode();file=root/name
            assert kind==b'blob' and stat.S_ISREG(file.lstat().st_mode), 'source type changed'
            data=file.read_bytes()
            assert stat.S_IMODE(file.stat().st_mode)==(0o755 if mode==b'100755' else 0o644), 'source mode changed'
            blob=hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()
            assert blob==oid.decode(), 'source blob changed'
            entries.append({'path':name,'mode':mode.decode(),'type':'blob','git_blob':blob,'sha256':sha(data)})
        assert {p.relative_to(root).as_posix() for p in root.rglob('*') if not p.is_dir()}=={entry['path'] for entry in entries}, 'extra source objects'
        persist_checked(out/'SOURCE_INPUTS.json',(json.dumps(entries,indent=2)+'\n').encode(),patterns)
        result['source_entries_verified']=len(entries)
        from qualification_matrix import evaluate
        run('privacy_guard',[sys.executable,str(root/HERE/'evidence/privacy_selfcheck.py')])
        rows = evaluate(base/'fixtures/requirements.json',passed+['PRIVACY_GUARD','ALL209_AND_DISCOVERED_TESTS','LEGACY_COUNTS','SOURCE_TREE_VERIFIED'],startup,secrets)
        persist_checked(out/'REQUIREMENTS_RESULTS.json',(json.dumps(rows,indent=2)+'\n').encode(),patterns)
        assert all(row['actual']=='PASS' for row in rows), 'requirement missing actual evidence'
        result['status']='S5_DEV06_ENGINEERING_CHECKS_COMPLETE'
    except Exception as error:
        result['failure']={'class':type(error).__name__,'detail':'qualification failed or unavailable; inspect guarded step logs'}
    finally:
        missing=[path for path in relative if path!='RESULT.json' and not (out/path).is_file()]
        result['missing_allowlisted_outputs']=missing
        hashes={}
        for path in relative:
            if path=='RESULT.json' or not (out/path).is_file():continue
            data=(out/path).read_bytes();inspect(data,patterns);hashes[path]=sha(data)
        result['output_hashes']=hashes
        if missing:result['status']='CHANGES_REQUIRED'
        persist_checked(out/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode(),patterns)
        print(json.dumps({'status':result['status'],'missing_outputs':len(missing),'ready':False}))
    return result['status']!='S5_DEV06_ENGINEERING_CHECKS_COMPLETE'


def verify_legacy(legacy):
    assert legacy['audit9']['cases']==9 and not legacy['audit9']['mismatch_ids']
    assert legacy['extra_controls']['cases']==31 and not legacy['extra_controls']['mismatch_ids']
    dev05=legacy['clean_regression'];assert len(dev05['installed_CLI']['cases'])==89
    dev04r1=dev05['clean_regression'];assert dev04r1['directory_probes']['matched']==49
    dev04=dev04r1['clean_regression'];dev03r1=dev04['clean_regression'];assert dev03r1['path_probes']['matched']==35
    dev03=dev03r1['clean_regression'];assert dev03['UTC106']['matched']==106
    assert dev03['DEV03']['snapshot_variants']==66
    dev02r1=dev03['clean_regression'];assert dev02r1['audit86']['matched']==86
    dev02=dev02r1['clean_regression'];assert dev02['finding_probes']['matched']==12
    assert dev02['Rust_tests']['DEV02_vector_cases']==151
    return {'cli':89,'audit':9,'extra':31,'accepted_rust':209,'dev03_variants':66,
            'dev02_vectors':151,'findings':12,'audit86':86,'utc':106,'directory':49,'path':35}


if __name__=='__main__':
    raise SystemExit(main())
