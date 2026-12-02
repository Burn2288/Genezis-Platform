"""Finite real DB targeted suite; final qualification requires separate frozen wrapper."""
import argparse,hashlib,json,os,shutil,subprocess,sys,tempfile,time
from datetime import datetime,timezone
from pathlib import Path
from environment import Environment,IMAGE
MOUNTS={'release':'/opt/genezis/release','context':'/etc/genezis/release-verifier','registry':'/etc/genezis/release-trust','trusted':'/opt/genezis/trusted','input':'/inputs','secrets':'/run/dev07/secrets','evidence':'/evidence'}
ROLLBACK_FACTS="SELECT c.oid,c.relname,c.relkind,pg_get_userbyid(c.relowner) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' ORDER BY c.relname;SELECT a.attrelid::regclass,a.attname,format_type(a.atttypid,a.atttypmod),a.attnotnull FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND a.attnum>0 AND NOT a.attisdropped ORDER BY c.relname,a.attnum;SELECT conrelid::regclass,conname,pg_get_constraintdef(oid) FROM pg_constraint WHERE connamespace='public'::regnamespace ORDER BY conname;SELECT row_to_json(t) FROM schema_migrations t ORDER BY version;"
TOOLS_IMAGE='genezis-dev05-s5-tools:bookworm'
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for name in ('repo','binary','signing-python','output'):p.add_argument('--'+name,type=Path,required=True)
 p.add_argument('--core-binary',type=Path);p.add_argument('--s1-binary',type=Path);p.add_argument('--cases',nargs='*');a=p.parse_args();repo=a.repo.resolve();base=repo/'docs/development/DEV-07';cases=json.loads((base/'fixtures/cases.json').read_bytes())
 if a.cases:cases=[row for row in cases if row['id']in a.cases];assert len(cases)==len(a.cases)
 for name in ('suite.py','environment.py','privacy.py'):
  assert (Path(__file__).resolve().parent/name).read_bytes()==(base/'qualification'/name).read_bytes(),'TARGETED_DRIVER_DIFFERS_FROM_RECORDED_SOURCE'
 env=Environment(a.output);records=[];active=None;result={'status':'PARTIAL','scope':'targeted real DB semantics, not full regression','cases':records,'ready':False,'full_qualification':False,'native_binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest(),'source_tree':subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD^{tree}']).decode().strip(),'source_checkout':subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD']).decode().strip()}
 snapshot=env.private/'native-snapshot';shutil.copyfile(a.binary,snapshot);assert hashlib.sha256(snapshot.read_bytes()).hexdigest()==result['native_binary_sha256'];a.binary=snapshot
 if a.s1_binary:
  lib_snapshot=env.private/'lib-snapshot';shutil.copyfile(a.s1_binary,lib_snapshot);a.s1_binary=lib_snapshot
 if a.core_binary:
  core_snapshot=env.private/'core-snapshot';shutil.copyfile(a.core_binary,core_snapshot);a.core_binary=core_snapshot
 phase0=(repo/'migrations/phase0.sql').read_bytes();phase_sha=hashlib.sha256(phase0).hexdigest()
 material=env.private/'material.json';skeleton=env.private/'skeleton'
 try:
  clock=datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
  env.run('signed-skeleton',[str(a.signing_python),str(repo/'docs/development/DEV-05/fixtures/generate.py'),'--utc',clock,'--output',str(skeleton)],publish=False)
  env.run('signed-fixture',[str(a.signing_python),str(base/'fixtures/release.py'),'--skeleton',str(skeleton/'material.json'),'--phase0',str(repo/'migrations/phase0.sql'),'--output',str(material)])
  # Separate environments are required for negative server TLS modes.
  server_tls=not any(row['kind']=='no_tls'for row in cases);server_expired=any(row['kind']=='expired'for row in cases)
  assert not(any(row['kind']in ('no_tls','expired')for row in cases)and len(cases)>1),'negative server mode must run in own disposable scope'
  env.start(tls=server_tls,expired=server_expired)
  tools_image=env.run('tools-image',['docker','image','inspect',TOOLS_IMAGE,'--format','{{.Id}}']).decode().strip();assert tools_image.startswith('sha256:');result['tools_image_id']=tools_image
  for spec in cases:
   case_start=len(env.steps);spec=dict(spec,phase0=phase_sha);active=spec['id']
   seed(env,phase0,material,spec)
   if spec['kind'].startswith('operator_'):
    operator(env,phase0,spec);records.append({'id':spec['id'],'group':spec['group'],'actual':'PASS','implementation':'explicit isolated DDL/constraint operator; not product installation','source':result['source_checkout'],'step_start':case_start,'step_end':len(env.steps)});continue
   rollback_before=None
   if spec['id']=='M-rollback':
    rollback_before=env.sql('M-rollback-before-catalog-ledger',ROLLBACK_FACTS)
    signed=json.loads(material.read_bytes())['rollback']['variants']['initial']
    public={name:hashlib.sha256(bytes.fromhex(signed[name])).hexdigest()for name in ('authorization_hex','plan_hex')}
    public.update(step1_sha256=hashlib.sha256(bytes.fromhex(signed['files']['migrations/1_synthetic.sql'])).hexdigest(),manifest_sha256=hashlib.sha256(bytes.fromhex(signed['files']['release.json'])).hexdigest(),baseline='cc43428ff1c55999766e86fcdd38be54cc31920c',mapping='distinct supported first/second; preexisting second makes PostgreSQL error; SqlFailed unchanged')
    env.guard.persist(env.out/'M-rollback-signed-bindings.json',(json.dumps(public,indent=2)+'\n').encode())
   before=None
   if spec['kind'].startswith(('startup','cli'))or spec['kind']=='production_denial':before=env.sql(spec['id']+'-before-readonly',"SELECT count(*) FROM pg_tables WHERE schemaname='public';SELECT count(*) FROM pg_class WHERE relname='schema_migrations' AND relnamespace='public'::regnamespace;")
   one=env.out/'cases'/spec['id'];one.mkdir(parents=True)
   tools=env.private/('tools-'+spec['id']);tools.mkdir();tools.chmod(0o755)
   for source,name in [((a.core_binary if spec['kind'].startswith('cli')else a.s1_binary if spec['kind']=='s1_native'else a.binary),'native-tests'),(material,'material.json'),(base/'qualification/native_environment.py','native_environment.py'),(repo/'docs/development/DEV-05/evidence/custody.py','custody.py'),(repo/'docs/development/DEV-06/fixtures/synthetic.json','synthetic.json'),(env.private/'ca.pem','ca.pem'),(env.private/'wrong-ca.pem','wrong-ca.pem')]:shutil.copyfile(source,tools/name);(tools/name).chmod(0o755 if name=='native-tests'else 0o644)
   (tools/'spec.json').write_text(json.dumps(spec));(tools/'spec.json').chmod(0o644)
   good='postgresql://fixture_actor:'+env.password+'@dev07-s1-db:5432/synthetic';bad='postgresql://fixture_actor:'+os.urandom(24).hex()+'@dev07-s1-db:5432/synthetic'
   secrets={'database':good.replace(':5432/',':1/')if spec['kind']=='startup_dbdown'else good,'bad_database':bad,'wrong_name_database':good.replace('dev07-s1-db','wrong-name'),'unavailable_database':good.replace(':5432/',':1/'),'query_database':good+'?sslmode=disable'}
   for value in secrets.values():env.guard.register(value)
   (tools/'private-inputs.json').write_text(json.dumps(secrets));(tools/'private-inputs.json').chmod(0o644)
   libs=tools/'runtime-libs';libs.mkdir();libs.chmod(0o755)
   for name in ('ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1'):shutil.copyfile(Path('/lib/x86_64-linux-gnu')/name,libs/name);(libs/name).chmod(0o755)
   mount=['--mount','type=bind,src='+str(tools)+',dst=/tools,readonly'];owned=[]
   for key,target in MOUNTS.items():
    volume=env.volume(spec['id']+'-'+key);owned.append(volume);mount+=['--mount','type=volume,src='+volume+',dst='+target]
   mount+=['--mount','type=volume,src='+owned[list(MOUNTS).index('secrets')]+',dst=/run/dev07-s1-secrets']
   env.run(spec['id']+'-provision',['docker','run','--rm','--network','none','--user','0:0',*mount,tools_image,'python3','/tools/native_environment.py','provision'])
   readonly=[s+',readonly'if s.startswith('type=volume,')and'dst=/evidence'not in s else s for s in mount]
   name=env.run_id+'-'+spec['id'].lower();env.containers.append(name)
   try:
    output=env.run(spec['id']+'-execute',['docker','run','--name',name,'--network',env.network,'--read-only','--cap-drop','ALL','--cap-add','DAC_OVERRIDE','--user','0:0',*readonly,tools_image,'python3','/tools/native_environment.py','execute'],timeout=110)
   finally:
    # Copy into private memory before guard/persist; never publish other files.
    with tempfile.TemporaryDirectory(prefix='dev07-private-copy-')as copied:
     for filename in ('stdout.txt','stderr.txt','syscalls.txt'):
      r=subprocess.run(['docker','cp',name+':/evidence/'+filename,str(Path(copied)/filename)],capture_output=True)
      if r.returncode==0:env.guard.persist(one/filename,(Path(copied)/filename).read_bytes())
   if before is not None:assert env.sql(spec['id']+'-after-readonly',"SELECT count(*) FROM pg_tables WHERE schemaname='public';SELECT count(*) FROM pg_class WHERE relname='schema_migrations' AND relnamespace='public'::regnamespace;")==before,'IMPLICIT_SCHEMA_WRITE'
   observation=json.loads(output);assert observation['status']=='REAL_POSTGRES_NATIVE_CASE_PASS'and observation['ready']is False
   if spec['id']=='M-commit':assert env.sql('atomic-commit-proof',"SELECT count(*) FROM schema_migrations WHERE version=1 AND status='APPLIED'; SELECT to_regclass('public.dev07_fixture_first') IS NOT NULL;").splitlines()==[b'1',b't']
   if spec['id']=='M-resume':assert env.sql('atomic-resume-proof',"SELECT count(*) FROM schema_migrations WHERE status='APPLIED';SELECT to_regclass('public.dev07_fixture_first') IS NULL;SELECT to_regclass('public.dev07_fixture_second') IS NOT NULL;").splitlines()==[b'2',b't',b't']
   if spec['id']=='M-wrong-prefix':assert env.sql('suffix-prefix-denial-proof',"SELECT count(*) FROM schema_migrations;SELECT to_regclass('public.dev07_fixture_second') IS NULL;").splitlines()==[b'0',b't']
   if spec['id']=='M-rollback':assert env.sql('atomic-rollback-proof',"SELECT count(*) FROM schema_migrations; SELECT to_regclass('public.dev07_fixture_first') IS NULL;").splitlines()==[b'0',b't']
   if spec['id']=='M-rollback':
    assert env.sql('M-rollback-after-catalog-ledger',ROLLBACK_FACTS)==rollback_before,'ROLLBACK_CHANGED_CATALOG_OR_LEDGER'
    assert env.sql('M-rollback-second-preserved',"SELECT to_regclass('public.dev07_fixture_second') IS NOT NULL;").strip()==b't'
    env.run('M-rollback-postgresql-error-log',['docker','logs',env.pg])
    error_log=b''.join((env.out/'logs'/('M-rollback-postgresql-error-log.'+stream+'.txt')).read_bytes()for stream in ('stdout','stderr'))
    assert b'relation \"dev07_fixture_second\" already exists'in error_log,'EXPECTED_REAL_POSTGRESQL_RELATION_ERROR'
   env.run(spec['id']+'-remove',['docker','rm',name]);env.containers.remove(name)
   for volume in owned:env.run(spec['id']+'-volume-remove-'+str(owned.index(volume)),['docker','volume','rm',volume]);env.volumes.remove(volume)
   records.append({'id':spec['id'],'group':spec['group'],'actual':'PASS','implementation':'actual S1/S2/S3/S4 production API or debug-only same signed executor','source':result['source_checkout'],'step_start':case_start,'step_end':len(env.steps),'evidence':'cases/'+spec['id']})
  result['status']='TARGETED_REAL_POSTGRES_CASES_COMPLETE_NOT_FULL_QUALIFICATION'
 except Exception as error:result['failure_class']=type(error).__name__
 finally:
  try:env.cleanup()
  except Exception as error:result.update(status='CLEANUP_FAILED',cleanup_failure=type(error).__name__)
  passed={row['id']for row in records};result['uncompleted_cases']=[{'id':spec['id'],'actual':'FAILED'if spec['id']==active else'NOT_RUN','actual_exit':None,'reason':'see guarded step exits or environment failure'}for spec in cases if spec['id']not in passed]
  result['privacy_blocked']=result.get('failure_class')=='PrivateOutputBlocked'
  result['steps']=env.steps;env.guard.persist(env.out/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode())
 print(json.dumps({'status':result['status'],'passed_cases':len(records),'full_qualification':False}))
 return result['status']!='TARGETED_REAL_POSTGRES_CASES_COMPLETE_NOT_FULL_QUALIFICATION'
def seed(env,phase0,material,spec):
 env.sql(spec['id']+'-reset','DROP SCHEMA public CASCADE;CREATE SCHEMA public AUTHORIZATION pg_database_owner;REVOKE CREATE ON SCHEMA public FROM PUBLIC;ALTER ROLE fixture_actor NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE NOREPLICATION;REVOKE pg_read_all_data FROM fixture_actor;GRANT USAGE ON SCHEMA public TO fixture_actor;')
 if spec['seed']!='blank':
  env.sql(spec['id']+'-phase0',phase0)
  env.sql(spec['id']+'-marker',"INSERT INTO bootstrap_metadata VALUES('S5-dev05-synthetic','"+spec['phase0']+"','PHASE0_READY',1,clock_timestamp());")
  v=json.loads(material.read_bytes())[spec['release_variant']]['variants']['initial'];manifest=json.loads(bytes.fromhex(v['files']['release.json']));steps={int(Path(row['path']).name.split('_')[0]):row['sha256']for row in manifest['files']if row['path'].startswith('migrations/')and row['path']!='migrations/phase0.sql'}
  def row(version,checksum=None,status='APPLIED',finish=True):
   return "INSERT INTO schema_migrations VALUES("+str(version)+",'"+(checksum or steps.get(version,'a'*64))+"','S5-dev05-release',clock_timestamp()-interval '"+str(12-2*version)+" seconds',"+("clock_timestamp()-interval '"+str(11-2*version)+" seconds'"if finish else'NULL')+",'"+status+"');"
  seed=spec['seed'];sql=''
  if spec['id']in ('O-compatible','P-no-implicit','O-incompatible'):
   env.sql(spec['id']+'-physical-prefix',bytes.fromhex(v['files']['migrations/1_synthetic.sql']))
  if seed in ('one','two','unknown','drift','infinity','badfinish'):sql+=row(1,'b'*64 if seed=='drift'else None)
  if seed in ('two','unknown'):sql+=row(2)
  if seed=='unknown':sql+=row(3)
  if seed=='gap':sql+=row(2)
  if seed=='duplicate':sql+='ALTER TABLE schema_migrations DROP CONSTRAINT schema_migrations_pkey;'+row(1)+row(1)
  if seed in ('inprogress','badfinish'):sql+=row(1 if seed=='inprogress'else 2,status='IN_PROGRESS',finish=seed=='badfinish')
  if seed=='infinity':sql+="UPDATE schema_migrations SET started_at='infinity';"
  if sql:env.sql(spec['id']+'-ledger',sql)
 if spec['id']=='M-rollback':env.sql('M-rollback-preexisting-second',"CREATE TABLE public.dev07_fixture_second (id bigint);")
 env.sql(spec['id']+'-grants','GRANT SELECT ON ALL TABLES IN SCHEMA public TO fixture_actor;')
 mutation=spec.get('role_mutation','')
 command={'schema_create':'GRANT CREATE ON SCHEMA public TO fixture_actor;GRANT INSERT,UPDATE ON schema_migrations TO fixture_actor;'if spec['seed']!='blank'else'GRANT CREATE ON SCHEMA public TO fixture_actor;','superuser':'ALTER ROLE fixture_actor SUPERUSER;','bypassrls':'ALTER ROLE fixture_actor BYPASSRLS;','createrole':'ALTER ROLE fixture_actor CREATEROLE;','membership':'GRANT pg_read_all_data TO fixture_actor;','public_create':'GRANT CREATE ON SCHEMA public TO PUBLIC;','createdb':'ALTER ROLE fixture_actor CREATEDB;'}.get(mutation)
 if command:env.sql(spec['id']+'-role',command)
def operator(env,phase0,spec):
 kind=spec['kind'];id=spec['id']
 if kind=='operator_inventory':
  data=env.sql(id+'-catalog',"SELECT tablename FROM pg_tables WHERE schemaname='public' ORDER BY tablename;")
  assert set(data.decode().splitlines())=={'schema_migrations','bootstrap_metadata','installation_permit_consumption','config_revision','active_config','process_config_application','config_audit','crypto_key_generation'}
  env.sql(id+'-constraints',"SELECT c.relname,t.contype,pg_get_constraintdef(t.oid) FROM pg_constraint t JOIN pg_class c ON c.oid=t.conrelid JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' ORDER BY c.relname,t.contype;")
 elif kind=='operator_namespace':
  from concurrent.futures import ThreadPoolExecutor
  def key(deployment):
   h=hashlib.sha256(b'genezis.advisory.v1\0')
   for value in (deployment.encode(),b'schema-migration-v1'):h.update(len(value).to_bytes(8,'big'));h.update(value)
   return int.from_bytes(h.digest()[:8],'big',signed=True)
  first=key('S5-dev05-synthetic');other=key('S5-dev05-synthetic-other');assert first!=other
  attempts=[]
  with ThreadPoolExecutor(max_workers=1)as pool:
   held=pool.submit(env.sql,id+'-hold',f'SELECT pg_advisory_lock({first});SELECT pg_sleep(4);')
   for _ in range(30):
    argv=['docker','exec','-i',env.pg,'psql','-X','--no-psqlrc','-v','ON_ERROR_STOP=1','-U','postgres','-d','synthetic','-At']
    query=f"SELECT EXISTS(SELECT 1 FROM pg_locks WHERE locktype='advisory' AND classid::bigint={(first&((1<<64)-1))>>32} AND objid::bigint={first&0xffffffff} AND granted);"
    probe=subprocess.run(argv,input=query.encode(),capture_output=True,timeout=10)
    env.guard.inspect(probe.stdout);env.guard.inspect(probe.stderr);assert probe.returncode==0
    attempts.append({'argv':argv,'actual_exit':probe.returncode,'stdout':probe.stdout.decode(),'stderr':probe.stderr.decode()})
    if probe.stdout.strip()==b't':break
    time.sleep(.05)
   else:raise AssertionError('REAL_LOCK_HOLDER_NOT_OBSERVED')
   assert env.sql(id+'-two-sessions',f'SELECT pg_try_advisory_lock({other});SELECT pg_try_advisory_lock({first});').splitlines()==[b't',b'f']
   held.result()
  env.guard.persist(env.out/(id+'-poll.json'),(json.dumps(attempts,indent=2)+'\n').encode())
 elif kind=='operator_pk':env.sql(id+'-reject',"INSERT INTO bootstrap_metadata SELECT * FROM bootstrap_metadata;",expected=(3,))
 elif kind=='operator_fk':env.sql(id+'-reject',"INSERT INTO active_config VALUES('unknown',1,1);",expected=(3,))
 elif kind=='operator_unique':
  env.sql(id+'-insert',"INSERT INTO crypto_key_generation VALUES('first','scope','WRAP_ONLY',1,'KEY_WRAP','file:///ref?version=1','ACTIVE',clock_timestamp());")
  env.sql(id+'-reject',"INSERT INTO crypto_key_generation VALUES('second','scope','WRAP_ONLY',1,'KEY_WRAP','file:///ref?version=1','ACTIVE',clock_timestamp());",expected=(3,))
 elif kind=='operator_check':env.sql(id+'-reject',"INSERT INTO schema_migrations VALUES(0,repeat('a',64),'fixture',clock_timestamp(),NULL,'BAD');",expected=(3,))
 elif kind=='operator_rollback':
  env.sql(id+'-drop','DROP SCHEMA public CASCADE;CREATE SCHEMA public;')
  env.sql(id+'-failed-tx',b'BEGIN;'+phase0+b'INSERT INTO schema_migrations VALUES(0,repeat(\'a\',64),\'fixture\',clock_timestamp(),NULL,\'BAD\');COMMIT;',expected=(3,))
  assert env.sql(id+'-proof',"SELECT count(*) FROM pg_tables WHERE schemaname='public';").strip()==b'0'
 else:raise AssertionError('unrecognized operator case')
 if kind in ('operator_pk','operator_fk','operator_unique','operator_check','operator_rollback'):
  suffix='failed-tx'if kind=='operator_rollback'else'reject'
  expected={'operator_pk':b'23505','operator_unique':b'23505','operator_fk':b'23503','operator_check':b'23514','operator_rollback':b'23514'}[kind]
  assert expected in(env.out/'logs'/(id+'-'+suffix+'.stderr.txt')).read_bytes(),'WRONG_CONSTRAINT_SQLSTATE'
if __name__=='__main__':raise SystemExit(main())
