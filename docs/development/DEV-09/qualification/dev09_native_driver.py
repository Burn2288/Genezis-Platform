"""Finite actual S1-S4 fixture invocation, independently observed PG16.8, no full regression."""
import argparse,hashlib,json,os,shutil,subprocess,sys,tempfile,time
from pathlib import Path
from datetime import datetime,timezone
sys.dont_write_bytecode=True
from dev09_native_facts import cases,validate_case
from dev08_observer import snapshot_sql,decode,TABLES
D=Path('docs/development/DEV-08');NEW=Path('docs/development/DEV-09')
def main(repo,binary,out,subset=None):
 sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'));from environment import Environment
 specs=cases(repo)
 if subset is not None:assert len(subset)==len(set(subset))and set(subset)<=set(c['id']for c in specs);specs=[c for c in specs if c['id']in subset]
 assert specs;rows=[];result={'status':'PARTIAL','source':subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD']).decode().strip(),'tree':subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD^{tree}']).decode().strip(),'cases':rows,'subset':subset,'qualification':False,'ready':False,'driver_profile_version':4,'native_binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest()};active=None
 # Bind every consumed helper/input to this actual source, including driver invoked from another checkout.
 for path in [NEW/'qualification/dev09_native_driver.py',NEW/'qualification/dev09_native_environment.py',NEW/'qualification/dev09_native_facts.py',NEW/'qualification/dev09_confirmed_fault.py',NEW/'fixtures/native_cases.json',D/'qualification/dev08_observer.py',D/'fixtures/schema.sql']:
  assert (repo/path).read_bytes()==subprocess.check_output(['git','-C',str(repo),'show',result['source']+':'+path.as_posix()])
 env=Environment(out)
 env.guard.register('DEV08_PRIVATE_CANARY');env.guard.register('DEV09_PRIVATE_CANARY')
 try:
  env.start();env.sql('dev08-client-check',"ALTER SYSTEM SET client_connection_check_interval='100ms';SELECT pg_reload_conf();SHOW client_connection_check_interval;");env.sql('dev08-schema',(repo/D/'fixtures/schema.sql').read_bytes());env.sql('dev08-runtime-grants','REVOKE CREATE ON SCHEMA public FROM PUBLIC;GRANT USAGE ON SCHEMA public TO fixture_actor;'+''.join('GRANT '+('SELECT,INSERT,UPDATE'if t in ('record','idempotency_record')else'SELECT,INSERT'if t in ('mutation_receipt','audit_event','event')else'SELECT')+' ON public.dev08_fixture_'+t+' TO fixture_actor;'for t in TABLES)+'GRANT UPDATE(version) ON public.dev08_fixture_authority TO fixture_actor;')
  assert env.sql('dev08-role-boundary',"SELECT rolsuper,rolcreatedb,rolcreaterole,rolreplication,rolbypassrls FROM pg_roles WHERE rolname='fixture_actor';SELECT has_schema_privilege('fixture_actor','public','CREATE'),has_column_privilege('fixture_actor','public.dev08_fixture_authority','allowed','UPDATE'),has_column_privilege('fixture_actor','public.dev08_fixture_authority','epoch','UPDATE'),has_column_privilege('fixture_actor','public.dev08_fixture_authority','version','UPDATE'),has_column_privilege('fixture_actor','public.dev08_fixture_audit_event','safe_metadata','UPDATE');").decode().splitlines()==['f|f|f|f|f','f|f|f|t|f']
  tools=env.private/'tools';tools.mkdir();tools.chmod(0o755)
  for source,name in [(binary,'native-tests'),(repo/NEW/'qualification/dev09_native_environment.py','native_environment.py'),(repo/D/'qualification/dev08_ack_proxy.py','ack_proxy.py'),(env.private/'ca.pem','ca.pem')]:shutil.copyfile(source,tools/name);(tools/name).chmod(0o755 if name=='native-tests'else 0o644)
  libs=tools/'runtime-libs';libs.mkdir();libs.chmod(0o755)
  for name in ['ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1']:shutil.copyfile(Path('/lib/x86_64-linux-gnu')/name,libs/name);(libs/name).chmod(0o755)
  result['runtime_library_sha256']={name:hashlib.sha256((libs/name).read_bytes()).hexdigest()for name in ['ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1']}
  control=tools/'control';control.mkdir();control.chmod(0o755)
  secret='postgresql://fixture_actor:'+env.password+'@dev07-s1-db:5432/synthetic';env.guard.register(secret);private=tools/'private-inputs.json';proxy_secret=secret.replace(':5432/',':6543/');env.guard.register(proxy_secret);private.write_text(json.dumps({'database':secret,'database_proxy':proxy_secret}));private.chmod(0o644)
  image=env.run('dev08-tools-image',['docker','image','inspect','genezis-dev05-s5-tools:bookworm','--format','{{.Id}}']).decode().strip();result['tools_image_id']=image
  mounts=['--mount','type=bind,src='+str(tools)+',dst=/tools,readonly']
  for name,target in [('secrets','/run/dev08/secrets'),('inputs','/inputs'),('evidence','/evidence')]:mounts+=['--mount','type=volume,src='+env.volume('dev08-'+name)+',dst='+target]
  assert env.sql('dev08-client-check-confirm','SHOW client_connection_check_interval;').strip()==b'100ms'
  env.run('dev08-custody',['docker','run','--rm','--network','none','--user','0:0',*mounts,image,'python3','/tools/native_environment.py','provision']);private.unlink()
  for spec in specs:
   id=spec['id'];active=id;folder=env.out/'cases'/id;folder.mkdir(parents=True)
   reset='DROP TRIGGER IF EXISTS dev08_commit_barrier ON public.dev08_fixture_record;ALTER TABLE public.dev08_fixture_audit_event DROP CONSTRAINT IF EXISTS dev08_audit_denial;TRUNCATE '+','.join('public.dev08_fixture_'+t for t in TABLES)+' CASCADE;'
   env.sql(id+'-reset',reset)
   for scope_kind,tenant,owner in [('TENANT','fixture-tenant-a',None),('TENANT','fixture-tenant-b',None),('GLOBAL_OWNER',None,'fixture-owner-a'),('GLOBAL_OWNER',None,'fixture-owner-b')]:
    for actor in ['fixture-actor-a','fixture-actor-b']:
     for child in ['create','update']:
      def sqlvalue(s):return 'NULL'if s is None else"'"+s+"'"
      env.sql(id+'-authority-'+(tenant or owner)+'-'+actor+'-'+child,"INSERT INTO public.dev08_fixture_authority(id,version,created_at,updated_at,scope_kind,tenant_id,global_owner_id,actor_id,command_id,contract_version,allowed,revoked,deleted,restore_ready,epoch,expires_at) VALUES(gen_random_uuid()::text,1,clock_timestamp(),clock_timestamp(),"+sqlvalue(scope_kind)+','+sqlvalue(tenant)+','+sqlvalue(owner)+','+sqlvalue(actor)+",'dev08.fixture."+child+".v1',1,true,false,false,true,1,clock_timestamp()+interval '1 day');")
   if spec['setup']=='audit-denial':env.sql(id+'-audit-denial','ALTER TABLE public.dev08_fixture_audit_event ADD CONSTRAINT dev08_audit_denial CHECK(false);')
   if spec['setup']=='deferred-commit-denial':env.sql(id+'-deferred-commit-denial',"CREATE OR REPLACE FUNCTION public.dev08_fixture_commit_denial() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'fixture deferred integrity refusal' USING ERRCODE='23514'; END $$;CREATE CONSTRAINT TRIGGER dev08_commit_barrier AFTER INSERT OR UPDATE ON public.dev08_fixture_record DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.dev08_fixture_commit_denial();")
   if spec['setup']=='authority-denial':env.sql(id+'-authority-denial','UPDATE public.dev08_fixture_authority SET allowed=false;')
   ack=None
   if spec['setup']=='ack-loss':
    from dev08_ack_fault import AckFault
    ack=AckFault(env,tools,image,folder)
   if spec['setup']=='confirmed-revoke':
    from dev09_confirmed_fault import ConfirmedFault
    ack=ConfirmedFault(env,tools,image,folder)
   before=env.sql(id+'-before',snapshot_sql());decode(before);env.guard.persist(folder/'before.json',before)
   (tools/'request.json').write_text(json.dumps(dict(spec['request'],case_id=id,proxy=spec['setup']in('ack-loss','confirmed-revoke'))));(tools/'request.json').chmod(0o644)
   name=env.run_id+'-'+id.lower();env.containers.append(name);argv=['docker','run','--name',name,'--network',env.network,'--read-only','--cap-drop','ALL','--cap-add','SETUID','--cap-add','SETGID','--user','0:0',*mounts,image,'python3','/tools/native_environment.py','execute'];start=datetime.now(timezone.utc).isoformat();clock=time.monotonic();native=subprocess.Popen(argv,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
   if 'operator_action'in spec:
    index=spec['request']['pause_before_group'];ready=env.private/'phase.ready';until=time.monotonic()+15
    while True:
     p=subprocess.run(['docker','cp',name+':/evidence/'+id+'-phase-'+str(index)+'.ready',str(ready)],capture_output=True)
     if p.returncode==0:break
     assert native.poll()is None and time.monotonic()<until,'NATIVE_PHASE_BARRIER_UNAVAILABLE';time.sleep(.03)
    env.guard.persist(folder/'operator-before.json',env.sql(id+'-operator-before',snapshot_sql()))
    action=spec['operator_action'];sql={'revoke':'UPDATE public.dev08_fixture_authority SET revoked=true;','delete':'UPDATE public.dev08_fixture_authority SET deleted=true;','restore-denial':'UPDATE public.dev08_fixture_authority SET restore_ready=false;','expire-receipt':"UPDATE public.dev08_fixture_idempotency_record SET created_at=transaction_timestamp()-interval '8 days',updated_at=transaction_timestamp()-interval '8 days',expires_at=transaction_timestamp()-interval '1 day';",'seed-exact-version':'UPDATE public.dev08_fixture_record SET version=9007199254740993;','seed-max-version':'UPDATE public.dev08_fixture_record SET version=9223372036854775806;','observe-only':None}[action]
    if action!='observe-only':env.sql(id+'-operator-change',sql)
    env.guard.persist(folder/'operator-after.json',env.sql(id+'-operator-after',snapshot_sql()));release=control/('release-'+str(index));release.write_text('RELEASE\n');release.chmod(0o644)
   try:
    if ack is not None:ack.finish(native)
    stdout,stderr=native.communicate(timeout=90);env.guard.persist(env.out/'logs'/(id+'-native.stdout.txt'),stdout);env.guard.persist(env.out/'logs'/(id+'-native.stderr.txt'),stderr);env.steps.append({'id':id+'-native','argv':argv,'started_at_UTC':start,'elapsed_seconds':round(time.monotonic()-clock,6),'actual_exit':native.returncode,'expected_exits':[0],'private_stdin_recorded':False})
   finally:
    with tempfile.TemporaryDirectory(prefix='dev08-private-copy-')as tmp:
     for file in ['stdout.txt','stderr.txt','syscalls.txt']:
      p=subprocess.run(['docker','cp',name+':/evidence/'+file,str(Path(tmp)/file)],capture_output=True)
      if p.returncode==0:env.guard.persist(folder/file,(Path(tmp)/file).read_bytes())
    if ack is not None:ack.close()
    env.run(id+'-remove',['docker','rm','-f',name]);env.containers.remove(name)
    for file in control.glob('release-*'):file.unlink()
   assert native.returncode==0,'NATIVE_HARNESS_FAILED'
   probes=[];observer_start=time.monotonic();observer_budget=5.0;observer_deadline=observer_start+observer_budget
   try:
    for attempt in range(60):
     remaining=observer_deadline-time.monotonic()
     if remaining<.001:break
     query_timeout=min(1.0,remaining);statement_ms=int(query_timeout*1000)
     probe={'attempt':attempt,'count':None,'query_timeout_seconds':round(query_timeout,6)};probes.append(probe)
     try:
      # Reuse env.run: SQL and process wait share the remaining absolute budget.
      # -q suppresses the SET tag, retaining one count line and no private values.
      query="SET statement_timeout='"+str(statement_ms)+"ms';SELECT count(*) FROM pg_stat_activity WHERE application_name='genezis-core';"
      raw=env.run(id+'-backend-absence-probe-'+str(attempt),['docker','exec','-i',env.pg,'psql','-X','--no-psqlrc','-q','-v','ON_ERROR_STOP=1','-v','VERBOSITY=sqlstate','-U','postgres','-d','synthetic','-At'],input=query.encode(),timeout=query_timeout,publish=False)
      probe['count']=int(raw.strip())
     finally:probe['elapsed_seconds']=round(time.monotonic()-observer_start,6)
     if time.monotonic()>observer_deadline:break
     if probe['count']==0:break
     remaining=observer_deadline-time.monotonic()
     if remaining>0:time.sleep(min(.025,remaining))
   finally:env.guard.persist(folder/'BACKEND_ABSENCE.json',(json.dumps(probes,indent=2)+'\n').encode())
   assert probes and probes[-1]['count']==0 and time.monotonic()<=observer_deadline,'RUNTIME_BACKEND_REMAINED_OR_OBSERVER_BUDGET_EXPIRED'
   after=env.sql(id+'-after',snapshot_sql());env.guard.persist(folder/'after.json',after);facts=validate_case(folder,spec);env.guard.persist(folder/'FACTS.json',(json.dumps(facts,indent=2)+'\n').encode());rows.append(dict(id=id,source=result['source'],tree=result['tree'],actual='PASS',actual_exit=0));print(json.dumps({'id':id,'actual':'PASS'}),flush=True)
  result['status']='DEV09_TARGETED_NATIVE_COMPLETE_NOT_FULL_QUALIFICATION'
 except Exception as error:result.update(failure_class=type(error).__name__,failed_case=active)
 finally:
  try:env.cleanup()
  except Exception as error:result.update(status='CLEANUP_FAILED',cleanup_failure_class=type(error).__name__)
  result.update(steps=env.steps,uncompleted=[c['id']for c in specs if c['id']not in {r['id']for r in rows}]);env.guard.persist(env.out/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode())
 print(json.dumps({'status':result['status'],'passed':len(rows),'failed_case':result.get('failed_case'),'failure_class':result.get('failure_class')}));return result['status']!='DEV09_TARGETED_NATIVE_COMPLETE_NOT_FULL_QUALIFICATION'
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ['repo','binary','output']:p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--cases',nargs='+');p.add_argument('--binding',type=Path);a=p.parse_args();assert a.binary is not None;raise SystemExit(main(a.repo.resolve(),a.binary,a.output,a.cases))
