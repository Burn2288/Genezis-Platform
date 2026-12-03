"""Finite signed R2 admission and same-DB startup acceptance; not full qualification."""
import argparse,hashlib,importlib.util,json,os,re,shutil,subprocess,sys,tempfile,time
from datetime import datetime,timezone
from pathlib import Path
sys.dont_write_bytecode=True
R2=Path('docs/development/DEV-07/CORRECTION-R2');OLD=Path('docs/development/DEV-07')
MOUNTS={'release':'/opt/genezis/release','context':'/etc/genezis/release-verifier','registry':'/etc/genezis/release-trust','trusted':'/opt/genezis/trusted','input':'/inputs','secrets':'/run/dev07/secrets','evidence':'/evidence'}
FACTS="SELECT n.nspname,c.relname,c.relkind,c.relpersistence,pg_get_userbyid(c.relowner),c.relrowsecurity,c.relforcerowsecurity FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' ORDER BY c.relname;SELECT c.relname,a.attname,format_type(a.atttypid,a.atttypmod),a.attnotnull FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND a.attnum>0 AND NOT a.attisdropped ORDER BY c.relname,a.attnum;SELECT conrelid::regclass,conname,pg_get_constraintdef(oid) FROM pg_constraint WHERE connamespace='public'::regnamespace ORDER BY conname;SELECT CASE WHEN to_regclass('public.schema_migrations') IS NULL THEN 'absent' ELSE 'present' END;"
def git(repo,*args):return subprocess.check_output(['git','-C',str(repo),*args]).decode().strip()
def key(deployment):
 h=hashlib.sha256(b'genezis.advisory.v1\0')
 for value in (deployment.encode(),b'schema-migration-v1'):h.update(len(value).to_bytes(8,'big'));h.update(value)
 return int.from_bytes(h.digest()[:8],'big',signed=True)
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binary','signing-python','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--cases',nargs='*');a=p.parse_args()
 repo=a.repo.resolve();base=Path(__file__).resolve().parents[5]
 for path in (R2/'qualification/r2_suite.py',R2/'qualification/r2_native_environment.py',R2/'fixtures/r2_cases.json'):
  assert(base/path).read_bytes()==(repo/path).read_bytes(),'R2_DRIVER_SOURCE_MISMATCH'
 sys.path.insert(0,str(repo/R2/'qualification'))
 from r2_inventory import cases as source_cases
 cases=source_cases(repo,a.cases)
 sys.path.insert(0,str(repo/OLD/'qualification'));spec=importlib.util.spec_from_file_location('r2_exact_environment',repo/OLD/'qualification/environment.py');module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
 env=module.Environment(a.output);records=[];result={'status':'PARTIAL','source':git(repo,'rev-parse','HEAD'),'tree':git(repo,'rev-parse','HEAD^{tree}'),'qualification':False,'ready':False,'cases':records,'targeted_subset':a.cases,'native_binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest()};active=None
 binary=env.private/'native-snapshot';shutil.copyfile(a.binary,binary)
 try:
  clock=datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ');skeleton=env.private/'skeleton';base_material=env.private/'base-material.json';material=env.private/'material.json'
  env.run('signed-skeleton',[str(a.signing_python),str(repo/'docs/development/DEV-05/fixtures/generate.py'),'--utc',clock,'--output',str(skeleton)],publish=False)
  env.run('signed-fixture',[str(a.signing_python),str(repo/OLD/'fixtures/release.py'),'--skeleton',str(skeleton/'material.json'),'--phase0',str(repo/'migrations/phase0.sql'),'--output',str(base_material)])
  env.run('r2-signed-fixture',[str(a.signing_python),str(repo/R2/'fixtures/r2_material.py'),'--material',str(base_material),'--cases',str(repo/R2/'fixtures/r2_cases.json'),'--output',str(material)])
  all_material=json.loads(material.read_bytes());v=next(iter(all_material.values()))['variants']['initial'];manifest=json.loads(bytes.fromhex(v['files']['release.json']));phase=(repo/'migrations/phase0.sql').read_bytes();phase_sha=hashlib.sha256(phase).hexdigest();step=hashlib.sha256(bytes.fromhex(v['files']['migrations/1_synthetic.sql'])).hexdigest();deployment=v['context_template']['deployment_id'];lockkey=key(deployment)
  public_cases={}
  for c in cases:
   signed=all_material[c['id']]['variants']['initial'];payload=bytes.fromhex(signed['files']['migrations/1_synthetic.sql']);assert payload==c['sql'].encode()
   public_cases[c['id']]={'sql_sha256':hashlib.sha256(payload).hexdigest(),'sql':c['sql'],'table':c['table'],'column':c['column'],'table_bytes':len(c['table'].encode()),'column_bytes':len(c['column'].encode()),'manifest_sha256':hashlib.sha256(bytes.fromhex(signed['files']['release.json'])).hexdigest(),'plan_sha256':hashlib.sha256(bytes.fromhex(signed['plan_hex'])).hexdigest(),'authorization_sha256':hashlib.sha256(bytes.fromhex(signed['authorization_hex'])).hexdigest()}
  bindings={'phase0_sha256':phase_sha,'release_id':manifest['release_id'],'deployment_id':deployment,'cases':public_cases};env.guard.persist(env.out/'SIGNED_PUBLIC_BINDINGS.json',(json.dumps(bindings,indent=2)+'\n').encode())
  env.start();image=env.run('tools-image',['docker','image','inspect','genezis-dev05-s5-tools:bookworm','--format','{{.Id}}']).decode().strip();result['tools_image_id']=image
  password=os.urandom(32).hex();env.guard.register(password);env.sql('migration-role',"CREATE ROLE r1_fixture_migrator LOGIN PASSWORD '"+password+"' NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE NOREPLICATION;")
  tools=env.private/'tools';tools.mkdir();tools.chmod(0o755)
  for source,name in [(binary,'native-tests'),(material,'material.json'),(repo/R2/'qualification/r2_native_environment.py','r2_native_environment.py'),(repo/OLD/'qualification/native_environment.py','native_environment.py'),(repo/'docs/development/DEV-05/evidence/custody.py','custody.py'),(repo/'docs/development/DEV-06/fixtures/synthetic.json','synthetic.json'),(env.private/'ca.pem','ca.pem'),(env.private/'wrong-ca.pem','wrong-ca.pem')]:shutil.copyfile(source,tools/name);(tools/name).chmod(0o755 if name=='native-tests'else 0o644)
  secrets={'database':'postgresql://fixture_actor:'+env.password+'@dev07-s1-db:5432/synthetic','migration_database':'postgresql://r1_fixture_migrator:'+password+'@dev07-s1-db:5432/synthetic'}
  for value in secrets.values():env.guard.register(value)
  (tools/'private-inputs.json').write_text(json.dumps(secrets));(tools/'r1-public.json').write_text(json.dumps(bindings));libs=tools/'runtime-libs';libs.mkdir();libs.chmod(0o755)
  for n in ('ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1'):shutil.copyfile(Path('/lib/x86_64-linux-gnu')/n,libs/n);(libs/n).chmod(0o755)
  mounts=['--mount','type=bind,src='+str(tools)+',dst=/tools,readonly']
  for k,target in MOUNTS.items():mounts+=['--mount','type=volume,src='+env.volume('r2-'+k)+',dst='+target]
  readonly=[s+',readonly'if s.startswith('type=volume,')and'dst=/evidence'not in s else s for s in mounts]
  for case in cases:
   id=case['id'];active=id;start=len(env.steps);stages=[];kind=case['kind'];case_dir=env.out/'cases'/id;case_dir.mkdir(parents=True)
   case=dict(case,release_variant=id);(tools/'spec.json').write_text(json.dumps(case))
   env.sql(id+'-reset','DROP SCHEMA public CASCADE;CREATE SCHEMA public AUTHORIZATION pg_database_owner;REVOKE CREATE ON SCHEMA public FROM PUBLIC;GRANT USAGE ON SCHEMA public TO fixture_actor,r1_fixture_migrator;GRANT CREATE ON SCHEMA public TO r1_fixture_migrator;REVOKE CREATE ON SCHEMA public FROM fixture_actor;')
   populated=True
   if populated:
    env.sql(id+'-phase0',phase);env.sql(id+'-marker',"INSERT INTO bootstrap_metadata VALUES('"+deployment+"','"+phase_sha+"','PHASE0_READY',1,clock_timestamp());")
    env.sql(id+'-grants','GRANT SELECT ON ALL TABLES IN SCHEMA public TO fixture_actor,r1_fixture_migrator;GRANT INSERT,UPDATE ON schema_migrations TO r1_fixture_migrator;')
   env.run(id+'-provision',['docker','run','--rm','--network','none','--user','0:0',*mounts,image,'python3','/tools/r2_native_environment.py','provision'])
   def native(stage):
    (tools/'r1-stage.json').write_text(json.dumps({'stage':stage}));name=env.run_id+'-'+id.lower()+'-'+stage;env.containers.append(name)
    try:env.run(id+'-'+stage,['docker','run','--name',name,'--network',env.network,'--read-only','--cap-drop','ALL','--cap-add','DAC_OVERRIDE','--user','0:0',*readonly,image,'python3','/tools/r2_native_environment.py','execute','--stage',stage],timeout=110)
    finally:
     with tempfile.TemporaryDirectory(prefix='r1-private-copy-')as copied:
      for stream in ('stdout','stderr','syscalls'):
       filename=stage+'.'+stream+'.txt';r=subprocess.run(['docker','cp',name+':/evidence/'+filename,str(Path(copied)/filename)],capture_output=True)
       if r.returncode==0:env.guard.persist(case_dir/filename,(Path(copied)/filename).read_bytes())
    env.run(id+'-'+stage+'-remove',['docker','rm',name]);env.containers.remove(name);stages.append(stage)
   identity=env.sql(id+'-identity-before',"SELECT current_database(),oid FROM pg_database WHERE datname=current_database();")
   if populated:
    assert env.sql(id+'-blank-ledger','SELECT count(*) FROM schema_migrations;').strip()==b'0'
    native('baseline')
   facts=FACTS+"SELECT row_to_json(t) FROM schema_migrations t ORDER BY version;SELECT row_to_json(t) FROM bootstrap_metadata t;"
   before=env.sql(id+'-before-readonly',facts)
   native('r2-admission')
   after_admission=env.sql(id+'-after-admission',facts)
   checksum=public_cases[id]['sql_sha256']
   if case['accept']:
    proof=env.sql(id+'-actual-commit',"SELECT version,checksum,release_id,status,finished_at IS NOT NULL FROM schema_migrations;SELECT relname::text,octet_length(relname::text) FROM pg_class WHERE oid='public."+case['table']+"'::regclass;SELECT attname::text,octet_length(attname::text) FROM pg_attribute WHERE attrelid='public."+case['table']+"'::regclass AND attnum>0 AND NOT attisdropped ORDER BY attnum;").decode().splitlines()
    assert proof[0]=='1|'+checksum+'|'+manifest['release_id']+'|APPLIED|t'
    assert proof[1]==case['table']+'|'+str(len(case['table'].encode()))
    assert case['column']+'|'+str(len(case['column'].encode()))in proof[2:]
    if 'column_budget'in case:
     columns=env.sql(id+'-all-columns',"SELECT attnum,attname::text,format_type(atttypid,atttypmod),attnotnull FROM pg_attribute WHERE attrelid='public."+case['table']+"'::regclass AND attnum>0 AND NOT attisdropped ORDER BY attnum;").decode().splitlines()
     assert columns==[str(i+1)+'|'+name+'|integer|f'for i,name in enumerate(case['columns'])] and len(columns)==256,'COLUMN_CAPTURE_TRUNCATED_OR_CHANGED'
    env.sql(id+'-runtime-select',"GRANT SELECT ON "+case['table']+" TO fixture_actor;")
    before_startup=env.sql(id+'-before-startup',facts);native('startup');assert env.sql(id+'-after-startup',facts)==before_startup,'R2_STARTUP_WROTE_STATE'
   else:
    assert after_admission==before,'R2_REFUSAL_CHANGED_CATALOG_OR_LEDGER'
    if 'column_budget'in case:
     assert env.sql(id+'-explicit-absence',"SELECT to_regclass('public."+case['table']+"') IS NULL;SELECT count(*) FROM schema_migrations WHERE status='APPLIED';").decode().splitlines()==['t','0'],'REFUSED_TABLE_OR_APPLIED_PRESENT'
   after=env.sql(id+'-after-readonly',facts)
   assert env.sql(id+'-identity-after',"SELECT current_database(),oid FROM pg_database WHERE datname=current_database();")==identity
   records.append({'id':id,'actual':'PASS','source':result['source'],'tree':result['tree'],'accept':case['accept'],'stages':stages,'signed_sql_sha256':checksum,'same_database':True,'refusal_unchanged':not case['accept'],'startup_readonly':case['accept'],'step_start':start,'step_end':len(env.steps),'evidence':'cases/'+id})
  result['status']='R2_TARGETED_ACTUAL_ACCEPTANCE_COMPLETE_NOT_QUALIFICATION'
 except Exception as error:result.update(failure_class=type(error).__name__,failed_case=active)
 finally:
  try:env.cleanup()
  except Exception as error:result.update(status='CLEANUP_FAILED',cleanup_failure_class=type(error).__name__)
  result['uncompleted']=[c['id']for c in cases if c['id']not in {r['id']for r in records}];result['steps']=env.steps;env.guard.persist(env.out/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode())
 print(json.dumps({'status':result['status'],'passed_cases':len(records),'failure_class':result.get('failure_class'),'failed_case':result.get('failed_case')}));return result['status']!='R2_TARGETED_ACTUAL_ACCEPTANCE_COMPLETE_NOT_QUALIFICATION'
if __name__=='__main__':raise SystemExit(main())
