#!/usr/bin/env python3
"""One startup diagnostic/confirmation with existing release; never full FT CI."""
import argparse, hashlib, importlib.util, json, os, re, secrets, shutil, subprocess, sys, tarfile, tempfile
from pathlib import Path
sys.dont_write_bytecode = True
RELEASE = '638aba1dc20242ed5c0fbea901820aac131bf445'
TREE = 'be73ffcbc23e1158fb72f42ae055f332d454b488'
SHA = 'ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a'
TARGET = 'live_activation_startup_rescue'

def safe_record(value):
    # Only closed booleans, bounded numeric metadata and code/label enums escape.
    labels={'config','pg_ca','secrets_root','recovery','recovery_trust','op_store','release_registry','verifier_context'}
    codes={'HTTP_BIND_FAILED','UNKNOWN_OR_MIXED_STARTUP_PROFILE','INSTALLED_RELEASE_INVALID','PHASE0_BINDING_DRIFT','SIGNED_MIGRATION_HISTORY_DRIFT','CANONICAL_MIGRATION_HISTORY_INVALID','BOOTSTRAP_RUNTIME_UNAVAILABLE','BYOB_CUSTODY_UNAVAILABLE','TELEGRAM_API_CONFIG_INVALID','LIVE_PROVIDER_UNAVAILABLE','DB_REF_ENV_REQUIRED','CONFIG_INVALID','RELEASE_INVALID','SECRET_UNAVAILABLE','STORAGE_UNAVAILABLE','SCHEMA_INCOMPATIBLE','CLOCK_UNSAFE','RESTORE_BARRIER_CLOSED','RECOVERY_CONTROL_UNVERIFIED','RECOVERY_HISTORY_CONTRADICTION','RECOVERY_FENCE_INVALID','RECOVERY_GENERATION_INVALID','RECOVERY_CASE_INCOMPLETE','RECOVERY_TARGETS_UNVERIFIED','RECOVERY_RECEIPT_FENCE_MISMATCH','RESTORE_WATERMARK_UNAVAILABLE','RECOVERY_READY_ACK_REQUIRED','PROCESS_MODE_MISMATCH','SHUTTING_DOWN_DRAIN','POSTGRES_CONNECT_FAILED','DB_CLOCK_QUERY_FAILED','ACTIVE_CONFIG_STARTUP_BINDING_DRIFT','PENDING_CONFIG_AUTO_ACTIVATED','RECOVERY_STATE_INVALID','RECOVERY_STATE_UNVERIFIED','RECOVERY_TRUST_REQUIRED','PILOT_AUTH_PORT_UNAVAILABLE','BYOB_CUSTODY_ROOT_REQUIRED','OP_AUTHORITY_STORE_REQUIRED','DEPLOYMENT_ID_MISMATCH','INVALID_LISTEN_ADDR','RUNTIME_INIT_FAILED','DB_REF_ENV_MISSING','DB_REF_ENV_EMPTY','AUTH_FILE_PERMISSIONS_TOO_OPEN','AUTH_FILE_UNAVAILABLE','AUTH_FILE_READ_FAILED','RELEASE_MANIFEST_INVALID','STORAGE_ROOT_UNRESOLVED','TARGET_SCHEMA_UNRESOLVED'}
    result={}
    for k in ('pid','exit_code','signal','http_status','live_http_status','runtime_status','unauthenticated_session_status'):
        v=value.get(k)
        if v is None or type(v) is int and 0 <= v <= 2**31: result[k]=v
    for k in ('running','db_available','ready_request_failed','live_request_failed','ready','miniapp_html','asset','cleanup_ok'):
        if type(value.get(k)) is bool: result[k]=value[k]
    for k in ('readiness_codes','stderr_codes'):
        if isinstance(value.get(k),list): result[k]=[c for c in value[k] if isinstance(c,str) and c in codes][:40]
    if isinstance(value.get('files'),list):
        result['files']=[]
        for f in value['files'][:8]:
            if not isinstance(f,dict) or f.get('label') not in labels: continue
            result['files'].append({'label':f['label'],'exists':f.get('exists') is True,
                **{k:f[k] for k in ('uid','mode') if type(f.get(k)) is int and 0<=f[k]<=2**31}})
    return result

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
    result={'task':'FT-STARTUP-RESCUE-01','iteration':a.iteration,'status':'FAILED','source':a.source,'tree':a.tree,'release_source':RELEASE,'login_prerequisite':'REAL_TELEGRAM_PROVIDER_AND_CONFIGURED_OWNER_REQUIRED','browser_opening':'NOT_RUN','archive_sha256':SHA,'cleanup_ok':False,'snapshots':[],'smoke':None}
    try:
        m.provenance(repo,a.source,a.tree)
        changed=m.git(repo,'diff','--name-only',RELEASE,'HEAD','--','crates','apps','Cargo.toml','Cargo.lock').splitlines()
        m.require(not any('/src/' in p or p.endswith(('Cargo.toml','Cargo.lock')) for p in changed),'release_product_source_changed')
        archive=m.regular(Path(a.archive).resolve())
        m.require(hashlib.sha256(archive.read_bytes()).hexdigest()==SHA,'existing_release_checksum_mismatch')
        m.verify_archive(archive,repo,RELEASE,TREE)
        unpack=private/'release';unpack.mkdir()
        with tarfile.open(archive,'r:gz') as bundle:bundle.extractall(unpack,filter='data')
        for path in (unpack/'migrations').rglob('*'):
            if path.is_file():m.require(path.read_bytes()==(repo/'migrations'/path.relative_to(unpack/'migrations')).read_bytes(),'release_migrations_changed')
        m.require(not web.exists(),'preserve_existing_web_output');shutil.copytree(unpack/'web',web);owns_web=True
        helpers=m.historical_utilities(repo);_,node,_,_=helpers.ensure_pinned_node(private)
        ns=m.fixture_namespace(commands,private)
        pg=m.tls_pg(commands,private,containers)
        work=private/'work';shots=private/'shots';work.mkdir();shots.mkdir()
        schemas=m.schema_inputs(repo,[repo/'docs/development/DEV-10/migrations/001_isolated_identity_session.sql',repo/'docs/development/DEV-11/migrations/001_isolated_mfa.sql'])
        values=dict(pg,CORE_BIN=str(unpack/'bin/genezis-core'),NODE_BIN=str(node),CHROME_BIN='/usr/bin/false',REPO_ROOT=str(repo),WORK_DIR=str(work),SCREENSHOT_DIR=str(shots),E2E_SCRIPT=str(repo/'docs/development/LIVE-ACTIVATION-01/live_activation_browser.mjs'),SCHEMA_10=str(schemas[0]),SCHEMA_11=str(schemas[1]),RELEASE_ARCHIVE=str(archive),SOURCE_COMMIT=a.source,SOURCE_TREE=a.tree,PLATFORM_BOT_TOKEN='123456789:AA'+secrets.token_urlsafe(32),WEBHOOK_SECRET=secrets.token_urlsafe(32),OWNER_TELEGRAM_USER_ID='10001')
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
    p=argparse.ArgumentParser();p.add_argument('--repo',required=True);p.add_argument('--archive',required=True);p.add_argument('--output',required=True);p.add_argument('--source',required=True);p.add_argument('--tree',required=True);p.add_argument('--iteration',choices=['diagnostic','confirmation'],required=True)
    raise SystemExit(main(p.parse_args()))
