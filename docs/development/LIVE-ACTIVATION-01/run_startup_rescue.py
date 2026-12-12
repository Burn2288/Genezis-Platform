#!/usr/bin/env python3
"""One startup diagnostic/confirmation with existing release; never full FT CI."""
import argparse, functools, hashlib, importlib.util, json, os, re, secrets, shutil, subprocess, sys, tarfile, tempfile
from pathlib import Path
sys.dont_write_bytecode = True
RELEASE = '638aba1dc20242ed5c0fbea901820aac131bf445'
TREE = 'be73ffcbc23e1158fb72f42ae055f332d454b488'
SHA = 'ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a'
TARGET = 'live_activation_startup_rescue'
REUSED_CORE_SOURCE='a99afdf659a18ec1ad86c64d45ed0db7dbc11111'
REUSED_CORE_TREE='b06a8be52b26b1061ea088b29d66e1f62f8b659a'
REUSED_CORE_SHA='523b1f465636e235a89dc064af2c902bdf1bea43b0b3c5fafc085f591cdb7124'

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
    for k in ('pid','exit_code','signal','http_status','live_http_status','runtime_status','unauthenticated_session_status','stderr_bytes','stdout_bytes','assets_count','miniapp_html_status','protected_status','synthetic_status','health_live_status','health_ready_status','unauthenticated_action_status'):
        v=value.get(k)
        if k in value and (v is None or type(v) is int and 0 <= v <= 2**31): result[k]=v
    for k in ('running','db_available','ready_request_failed','live_request_failed','ready','miniapp_html','asset','cleanup_ok','diagnostic_evidence_gap','output_truncated','capture_complete','runtime_audience_matches','core_started','core_ready','protected_authority_denied','synthetic_privileged_denied','browser_screenshot','application_smoke_ok','synthetic_personas','synthetic_entry','unauthenticated_action_denied'):
        if k in value and (value[k] is None or type(value[k]) is bool): result[k]=value[k]
    for k in ('readiness_codes','stderr_codes','stdout_codes','runtime_codes'):
        if isinstance(value.get(k),list):
            result[k]=sorted({c for c in value[k] if isinstance(c,str) and c in codes})
            if any(not isinstance(c,str) or c not in codes for c in value[k]):result['diagnostic_evidence_gap']=True
        elif k in value:result['diagnostic_evidence_gap']=True
    for k in ('APPLICATION_SMOKE_RESULT','CLEANUP_RESULT'):
        if value.get(k) in ('PASS','FAILED','UNVERIFIED','NOT_RUN'):result[k]=value[k]
    for k in ('required_asset_statuses','synthetic_privileged_statuses'):
        if k in value:
            statuses=value[k]
            if isinstance(statuses,list) and len(statuses)<=32 and all(v is None or type(v) is int and 100<=v<=599 for v in statuses):result[k]=statuses
            else:result['diagnostic_evidence_gap']=True
    if value.get('login_prerequisite')=='REAL_TELEGRAM_PROVIDER_AND_CONFIGURED_OWNER_REQUIRED':
        result['login_prerequisite']=value['login_prerequisite']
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

PATCHED_CORE_PATHS=frozenset({'crates/runtime/src/core_ops/config_native.rs','crates/runtime/src/core_ops/mod.rs'})

def product_delta_allowed(changed, patched):
    product={p for p in changed if '/src/' in p or p.endswith(('Cargo.toml','Cargo.lock'))
             or p in ('apps/mini-app/package.json','apps/mini-app/package-lock.json','apps/mini-app/vendor-lock.json')}
    return product==PATCHED_CORE_PATHS if patched else not product


def ingest_safe_output(result, raw):
    for line in raw.splitlines():
        if len(line)>65536:continue
        for prefix,key in ((b'LIVE_ACT_STARTUP_JSON=','snapshots'),(b'LIVE_ACT_STARTUP_SMOKE_JSON=','smoke'),(b'LIVE_ACT_STARTUP_CLEANUP_JSON=','target_cleanup')):
            if not line.startswith(prefix):continue
            try:value=safe_record(json.loads(line[len(prefix):]))
            except (ValueError,TypeError):continue
            if key=='snapshots':
                if value not in result[key] and len(result[key])<8:result[key].append(value)
            else:
                if result.get(key) is None:result[key]={}
                result[key].update(value)

def application_outcome(smoke):
    if not isinstance(smoke,dict):return 'UNVERIFIED'
    if smoke.get('application_smoke_ok') is False or smoke.get('APPLICATION_SMOKE_RESULT')=='FAILED':return 'FAILED'
    if smoke.get('application_smoke_ok') is True or smoke.get('APPLICATION_SMOKE_RESULT')=='PASS':return 'PASS'
    return 'UNVERIFIED'


def persist_result(output, result):
    temporary=output/'STARTUP_RESCUE.json.tmp'
    temporary.write_text(json.dumps(result,indent=2)+'\n')
    temporary.replace(output/'STARTUP_RESCUE.json')

def finalize_cleanup(output, result, containers, namespace, owns_web, web, private):
    # Preserve ONLY the existing safe result before any external cleanup call.
    execution_status=result['status']
    result.update(execution_status=execution_status,status='CLEANUP_PENDING',cleanup_ok=False,
                  APPLICATION_SMOKE_RESULT=application_outcome(result.get('smoke')),CLEANUP_RESULT='PENDING')
    persist_result(output,result)
    errors=[]
    def attempt(label, action):
        try:
            if not action():errors.append(label+'_failed')
        except subprocess.TimeoutExpired:
            errors.append(label+'_timeout')
        except Exception:
            errors.append(label+'_failed')
    def remove_tree(path):
        if path.exists():shutil.rmtree(path)
        return not path.exists()
    for name in containers:
        attempt('container_cleanup',lambda:subprocess.run(['docker','rm','-f','-v',name],capture_output=True,timeout=30).returncode==0)
    if namespace is not None:
        def remove_namespace():
            p=subprocess.run(namespace['prefix']+['rmdir',str(namespace['root'])],capture_output=True,timeout=15)
            return p.returncode==0 or not namespace['root'].exists()
        attempt('namespace_cleanup',remove_namespace)
    if owns_web:attempt('web_cleanup',lambda:remove_tree(web))
    attempt('private_cleanup',lambda:remove_tree(private))
    target=(result.get('target_cleanup') or {}).get('cleanup_ok',(result.get('smoke') or {}).get('cleanup_ok'))
    target_result='PASS' if target is True else 'FAILED' if target is False else 'UNVERIFIED'
    cleanup_result='FAILED' if errors or target is False else 'PASS' if target is True else 'UNVERIFIED'
    result.update(cleanup_ok=cleanup_result=='PASS',cleanup_errors=errors,CLEANUP_RESULT=cleanup_result,
                  RUNNER_CLEANUP_RESULT='PASS' if not errors else 'FAILED',TARGET_CLEANUP_RESULT=target_result,
                  status=execution_status if cleanup_result=='PASS' else 'CLEANUP_FAILED' if cleanup_result=='FAILED' else 'CLEANUP_UNVERIFIED')
    persist_result(output,result)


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
    result={'task':'FT-STARTUP-FINAL-CONFIRMATION','iteration':a.iteration,'status':'FAILED','source':a.source,'tree':a.tree,'release_source':RELEASE,'login_prerequisite':'REAL_TELEGRAM_PROVIDER_AND_CONFIGURED_OWNER_REQUIRED','browser_opening':'NOT_RUN','archive_sha256':SHA,'patched_core_requested':a.build_patched_core,'cleanup_ok':False,'snapshots':[],'smoke':None}
    try:
        m.provenance(repo,a.source,a.tree)
        changed=m.git(repo,'diff','--name-only',RELEASE,'HEAD','--','crates','apps','Cargo.toml','Cargo.lock').splitlines()
        m.require(product_delta_allowed(changed,a.build_patched_core or bool(a.reuse_patched_core)),'release_product_source_changed')
        archive=m.regular(Path(a.archive).resolve())
        m.require(hashlib.sha256(archive.read_bytes()).hexdigest()==SHA,'existing_release_checksum_mismatch')
        m.verify_archive(archive,repo,RELEASE,TREE)
        unpack=private/'release';unpack.mkdir()
        with tarfile.open(archive,'r:gz') as bundle:bundle.extractall(unpack,filter='data')
        for path in (unpack/'migrations').rglob('*'):
            if path.is_file():m.require(path.read_bytes()==(repo/'migrations'/path.relative_to(unpack/'migrations')).read_bytes(),'release_migrations_changed')
        m.require(not web.exists(),'preserve_existing_web_output');shutil.copytree(unpack/'web',web);owns_web=True
        helpers=m.historical_utilities(repo);_,node,_,_=helpers.ensure_pinned_node(private)
        original_core=m.regular(unpack/'bin/genezis-core')
        chosen_core=original_core
        result.update(original_core_sha256=hashlib.sha256(original_core.read_bytes()).hexdigest(),
                      core_origin='verified_archive',core_source=RELEASE,core_tree=TREE)
        if a.reuse_patched_core:
            directory=Path(a.reuse_patched_core).resolve()
            chosen_core=m.regular(directory/'genezis-core')
            metadata=json.loads(m.regular(directory/'PROVENANCE.json').read_text())
            m.require(metadata.get('core_sha256')==REUSED_CORE_SHA and metadata.get('core_source')==REUSED_CORE_SOURCE and metadata.get('core_tree')==REUSED_CORE_TREE,'reused_core_provenance_mismatch')
            m.require(metadata.get('archive_sha256')==SHA and metadata.get('release_source')==RELEASE,'reused_core_archive_mismatch')
            m.require(m.regular(directory/'genezis-core.sha256').read_text()==REUSED_CORE_SHA+'  genezis-core\n','reused_core_checksum_file_mismatch')
            m.require(hashlib.sha256(chosen_core.read_bytes()).hexdigest()==REUSED_CORE_SHA,'reused_core_checksum_mismatch')
            since_build=m.git(repo,'diff','--name-only',REUSED_CORE_SOURCE,'HEAD','--','crates','apps','Cargo.toml','Cargo.lock').splitlines()
            m.require(product_delta_allowed(since_build,False),'reused_core_product_source_changed')
            chosen_core.chmod(0o755) # GitHub artifact transport does not preserve executable mode.
            result.update(core_origin='reused_patched_artifact',core_source=REUSED_CORE_SOURCE,core_tree=REUSED_CORE_TREE,
                          core_build_toolchain='1.85.0',core_artifact_run=48958723593,patched_product_paths=sorted(PATCHED_CORE_PATHS))
        if a.build_patched_core:
            # Proven numeric version-binding defect only. Exactly one release
            # Core build; no frontend build, packaging, or archive replacement.
            commands.call('patched-core-build',['cargo','+1.85.0','build','--locked','--release','-p','genezis-core'],timeout=1200)
            chosen_core=m.regular(private/'target/release/genezis-core')
            result.update(core_origin='patched_source_build',core_source=a.source,core_tree=a.tree,
                          core_build_toolchain='1.85.0',patched_product_paths=sorted(PATCHED_CORE_PATHS))
        m.require(m.elf_x86_64(chosen_core.read_bytes()[:64]),'selected_core_not_x86_64_elf')
        result['core_sha256']=hashlib.sha256(chosen_core.read_bytes()).hexdigest()
        if a.build_patched_core or a.reuse_patched_core:
            # Retain only the selected public executable before private cleanup,
            # even when later startup fails. This is not a new release package.
            retained=output/'core';retained.mkdir(mode=0o700)
            shutil.copyfile(chosen_core,retained/'genezis-core')
            (retained/'genezis-core').chmod(0o755)
            m.require(hashlib.sha256((retained/'genezis-core').read_bytes()).hexdigest()==result['core_sha256'],'retained_core_checksum_mismatch')
            (retained/'genezis-core.sha256').write_text(result['core_sha256']+'  genezis-core\n')
            metadata={k:result[k] for k in ('core_origin','core_source','core_tree','core_sha256','core_build_toolchain','patched_product_paths','original_core_sha256','release_source','archive_sha256')}
            if 'core_artifact_run' in result:metadata['reused_artifact_run']=result['core_artifact_run']
            metadata.update(original_archive_tree=TREE,original_archive_run=48617983071,
                            startup_status='NOT_ATTESTED_BY_THIS_FILE')
            (retained/'PROVENANCE.json').write_text(json.dumps(metadata,indent=2)+'\n')
            result['core_retained']=True
        ns=m.fixture_namespace(commands,private)
        # Reuse the existing namespace collector for this target's bounded PNGs.
        text=ns['script'].read_text()
        condition='if [ "$result" -eq 0 ] && [ "$target" = live_activation_functional ]; then'
        m.require(text.count(condition)==1,'screenshot_collector_contract_changed')
        ns['script'].write_text(text.replace(condition,'if [ "$target" = live_activation_startup_rescue ]; then'))
        pg=m.tls_pg(commands,private,containers)
        work=private/'work';shots=private/'shots';work.mkdir();shots.mkdir()
        schemas=m.schema_inputs(repo,[repo/'docs/development/DEV-10/migrations/001_isolated_identity_session.sql',repo/'docs/development/DEV-11/migrations/001_isolated_mfa.sql'])
        chrome=next((shutil.which(c) for c in ('google-chrome','google-chrome-stable','chromium','chromium-browser') if shutil.which(c)), '/usr/bin/false')
        values=dict(pg,CORE_BIN=str(chosen_core),NODE_BIN=str(node),CHROME_BIN=chrome,REPO_ROOT=str(repo),WORK_DIR=str(work),SCREENSHOT_DIR=str(shots),E2E_SCRIPT=str(repo/'docs/development/LIVE-ACTIVATION-01/live_activation_browser.mjs'),SCHEMA_10=str(schemas[0]),SCHEMA_11=str(schemas[1]),RELEASE_ARCHIVE=str(archive),SOURCE_COMMIT=a.source,SOURCE_TREE=a.tree,PLATFORM_BOT_TOKEN='123456789:AA'+secrets.token_urlsafe(32),WEBHOOK_SECRET=secrets.token_urlsafe(32),OWNER_TELEGRAM_USER_ID='10001')
        m.require(values.keys()==m.ENV_CONTRACT.keys(),'rescue_env_drift')
        # Build ONLY this small integration helper and its library dependencies.
        _,built,_=commands.call('startup-helper-build',['cargo','+1.85.0','test','--locked','-p','genezis-runtime','--test',TARGET,'--no-run','--message-format=json'],timeout=1200)
        binary=m.test_binary(built,TARGET)
        code,out,err=commands.call(TARGET,m.namespace_target(ns,binary,TARGET,work,shots),env=dict(env,**{'LIVE_ACT_'+k:v for k,v in values.items()}),timeout=180,check=False)
        result['target_exit']=code
        ingest_safe_output(result,err)
        ingest_safe_output(result,out)
        result['status']='SMOKE_PASSED' if code==0 and application_outcome(result['smoke'])=='PASS' else 'STARTUP_BLOCKED'
        if code:result['failure_class']=m.target_failure_class(err)
    except Exception as e:
        result['failure_class']=str(e) if isinstance(e,m.Failure) else 'rescue_failed'
        # A bounded target timeout must not erase already emitted safe markers.
        if commands.stage==TARGET and commands.steps:
            index=len(commands.steps)-1
            for suffix in ('err','out'):
                path=private/f'{index}.{suffix}'
                if path.is_file():
                    with path.open('rb') as capture:ingest_safe_output(result,capture.read(32*1024*1024))
    finally:
        result['last_command_stage']=commands.stage
        if 'shots' in locals():
            raw=shots/'first-interface.png'
            if raw.is_file() and not raw.is_symlink():
                try:
                    m.require(raw.stat().st_size<=2*1024*1024,'first_screenshot_limit')
                    clean,meta=helpers.validate_and_strip_png_bytes(raw.read_bytes(),'first-interface.png',100,100)
                    dest=output/'screenshots';dest.mkdir(mode=0o700)
                    (dest/'first-interface.png').write_bytes(clean)
                    result.update(browser_opening='ANONYMOUS_CAPTURE_REVIEW_REQUIRED',screenshot_sha256=hashlib.sha256(clean).hexdigest())
                except Exception:result['browser_opening']='CAPTURE_VALIDATION_FAILED'
        finalize_cleanup(output,result,containers,ns,owns_web,web,private)
    print(json.dumps({'status':result['status'],'cleanup_ok':result['cleanup_ok']}))
    return 0 if result['status']=='SMOKE_PASSED' else 1

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--repo',required=True);p.add_argument('--preflight',action='store_true');core=p.add_mutually_exclusive_group();core.add_argument('--build-patched-core',action='store_true');core.add_argument('--reuse-patched-core');p.add_argument('--archive');p.add_argument('--output');p.add_argument('--source');p.add_argument('--tree');p.add_argument('--iteration',choices=['diagnostic','confirmation'])
    a=p.parse_args()
    if a.preflight:raise SystemExit(preflight_labels(a.repo))
    if not all((a.archive,a.output,a.source,a.tree,a.iteration)):p.error('missing startup execution inputs')
    preflight_labels(a.repo)
    raise SystemExit(main(a))
