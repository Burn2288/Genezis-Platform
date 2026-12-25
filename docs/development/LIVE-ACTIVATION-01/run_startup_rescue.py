#!/usr/bin/env python3
"""One startup diagnostic/confirmation with existing release; never full FT CI."""
import argparse, functools, hashlib, importlib.util, json, os, re, secrets, shutil, subprocess, sys, tarfile, tempfile
from pathlib import Path
sys.dont_write_bytecode = True
RELEASE = '638aba1dc20242ed5c0fbea901820aac131bf445'
TREE = 'be73ffcbc23e1158fb72f42ae055f332d454b488'
SHA = 'ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a'
TARGET = 'live_activation_startup_rescue'

@functools.lru_cache(maxsize=2)
def startup_safe_labels(repo=None):
    root=Path(repo) if repo is not None else Path(__file__).resolve().parents[3]
    text=(root/'crates/runtime/tests/live_activation_fixture/mod.rs').read_text()
    body=text.split('pub const STARTUP_SAFE_LABELS: &str = r#"',1)[1].split('"#;',1)[0]
    if not re.fullmatch(r'\s*(?:[A-Z][A-Z0-9_]{2,95}\s+)+',body):
        raise ValueError('invalid_closed_startup_labels')
    labels=frozenset(body.split())
    if not 1<=len(labels)<=4096:raise ValueError('invalid_closed_startup_label_count')
    return labels


def safe_record(value):
    # Only closed booleans, bounded numeric metadata and code/label enums escape.
    labels={'config','pg_ca','secrets_root','recovery','recovery_trust','op_store','release_registry','verifier_context'}
    codes=startup_safe_labels()
    result={}
    for k in ('pid','exit_code','signal','http_status','live_http_status','runtime_status','unauthenticated_session_status','stderr_bytes','stdout_bytes'):
        v=value.get(k)
        if v is None or type(v) is int and 0 <= v <= 2**31: result[k]=v
    for k in ('running','db_available','ready_request_failed','live_request_failed','ready','miniapp_html','asset','cleanup_ok','diagnostic_evidence_gap','output_truncated','capture_complete'):
        if type(value.get(k)) is bool: result[k]=value[k]
    for k in ('readiness_codes','stderr_codes','stdout_codes'):
        if isinstance(value.get(k),list):
            result[k]=sorted({c for c in value[k] if isinstance(c,str) and c in codes})
            if any(not isinstance(c,str) or c not in codes for c in value[k]):result['diagnostic_evidence_gap']=True
        elif k in value:result['diagnostic_evidence_gap']=True
    if isinstance(value.get('files'),list):
        result['files']=[]
        for f in value['files'][:8]:
            if not isinstance(f,dict) or f.get('label') not in labels: continue
            result['files'].append({'label':f['label'],'exists':f.get('exists') is True,
                **{k:f[k] for k in ('uid','mode') if type(f.get(k)) is int and 0<=f[k]<=2**31}})
    return result

def preflight_labels(repo):
    root=Path(repo);labels=startup_safe_labels(root)
    inventory=subprocess.check_output(['git','-C',str(root),'show','-s','--format=%B','1032ea308eb13f74a8f987c2152701cbd053a73a'],text=True,timeout=30)
    actual=set()
    for line in inventory.splitlines():
        if re.fullmatch(r'[A-Z][A-Z0-9_]*(?::[A-Z][A-Z0-9_]*)*(?:, [A-Z][A-Z0-9_]*(?::[A-Z][A-Z0-9_]*)*)*',line):
            for code in line.split(', '):actual.update(code.split(':'))
    if not actual:raise ValueError('startup_inventory_missing')
    if not actual<=labels:raise ValueError('startup_safe_label_coverage_gap')
    for code in labels:
        projected=safe_record({'stderr_codes':[code],'stdout_codes':[code],'readiness_codes':[code]})
        if any(projected[k]!=[code] for k in ('stderr_codes','stdout_codes','readiness_codes')):raise ValueError('startup_projection_gap')
    unknown='UNRECOGNIZED_STARTUP_TEST_CANARY_73819'
    assert unknown not in labels
    projection=safe_record({'stderr_codes':[unknown]})
    assert projection['stderr_codes']==[] and projection['diagnostic_evidence_gap'] is True
    print(json.dumps({'preflight':'PASS','source_fixed_labels':len(actual),'closed_labels':len(labels),'python_all_labels_preserved':True,'unknown_is_evidence_gap':True}))
    return 0

# Reviewed S1 06493d3c, including the numeric comparison regression.
PATCH = {
    'crates/runtime/src/core_ops/config_native.rs': '751fcb08638dba75549a97c42306bbda171d4d11',
    'crates/runtime/src/core_ops/mod.rs': '8ab03c3859cc6aac4273bc98cce012f8b1fe9c9c',
}


def verify_product(m,repo,patched,ref='HEAD'):
    changed=m.git(repo,'diff','--no-renames','--name-only',RELEASE,ref,'--',
                  'crates','apps','Cargo.toml','Cargo.lock','.cargo').splitlines()
    product={p for p in changed if '/src/' in p or p.startswith('.cargo/')
             or p.endswith(('Cargo.toml','Cargo.lock','build.rs'))}
    m.require(product==(set(PATCH) if patched else set()),'release_product_source_changed')
    if patched:
        for path,blob in PATCH.items():
            m.require(m.git(repo,'ls-tree',ref,'--',path)==f'100644 blob {blob}\t{path}',
                      'unexpected_core_patch')


def main(a):
    repo=Path(a.repo).resolve(); output=Path(a.output).resolve()
    spec=importlib.util.spec_from_file_location('existing_liveact',repo/'docs/development/LIVE-ACTIVATION-01/run_live_activation_ci.py')
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
    m.require(not output.exists() and not output.is_relative_to(repo),'unsafe_rescue_output')
    output.mkdir(mode=0o700,parents=True)
    private=Path(tempfile.mkdtemp(prefix='startup-rescue-private-'));os.chmod(private,0o700)
    containers=[];ns=None;web=repo/'apps/mini-app/dist';owns_web=False
    env=dict(os.environ,CARGO_TARGET_DIR=str(private/'target'),CARGO_INCREMENTAL='0',PYTHONDONTWRITEBYTECODE='1',RUSTUP_TOOLCHAIN='1.85.0')
    for key in ('RUSTFLAGS','RUSTDOCFLAGS','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER','PYTHONPATH'):env.pop(key,None)
    commands=m.Commands(repo,private,env)
    result={'task':'FT-STARTUP-RESCUE-02','iteration':a.iteration,'status':'FAILED','source':a.source,'tree':a.tree,'release_source':RELEASE,'login_prerequisite':'REAL_TELEGRAM_PROVIDER_AND_CONFIGURED_OWNER_REQUIRED','browser_opening':'NOT_RUN','archive_sha256':SHA,'cleanup_ok':False,'snapshots':[],'smoke':None}
    try:
        m.provenance(repo,a.source,a.tree)
        verify_product(m,repo,a.patched_core)
        archive=m.regular(Path(a.archive).resolve())
        m.require(hashlib.sha256(archive.read_bytes()).hexdigest()==SHA,'existing_release_checksum_mismatch')
        m.verify_archive(archive,repo,RELEASE,TREE)
        unpack=private/'release';unpack.mkdir()
        with tarfile.open(archive,'r:gz') as bundle:bundle.extractall(unpack,filter='data')
        core=m.regular(unpack/'bin/genezis-core')
        result.update(release_tree=TREE,release_core_sha256=hashlib.sha256(core.read_bytes()).hexdigest())
        if a.patched_core:
            commands.call('patched-core-build',['cargo','+1.85.0','build','--locked','--release',
                                                '-p','genezis-core','--bin','genezis-core'],timeout=1200)
            m.provenance(repo,a.source,a.tree)
            core=m.regular(private/'target/release/genezis-core')
        raw=core.read_bytes()
        m.require(m.elf_x86_64(raw) and os.access(core,os.X_OK),'invalid_startup_core')
        result.update(core_mode='patched' if a.patched_core else 'release',
                      core_source=a.source if a.patched_core else RELEASE,
                      core_tree=a.tree if a.patched_core else TREE,
                      core_sha256=hashlib.sha256(raw).hexdigest())
        del raw
        for path in (unpack/'migrations').rglob('*'):
            if path.is_file():m.require(path.read_bytes()==(repo/'migrations'/path.relative_to(unpack/'migrations')).read_bytes(),'release_migrations_changed')
        m.require(not web.exists(),'preserve_existing_web_output');shutil.copytree(unpack/'web',web);owns_web=True
        helpers=m.historical_utilities(repo);_,node,_,_=helpers.ensure_pinned_node(private)
        ns=m.fixture_namespace(commands,private)
        pg=m.tls_pg(commands,private,containers)
        work=private/'work';shots=private/'shots';work.mkdir();shots.mkdir()
        schemas=m.schema_inputs(repo,[repo/'docs/development/DEV-10/migrations/001_isolated_identity_session.sql',repo/'docs/development/DEV-11/migrations/001_isolated_mfa.sql'])
        values=dict(pg,CORE_BIN=str(core),NODE_BIN=str(node),CHROME_BIN='/usr/bin/false',REPO_ROOT=str(repo),WORK_DIR=str(work),SCREENSHOT_DIR=str(shots),E2E_SCRIPT=str(repo/'docs/development/LIVE-ACTIVATION-01/live_activation_browser.mjs'),SCHEMA_10=str(schemas[0]),SCHEMA_11=str(schemas[1]),RELEASE_ARCHIVE=str(archive),SOURCE_COMMIT=a.source,SOURCE_TREE=a.tree,PLATFORM_BOT_TOKEN='123456789:AA'+secrets.token_urlsafe(32),WEBHOOK_SECRET=secrets.token_urlsafe(32),OWNER_TELEGRAM_USER_ID='10001')
        m.require(values.keys()==m.ENV_CONTRACT.keys(),'rescue_env_drift')
        # Build ONLY this small integration helper and its library dependencies.
        _,built,_=commands.call('startup-helper-build',['cargo','+1.85.0','test','--locked','-p','genezis-runtime','--test',TARGET,'--no-run','--message-format=json'],timeout=1200)
        binary=m.test_binary(built,TARGET)
        code,out,err=commands.call(TARGET,m.namespace_target(ns,binary,TARGET,work,shots),env=dict(env,**{'LIVE_ACT_'+k:v for k,v in values.items()}),timeout=180,check=False)
        result['target_exit']=code
        for line in err.splitlines():
            for prefix,key in ((b'LIVE_ACT_STARTUP_JSON=','snapshots'),(b'LIVE_ACT_STARTUP_SMOKE_JSON=','smoke')):
                if line.startswith(prefix):
                    try:value=safe_record(json.loads(line[len(prefix):]))
                    except (ValueError,TypeError):continue
                    if key=='snapshots':result[key].append(value)
                    else:result[key]=value
        result['status']='SMOKE_PASSED' if code==0 and result['smoke'] and result['smoke'].get('ready') else 'STARTUP_BLOCKED'
        if code:result['failure_class']=m.target_failure_class(err)
    except Exception as e:
        result['failure_class']=str(e) if isinstance(e,m.Failure) else 'rescue_failed'
    finally:
        ok=True
        for name in containers:
            p=subprocess.run(['docker','rm','-f','-v',name],capture_output=True,timeout=30);ok=ok and p.returncode==0
        if ns is not None:
            p=subprocess.run(ns['prefix']+['rmdir',str(ns['root'])],capture_output=True,timeout=15);ok=ok and (p.returncode==0 or not ns['root'].exists())
        if owns_web:shutil.rmtree(web)
        shutil.rmtree(private);result['cleanup_ok']=ok and not private.exists()
        if not result['cleanup_ok']:result['status']='CLEANUP_FAILED'
    (output/'STARTUP_RESCUE.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps({'status':result['status'],'cleanup_ok':result['cleanup_ok']}))
    return 0 if result['status']=='SMOKE_PASSED' else 1

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--repo',required=True);p.add_argument('--preflight',action='store_true');p.add_argument('--archive');p.add_argument('--output');p.add_argument('--source');p.add_argument('--tree');p.add_argument('--iteration',choices=['diagnostic','confirmation'])
    p.add_argument('--patched-core',action='store_true')
    a=p.parse_args()
    if a.preflight:raise SystemExit(preflight_labels(a.repo))
    if not all((a.archive,a.output,a.source,a.tree,a.iteration)):p.error('missing startup execution inputs')
    preflight_labels(a.repo)
    raise SystemExit(main(a))
