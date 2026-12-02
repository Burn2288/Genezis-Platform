"""Finite corrected same-DB R1 acceptance. Temporary composition is not qualification."""
import argparse,hashlib,importlib.util,json,os,re,shutil,subprocess,sys,tempfile,time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime,timezone
from pathlib import Path
sys.dont_write_bytecode=True
R1=Path('docs/development/DEV-07/CORRECTION-R1');OLD=Path('docs/development/DEV-07')
MOUNTS={'release':'/opt/genezis/release','context':'/etc/genezis/release-verifier','registry':'/etc/genezis/release-trust','trusted':'/opt/genezis/trusted','input':'/inputs','secrets':'/run/dev07/secrets','evidence':'/evidence'}
FACTS="SELECT n.nspname,c.relname,c.relkind,c.relpersistence,pg_get_userbyid(c.relowner),c.relrowsecurity,c.relforcerowsecurity FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' ORDER BY c.relname;SELECT c.relname,a.attname,format_type(a.atttypid,a.atttypmod),a.attnotnull FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND a.attnum>0 AND NOT a.attisdropped ORDER BY c.relname,a.attnum;SELECT conrelid::regclass,conname,pg_get_constraintdef(oid) FROM pg_constraint WHERE connamespace='public'::regnamespace ORDER BY conname;SELECT CASE WHEN to_regclass('public.schema_migrations') IS NULL THEN 'absent' ELSE 'present' END;"
def git(repo,*args):return subprocess.check_output(['git','-C',str(repo),*args]).decode().strip()
def key(deployment):
 h=hashlib.sha256(b'genezis.advisory.v1\0')
 for value in (deployment.encode(),b'schema-migration-v1'):h.update(len(value).to_bytes(8,'big'));h.update(value)
 return int.from_bytes(h.digest()[:8],'big',signed=True)
def operator(a):
 repo=a.repo.resolve()
 assert Path(__file__).read_bytes()==(repo/R1/'qualification/r1_suite.py').read_bytes()
 sys.path.insert(0,str(repo/OLD/'qualification'));spec=importlib.util.spec_from_file_location('r1_operator_environment',repo/OLD/'qualification/environment.py');module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
 from r1_inventory import operator_names
 env=module.Environment(a.output);r={'status':'PARTIAL','source':git(repo,'rev-parse','HEAD'),'tree':git(repo,'rev-parse','HEAD^{tree}'),'scope':'S2 real disposable SQL operator tests; explicit loopback trust, not TLS admission','ready':False,'native_binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest(),'operator_names':operator_names()}
 try:
  env.start();env.sql('operator-databases','CREATE DATABASE genezis_dev07_s2_r1_disposable;CREATE DATABASE genezis_dev07_s2_declared_schema;')
  env.run('operator-loopback-hba',['docker','exec',env.pg,'sh','-c',"printf 'local all all trust\\nhost all postgres 127.0.0.1/32 trust\\nhost all all 0.0.0.0/0 scram-sha-256\\n' > /var/lib/postgresql/data/pg_hba.conf"])
  env.sql('operator-reload-hba','SELECT pg_reload_conf();')
  tools=env.private/'operator';tools.mkdir();shutil.copyfile(a.binary,tools/'tests');(tools/'tests').chmod(0o755);libs=tools/'libs';libs.mkdir()
  for n in ('ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1'):shutil.copyfile(Path('/lib/x86_64-linux-gnu')/n,libs/n);(libs/n).chmod(0o755)
  env.run('operator-copy',['docker','cp',str(tools),env.pg+':/tmp/r1-operator'])
  for label,name in operator_names().items():
   raw=env.run(label,['docker','exec','--env','GENEZIS_DEV07_S2_PORT=5432',env.pg,'/tmp/r1-operator/libs/ld-linux-x86-64.so.2','--library-path','/tmp/r1-operator/libs','/tmp/r1-operator/tests','--ignored','--exact',name,'--test-threads=1','--nocapture'],timeout=180)
   assert b'1 passed; 0 failed; 0 ignored;'in raw and ('test '+name+' ...').encode()in raw
  r['status']='R1_S2_ACTUAL_OPERATOR_TESTS_COMPLETE_NOT_TLS_ADMISSION'
 except Exception as error:r['failure_class']=type(error).__name__
 finally:
  try:env.cleanup()
  except Exception as error:r.update(status='CLEANUP_FAILED',cleanup_failure_class=type(error).__name__)
  r['steps']=env.steps;env.guard.persist(env.out/'RESULT.json',(json.dumps(r,indent=2)+'\n').encode())
 print(json.dumps({'status':r['status'],'ready':False}));return r['status']!='R1_S2_ACTUAL_OPERATOR_TESTS_COMPLETE_NOT_TLS_ADMISSION'

def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binary','signing-python','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--operator-only',action='store_true');p.add_argument('--cases',nargs='*');a=p.parse_args()
 if a.operator_only:return operator(a)
 repo=a.repo.resolve();base=Path(__file__).resolve().parents[5]
 for path in (R1/'qualification/r1_suite.py',R1/'qualification/r1_native_environment.py',R1/'fixtures/r1_cases.json'):
  assert(base/path).read_bytes()==(repo/path).read_bytes(),'R1_DRIVER_SOURCE_MISMATCH'
 cases=json.loads((repo/R1/'fixtures/r1_cases.json').read_bytes())
 if a.cases:cases=[c for c in cases if c['id']in a.cases];assert len(cases)==len(a.cases)
 sys.path.insert(0,str(repo/OLD/'qualification'));spec=importlib.util.spec_from_file_location('r1_exact_environment',repo/OLD/'qualification/environment.py');module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
 env=module.Environment(a.output);records=[];result={'status':'PARTIAL','source':git(repo,'rev-parse','HEAD'),'tree':git(repo,'rev-parse','HEAD^{tree}'),'qualification':False,'ready':False,'cases':records,'native_binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest()};active=None
 binary=env.private/'native-snapshot';shutil.copyfile(a.binary,binary)
 try:
  clock=datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ');skeleton=env.private/'skeleton';material=env.private/'material.json'
  env.run('signed-skeleton',[str(a.signing_python),str(repo/'docs/development/DEV-05/fixtures/generate.py'),'--utc',clock,'--output',str(skeleton)],publish=False)
  env.run('signed-fixture',[str(a.signing_python),str(repo/OLD/'fixtures/release.py'),'--skeleton',str(skeleton/'material.json'),'--phase0',str(repo/'migrations/phase0.sql'),'--output',str(material)])
  all_material=json.loads(material.read_bytes());v=all_material['normal']['variants']['initial'];manifest=json.loads(bytes.fromhex(v['files']['release.json']));phase=(repo/'migrations/phase0.sql').read_bytes();phase_sha=hashlib.sha256(phase).hexdigest();step=hashlib.sha256(bytes.fromhex(v['files']['migrations/1_synthetic.sql'])).hexdigest();deployment=v['context_template']['deployment_id'];lockkey=key(deployment)
  bindings={'phase0_sha256':phase_sha,'step1_sha256':step,'release_id':manifest['release_id'],'deployment_id':deployment,'normative_lock_key':lockkey};env.guard.persist(env.out/'SIGNED_PUBLIC_BINDINGS.json',(json.dumps(bindings,indent=2)+'\n').encode())
  env.start();image=env.run('tools-image',['docker','image','inspect','genezis-dev05-s5-tools:bookworm','--format','{{.Id}}']).decode().strip();result['tools_image_id']=image
  password=os.urandom(32).hex();env.guard.register(password);env.sql('migration-role',"CREATE ROLE r1_fixture_migrator LOGIN PASSWORD '"+password+"' NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE NOREPLICATION;")
  tools=env.private/'tools';tools.mkdir();tools.chmod(0o755)
  for source,name in [(binary,'native-tests'),(material,'material.json'),(repo/R1/'qualification/r1_native_environment.py','r1_native_environment.py'),(repo/OLD/'qualification/native_environment.py','native_environment.py'),(repo/'docs/development/DEV-05/evidence/custody.py','custody.py'),(repo/'docs/development/DEV-06/fixtures/synthetic.json','synthetic.json'),(env.private/'ca.pem','ca.pem'),(env.private/'wrong-ca.pem','wrong-ca.pem')]:shutil.copyfile(source,tools/name);(tools/name).chmod(0o755 if name=='native-tests'else 0o644)
  secrets={'database':'postgresql://fixture_actor:'+env.password+'@dev07-s1-db:5432/synthetic','migration_database':'postgresql://r1_fixture_migrator:'+password+'@dev07-s1-db:5432/synthetic'}
  for value in secrets.values():env.guard.register(value)
  (tools/'private-inputs.json').write_text(json.dumps(secrets));(tools/'r1-public.json').write_text(json.dumps(bindings));libs=tools/'runtime-libs';libs.mkdir();libs.chmod(0o755)
  for n in ('ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1'):shutil.copyfile(Path('/lib/x86_64-linux-gnu')/n,libs/n);(libs/n).chmod(0o755)
  mounts=['--mount','type=bind,src='+str(tools)+',dst=/tools,readonly']
  for k,target in MOUNTS.items():mounts+=['--mount','type=volume,src='+env.volume('r1-'+k)+',dst='+target]
  readonly=[s+',readonly'if s.startswith('type=volume,')and'dst=/evidence'not in s else s for s in mounts]
  for case in cases:
   id=case['id'];active=id;start=len(env.steps);stages=[];kind=case['kind'];case_dir=env.out/'cases'/id;case_dir.mkdir(parents=True)
   case=dict(case,release_variant='normal');(tools/'spec.json').write_text(json.dumps(case))
   env.sql(id+'-reset','DROP SCHEMA public CASCADE;CREATE SCHEMA public AUTHORIZATION pg_database_owner;REVOKE CREATE ON SCHEMA public FROM PUBLIC;GRANT USAGE ON SCHEMA public TO fixture_actor,r1_fixture_migrator;GRANT CREATE ON SCHEMA public TO r1_fixture_migrator;REVOKE CREATE ON SCHEMA public FROM fixture_actor;')
   populated=kind not in ('blank','unknown-nonempty')
   if populated:
    env.sql(id+'-phase0',phase);env.sql(id+'-marker',"INSERT INTO bootstrap_metadata VALUES('"+deployment+"','"+phase_sha+"','PHASE0_READY',1,clock_timestamp());")
    env.sql(id+'-grants','GRANT SELECT ON ALL TABLES IN SCHEMA public TO fixture_actor,r1_fixture_migrator;GRANT INSERT,UPDATE ON schema_migrations TO r1_fixture_migrator;')
   env.run(id+'-provision',['docker','run','--rm','--network','none','--user','0:0',*mounts,image,'python3','/tools/r1_native_environment.py','provision'])
   def native(stage):
    (tools/'r1-stage.json').write_text(json.dumps({'stage':stage}));name=env.run_id+'-'+id.lower()+'-'+stage;env.containers.append(name)
    try:env.run(id+'-'+stage,['docker','run','--name',name,'--network',env.network,'--read-only','--cap-drop','ALL','--cap-add','DAC_OVERRIDE','--user','0:0',*readonly,image,'python3','/tools/r1_native_environment.py','execute','--stage',stage],timeout=110)
    finally:
     with tempfile.TemporaryDirectory(prefix='r1-private-copy-')as copied:
      for stream in ('stdout','stderr','syscalls'):
       filename=stage+'.'+stream+'.txt';r=subprocess.run(['docker','cp',name+':/evidence/'+filename,str(Path(copied)/filename)],capture_output=True)
       if r.returncode==0:env.guard.persist(case_dir/filename,(Path(copied)/filename).read_bytes())
    env.run(id+'-'+stage+'-remove',['docker','rm',name]);env.containers.remove(name);stages.append(stage)
   identity=env.sql(id+'-identity-before',"SELECT current_database(),oid FROM pg_database WHERE datname=current_database();")
   if populated:
    assert env.sql(id+'-blank-ledger','SELECT count(*) FROM schema_migrations;').strip()==b'0'
    native('baseline');native('migration')
    proof=env.sql(id+'-actual-commit',"SELECT count(*) FROM pg_tables WHERE schemaname='public';SELECT version,checksum,release_id,status,finished_at IS NOT NULL FROM schema_migrations;").decode().splitlines();assert proof==['9','1|'+step+'|'+manifest['release_id']+'|APPLIED|t']
    env.sql(id+'-runtime-select','GRANT SELECT ON dev07_fixture_first TO fixture_actor;')
   mutations={'unknown':'CREATE TABLE public.r1_unknown(id bigint);','missing':'DROP TABLE public.dev07_fixture_first;','type':'ALTER TABLE public.dev07_fixture_first ALTER COLUMN id TYPE text;','primary-key':'ALTER TABLE public.dev07_fixture_first DROP CONSTRAINT dev07_fixture_first_pkey;','missing-column':'ALTER TABLE public.dev07_fixture_first DROP COLUMN id CASCADE;','future':bytes.fromhex(v['files']['migrations/2_synthetic.sql']).decode()+'GRANT SELECT ON dev07_fixture_second TO fixture_actor;','checksum':"UPDATE schema_migrations SET checksum=repeat('b',64);",'sequence':'UPDATE schema_migrations SET version=2;','unknown-nonempty':'CREATE TABLE public.r1_unknown(id bigint);','phase0':'ALTER TABLE bootstrap_metadata DROP COLUMN version CASCADE;','deployment':"UPDATE bootstrap_metadata SET deployment_id='wrong-deployment';",'phase0-checksum':"UPDATE bootstrap_metadata SET phase0_checksum=repeat('c',64);",'privilege':'GRANT CREATE ON SCHEMA public TO fixture_actor;','stale':"UPDATE schema_migrations SET status='IN_PROGRESS',finished_at=NULL,started_at=clock_timestamp()-interval '1 day';"}
   if kind in mutations:env.sql(id+'-mutation',mutations[kind])
   if kind=='incompatible':
    case['release_variant']='incompatible';(tools/'spec.json').write_text(json.dumps(case));env.run(id+'-incompatible-provision',['docker','run','--rm','--network','none','--user','0:0',*mounts,image,'python3','/tools/r1_native_environment.py','provision'])
   facts=FACTS+("SELECT row_to_json(t) FROM schema_migrations t ORDER BY version;"if populated else'')
   if populated and kind!='phase0':facts+="SELECT row_to_json(t) FROM bootstrap_metadata t;"
   before=env.sql(id+'-before-readonly',facts)
   def poll(label,query,predicate,attempts=100):
    rows=[];poll_start=time.monotonic();poll_deadline=poll_start+10
    for _ in range(attempts):
     assert time.monotonic()<poll_deadline,'R1_OBSERVATION_DEADLINE:'+label
     r=subprocess.run(['docker','exec','-i',env.pg,'psql','-X','--no-psqlrc','-v','ON_ERROR_STOP=1','-U','postgres','-d','synthetic','-At'],input=query.encode(),capture_output=True,timeout=10);env.guard.inspect(r.stdout);env.guard.inspect(r.stderr);assert r.returncode==0;rows.append({'observed_at_UTC':datetime.now(timezone.utc).isoformat(),'elapsed_seconds':round(time.monotonic()-poll_start,6),'actual_exit':r.returncode,'stdout':r.stdout.decode(),'stderr':r.stderr.decode()})
     if predicate(r.stdout):break
     time.sleep(.05)
    else:raise AssertionError('R1_ACTUAL_POLL_TIMEOUT:'+label)
    env.guard.persist(case_dir/(label+'.json'),(json.dumps(rows,indent=2)+'\n').encode());return rows[-1]['stdout']
   if kind in ('live-lock','cancel','deadline'):
    hold="SELECT pg_advisory_xact_lock("+str(lockkey)+");"if kind=='live-lock'else'LOCK TABLE public.bootstrap_metadata IN ACCESS EXCLUSIVE MODE;'
    seconds=8 if kind=='live-lock'else 12 if kind=='cancel'else 36
    with ThreadPoolExecutor(max_workers=2)as pool:
     held=pool.submit(env.sql,id+'-holder','BEGIN;'+hold+'SELECT pg_sleep('+str(seconds)+');ROLLBACK;')
     if kind=='live-lock':query="SELECT EXISTS(SELECT 1 FROM pg_locks WHERE locktype='advisory' AND classid::bigint="+str((lockkey&((1<<64)-1))>>32)+" AND objid::bigint="+str(lockkey&0xffffffff)+" AND mode='ExclusiveLock' AND granted);"
     else:query="SELECT EXISTS(SELECT 1 FROM pg_locks WHERE relation='public.bootstrap_metadata'::regclass AND mode='AccessExclusiveLock' AND granted);"
     poll('holder-observed',query,lambda raw:raw.strip()==b't')
     running=pool.submit(native,'cancel'if kind=='cancel'else'startup')
     if kind!='live-lock':poll('scope-fence-and-block-observed',"SELECT EXISTS(SELECT 1 FROM pg_locks l JOIN pg_stat_activity a ON a.pid=l.pid WHERE a.usename='fixture_actor' AND l.locktype='advisory' AND l.mode='ShareLock' AND l.granted AND a.wait_event_type='Lock');",lambda raw:raw.strip()==b't')
     running.result()
     poll('backend-and-fence-released',"SELECT count(*) FROM pg_stat_activity WHERE usename='fixture_actor' AND datname='synthetic';SELECT count(*) FROM pg_locks l JOIN pg_stat_activity a ON a.pid=l.pid WHERE a.usename='fixture_actor' AND l.locktype='advisory';",lambda raw:raw.splitlines()==[b'0',b'0'])
     env.guard.persist(case_dir/'cleanup-order.json',(json.dumps({'holder_completed_when_backend_absence_observed':held.done(),'backend_absence_observed':True,'release_semantics':'server eventual disconnect observation; not synchronous on future cancellation'},indent=2)+'\n').encode())
     held.result()
    if kind=='live-lock':
     # After actual release, same state must again prove prerequisites; this is a distinct raw invocation.
     case['expected_blocker']='DatabaseAuthorityUnavailable';case['expected_prerequisites']=True;(tools/'spec.json').write_text(json.dumps(case));native('after-release')
   else:native('startup')
   after=env.sql(id+'-after-readonly',facts);assert after==before,'R1_STARTUP_WROTE_STATE';assert env.sql(id+'-identity-after',"SELECT current_database(),oid FROM pg_database WHERE datname=current_database();")==identity
   records.append({'id':id,'requirement':case['requirement'],'kind':kind,'actual':'PASS','source':result['source'],'tree':result['tree'],'stages':stages,'actual_executor_commit':populated,'read_only_facts_unchanged':True,'same_database':True,'step_start':start,'step_end':len(env.steps),'evidence':'cases/'+id})
  result['status']='R1_TARGETED_ACTUAL_ACCEPTANCE_COMPLETE_NOT_QUALIFICATION'
 except Exception as error:result.update(failure_class=type(error).__name__,failed_case=active)
 finally:
  try:env.cleanup()
  except Exception as error:result.update(status='CLEANUP_FAILED',cleanup_failure_class=type(error).__name__)
  result['uncompleted']=[c['id']for c in cases if c['id']not in {r['id']for r in records}];result['steps']=env.steps;env.guard.persist(env.out/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode())
 print(json.dumps({'status':result['status'],'passed_cases':len(records),'failure_class':result.get('failure_class'),'failed_case':result.get('failed_case')}));return result['status']!='R1_TARGETED_ACTUAL_ACCEPTANCE_COMPLETE_NOT_QUALIFICATION'
if __name__=='__main__':raise SystemExit(main())
