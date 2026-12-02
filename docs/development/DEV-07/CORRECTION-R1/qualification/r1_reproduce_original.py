"""Pinned external test probe against unchanged historical product; only R1-T01."""
import argparse,hashlib,importlib.util,json,os,re,shutil,stat,subprocess,sys,tempfile,time
from datetime import datetime,timezone
from pathlib import Path
sys.dont_write_bytecode=True
HISTORICAL='47b4d2a5f5d2adaad8f8f586b62a15f5de82e567'
TREE='6a89495e5dc7c401b50ce5126d136a142660d9ea'
HERE=Path('docs/development/DEV-07/CORRECTION-R1/qualification')
MOUNTS={'release':'/opt/genezis/release','context':'/etc/genezis/release-verifier','registry':'/etc/genezis/release-trust','trusted':'/opt/genezis/trusted','input':'/inputs','secrets':'/run/dev07/secrets','evidence':'/evidence'}
TABLES={'schema_migrations','bootstrap_metadata','installation_permit_consumption','config_revision','active_config','process_config_application','config_audit','crypto_key_generation'}

def native(mode,stage):
 if mode=='provision':
  sys.path.insert(0,'/tools')
  import native_environment
  native_environment.provision() # exact historical genuine custody/signature/UID provisioning
  return
 argv=['strace','-f','-qq','-ttt','-s','256','-o','/evidence/'+stage+'.syscalls.txt','-e','trace=socket,connect,bind,listen,accept,accept4,execve,execveat,open,openat,openat2,statx,newfstatat,clone,clone3','/tools/runtime-libs/ld-linux-x86-64.so.2','--library-path','/tools/runtime-libs','/tools/native-tests','--ignored','--exact','r1_original_probe','--test-threads=1','--nocapture']
 ran=subprocess.run(argv,capture_output=True,timeout=90)
 for name,data in [('stdout',ran.stdout),('stderr',ran.stderr)]:Path('/evidence/'+stage+'.'+name+'.txt').write_bytes(data)
 trace=Path('/evidence/'+stage+'.syscalls.txt').read_text()
 assert ran.returncode==0 and b'test result: ok. 1 passed; 0 failed; 0 ignored;'in ran.stdout,'R1_PROBE_PREDICATE_FAILED'
 assert ('R1_STAGE_PASS '+stage).encode()in ran.stdout
 assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1,'UNEXPECTED_CHILD'
 assert not re.search(r'\b(?:bind|listen|accept|accept4)\(',trace),'LISTENER_ATTEMPT'
 print(json.dumps({'stage':stage,'actual_exit':ran.returncode,'test_predicates':'PASS','ready':False,'one_native_exec':True,'listener_attempts':0}))

def git(repo,*args):return subprocess.check_output(['git','-C',str(repo),*args])
def manifest(repo):
 rows=[]
 for raw in git(repo,'ls-tree','-r','-z',HISTORICAL).split(b'\0'):
  if not raw:continue
  meta,path=raw.split(b'\t');mode,kind,oid=meta.decode().split();path=path.decode();file=repo/path
  assert kind=='blob'and stat.S_ISREG(file.lstat().st_mode)
  assert stat.S_IMODE(file.stat().st_mode)==(0o755 if mode=='100755'else 0o644)
  data=file.read_bytes();assert hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid,'HISTORICAL_INPUT_CHANGED'
  rows.append({'path':path,'mode':mode,'type':kind,'git_blob':oid,'sha256':hashlib.sha256(data).hexdigest()})
 return rows

def driver(a):
 repo=a.historical.resolve();harness=Path(__file__).resolve().parents[5]
 assert git(repo,'rev-parse','HEAD').decode().strip()==HISTORICAL and git(repo,'rev-parse','HEAD^{tree}').decode().strip()==TREE
 assert not git(repo,'status','--porcelain'),'HISTORICAL_CHECKOUT_NOT_PRISTINE'
 harness_sha=git(harness,'rev-parse','HEAD').decode().strip();harness_tree=git(harness,'rev-parse','HEAD^{tree}').decode().strip()
 overlay={}
 for name in ('r1_original_probe.rs','r1_reproduce_original.py'):
  path=HERE/name;data=(harness/path).read_bytes();assert data==git(harness,'show',harness_sha+':'+str(path)),'UNPINNED_PROBE_SOURCE';overlay[str(path)]=hashlib.sha256(data).hexdigest()
 # Only the historical helper namespace exists here; no new privacy/plan module.
 sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'))
 spec=importlib.util.spec_from_file_location('r1_unchanged_environment',repo/'docs/development/DEV-07/qualification/environment.py');old=importlib.util.module_from_spec(spec);spec.loader.exec_module(old)
 env=old.Environment(a.output);published=set();result={'status':'PARTIAL','case':'R1-T01','historical_product':HISTORICAL,'historical_tree':TREE,'harness_source':harness_sha,'harness_tree':harness_tree,'overlay_sha256':overlay,'production_ready':False,'ready':False,'achieved_level':'NONE','full_qualification':False,'operator_preparations':[]}
 def put(path,data):
  if isinstance(data,(dict,list)):data=(json.dumps(data,indent=2)+'\n').encode()
  env.guard.persist(env.out/path,data);published.add(path)
 def build(id,argv,build_env,cwd):
  start=datetime.now(timezone.utc).isoformat();clock=time.monotonic()
  ran=subprocess.run(argv,cwd=cwd,env=build_env,capture_output=True,timeout=600)
  for stream,data in [('stdout',ran.stdout),('stderr',ran.stderr)]:put('logs/'+id+'.'+stream+'.txt',data)
  env.steps.append({'id':id,'argv':argv,'cwd':str(cwd),'started_at_UTC':start,'elapsed_seconds':round(time.monotonic()-clock,6),'actual_exit':ran.returncode,'expected_exits':[0]})
  assert ran.returncode==0,'BUILD_FAILED:'+id
  return ran.stdout
 before=None
 try:
  before=manifest(repo);put('HISTORICAL_INPUTS_BEFORE.json',before)
  build_env={k:v for k,v in os.environ.items()if not k.startswith(('CARGO_','RUSTUP_'))and k not in ('RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER','PYTHONOPTIMIZE','PYTHONPATH')}
  build_env.update(CARGO_HOME=str(a.cargo_home.resolve()),RUSTUP_HOME=str(a.rustup_home.resolve()),CARGO_TARGET_DIR=str(a.target.resolve()),CARGO_INCREMENTAL='0',PYTHONDONTWRITEBYTECODE='1');build_env['PATH']=str(a.cargo_home.resolve()/'bin')+os.pathsep+build_env.get('PATH','')
  cargo=a.cargo_home.resolve()/'bin/cargo';rustc=a.cargo_home.resolve()/'bin/rustc'
  version=build('rustc-version',[str(rustc),'+1.85.0','--version','--verbose'],build_env,repo);assert b'release: 1.85.0'in version
  version=build('cargo-version',[str(cargo),'+1.85.0','--version'],build_env,repo);assert version.startswith(b'cargo 1.85.0 ')
  raw=build('historical-runtime-build',[str(cargo),'+1.85.0','build','-p','genezis-runtime','--locked','--features','dev07-isolated-harness','--message-format=json'],build_env,repo)
  artifacts=[json.loads(line)for line in raw.splitlines()if line.startswith(b'{')and json.loads(line).get('reason')=='compiler-artifact'];libraries={}
  for name in ('genezis_runtime','genezis_contracts','tokio','serde_json'):
   candidates=[Path(file)for row in artifacts if row['target']['name']==name for file in row['filenames']if file.endswith('.rlib')];assert len(candidates)==1,(name,len(candidates));libraries[name]=candidates[0]
  binary=env.private/'r1-original-probe';argv=[str(rustc),'+1.85.0','--edition=2024','--test',str(harness/HERE/'r1_original_probe.rs'),'-C','debug-assertions=yes','-L','dependency='+str(libraries['genezis_contracts'].parent),'-o',str(binary)]
  for name,file in libraries.items():argv+=['--extern',name+'='+str(file)]
  build('compile-external-probe',argv,build_env,repo);result['probe_binary_sha256']=hashlib.sha256(binary.read_bytes()).hexdigest();result['compiled_rlibs']={name:{'path':str(file),'sha256':hashlib.sha256(file.read_bytes()).hexdigest()}for name,file in libraries.items()}
  phase0=(repo/'migrations/phase0.sql').read_bytes();phase_sha=hashlib.sha256(phase0).hexdigest();skeleton=env.private/'skeleton';material=env.private/'material.json';clock=datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
  env.run('signed-skeleton',[str(a.signing_python),str(repo/'docs/development/DEV-05/fixtures/generate.py'),'--utc',clock,'--output',str(skeleton)],publish=False)
  env.run('signed-fixture',[str(a.signing_python),str(repo/'docs/development/DEV-07/fixtures/release.py'),'--skeleton',str(skeleton/'material.json'),'--phase0',str(repo/'migrations/phase0.sql'),'--output',str(material)])
  signed=json.loads(material.read_bytes())['normal']['variants']['initial'];release_manifest=json.loads(bytes.fromhex(signed['files']['release.json']));step_sql=bytes.fromhex(signed['files']['migrations/1_synthetic.sql']);step_sha=hashlib.sha256(step_sql).hexdigest();assert next(r['sha256']for r in release_manifest['files']if r['path']=='migrations/1_synthetic.sql')==step_sha
  deployment=signed['context_template']['deployment_id'];assert deployment=='S5-dev05-synthetic'
  public={'phase0_sha256':phase_sha,'step1_sha256':step_sha,'step1_SQL':step_sql.decode(),'release_id':release_manifest['release_id'],'deployment_id':deployment,'signed_authorization_digest':hashlib.sha256(bytes.fromhex(signed['authorization_hex'])).hexdigest(),'canonical_plan_sha256':hashlib.sha256(bytes.fromhex(signed['plan_hex'])).hexdigest(),'fixture_metadata_role':'genuinely signed synthetic installed release, not historical product source identity'};put('SIGNED_PUBLIC_BINDINGS.json',public)
  env.start();image=env.run('tools-image',['docker','image','inspect','genezis-dev05-s5-tools:bookworm','--format','{{.Id}}']).decode().strip();result['tools_image_id']=image
  migration_password=os.urandom(32).hex();env.guard.register(migration_password)
  env.sql('migration-fixture-role',"CREATE ROLE r1_fixture_migrator LOGIN PASSWORD '"+migration_password+"' NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE NOREPLICATION;")
  env.sql('operator-schema-preparation','REVOKE CREATE ON SCHEMA public FROM PUBLIC;GRANT USAGE ON SCHEMA public TO fixture_actor,r1_fixture_migrator;GRANT CREATE ON SCHEMA public TO r1_fixture_migrator;')
  env.sql('literal-phase0',phase0);env.sql('operator-marker',"INSERT INTO bootstrap_metadata VALUES('"+deployment+"','"+phase_sha+"','PHASE0_READY',1,clock_timestamp());")
  env.sql('operator-grants','GRANT SELECT ON ALL TABLES IN SCHEMA public TO fixture_actor,r1_fixture_migrator;GRANT INSERT,UPDATE ON schema_migrations TO r1_fixture_migrator;')
  result['operator_preparations']=['literal frozen phase0 SQL; exact deployment/phase0 marker; empty migration ledger','separate restricted migration fixture role: public CREATE and ledger INSERT/UPDATE; runtime role no membership, no CREATE or ledger writes','real signed custody provisioning, UID10001/version1 mounted secrets; no production authority','after commit grant runtime SELECT on new table only; no ledger/catalog replacement or seeded APPLIED']
  baseline=env.sql('phase0-eight-proof',"SELECT tablename FROM pg_tables WHERE schemaname='public' ORDER BY tablename;SELECT count(*) FROM schema_migrations;").decode().splitlines();assert set(baseline[:-1])==TABLES and baseline[-1]=='0'
  identity_sql="SELECT current_database(),oid FROM pg_database WHERE datname=current_database();";identity=env.sql('database-identity-before',identity_sql)
  tools=env.private/'tools';tools.mkdir();tools.chmod(0o755)
  sources=[(binary,'native-tests'),(material,'material.json'),(harness/HERE/'r1_reproduce_original.py','r1_reproduce_original.py'),(repo/'docs/development/DEV-07/qualification/native_environment.py','native_environment.py'),(repo/'docs/development/DEV-05/evidence/custody.py','custody.py'),(repo/'docs/development/DEV-06/fixtures/synthetic.json','synthetic.json'),(env.private/'ca.pem','ca.pem'),(env.private/'wrong-ca.pem','wrong-ca.pem')]
  for source,name in sources:shutil.copyfile(source,tools/name);(tools/name).chmod(0o755 if name=='native-tests'else 0o644)
  (tools/'spec.json').write_text(json.dumps({'id':'R1-T01','kind':'r1_original','release_variant':'normal'}));(tools/'r1-public.json').write_text(json.dumps(public))
  secrets={'database':'postgresql://fixture_actor:'+env.password+'@dev07-s1-db:5432/synthetic','migration_database':'postgresql://r1_fixture_migrator:'+migration_password+'@dev07-s1-db:5432/synthetic'}
  for value in secrets.values():env.guard.register(value)
  (tools/'private-inputs.json').write_text(json.dumps(secrets));libs=tools/'runtime-libs';libs.mkdir();libs.chmod(0o755)
  for name in ('ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1'):shutil.copyfile(Path('/lib/x86_64-linux-gnu')/name,libs/name);(libs/name).chmod(0o755)
  mount=['--mount','type=bind,src='+str(tools)+',dst=/tools,readonly']
  for key,target in MOUNTS.items():mount+=['--mount','type=volume,src='+env.volume('r1-'+key)+',dst='+target]
  env.run('genuine-custody-provision',['docker','run','--rm','--network','none','--user','0:0',*mount,image,'python3','/tools/r1_reproduce_original.py','--native','provision'])
  readonly=[s+',readonly'if s.startswith('type=volume,')and'dst=/evidence'not in s else s for s in mount]
  def stage(name):
   (tools/'r1-stage.json').write_text(json.dumps({'stage':name}));container=env.run_id+'-r1-'+name;env.containers.append(container)
   try:env.run('r1-'+name,['docker','run','--name',container,'--network',env.network,'--read-only','--cap-drop','ALL','--cap-add','DAC_OVERRIDE','--user','0:0',*readonly,image,'python3','/tools/r1_reproduce_original.py','--native','execute','--stage',name],timeout=110)
   finally:
    with tempfile.TemporaryDirectory(prefix='r1-private-copy-')as copy:
     for stream in ('stdout','stderr','syscalls'):
      filename=name+'.'+stream+'.txt';ran=subprocess.run(['docker','cp',container+':/evidence/'+filename,str(Path(copy)/filename)],capture_output=True)
      if ran.returncode==0:put('native/'+filename,(Path(copy)/filename).read_bytes())
   env.run('remove-r1-'+name,['docker','rm',container]);env.containers.remove(container)
  stage('baseline');stage('migration')
  proof=env.sql('actual-commit-proof',"SELECT count(*) FROM pg_tables WHERE schemaname='public';SELECT to_regclass('public.dev07_fixture_first') IS NOT NULL;SELECT version,checksum,release_id,status,finished_at IS NOT NULL FROM schema_migrations ORDER BY version;").decode().splitlines()
  assert proof==['9','t','1|'+step_sha+'|'+release_manifest['release_id']+'|APPLIED|t'],'ACTUAL_SIGNED_COMMIT_NOT_PROVED'
  env.sql('runtime-select-after-commit','GRANT SELECT ON dev07_fixture_first TO fixture_actor;')
  privileges=env.sql('runtime-role-separation-proof',"SELECT rolsuper,rolbypassrls,rolcreatedb,rolcreaterole,rolreplication FROM pg_roles WHERE rolname='fixture_actor';SELECT pg_has_role('fixture_actor','r1_fixture_migrator','MEMBER'),has_schema_privilege('fixture_actor','public','CREATE'),has_table_privilege('fixture_actor','schema_migrations','INSERT,UPDATE,DELETE'),has_table_privilege('fixture_actor','dev07_fixture_first','SELECT');SELECT pg_get_userbyid(relowner) FROM pg_class WHERE oid='public.dev07_fixture_first'::regclass;").decode().splitlines();assert privileges==['f|f|f|f|f','f|f|f|t','r1_fixture_migrator']
  facts_sql="SELECT n.nspname,c.relname,c.relkind,c.relpersistence,pg_get_userbyid(c.relowner) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' ORDER BY c.relname;SELECT a.attrelid::regclass,a.attname,format_type(a.atttypid,a.atttypmod),a.attnotnull FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND a.attnum>0 AND NOT a.attisdropped ORDER BY c.relname,a.attnum;SELECT conrelid::regclass,conname,pg_get_constraintdef(oid) FROM pg_constraint WHERE connamespace='public'::regnamespace ORDER BY conname;SELECT row_to_json(t) FROM schema_migrations t ORDER BY version;SELECT row_to_json(t) FROM bootstrap_metadata t;"
  before_startup=env.sql('before-startup-readonly-facts',facts_sql);stage('startup');after_startup=env.sql('after-startup-readonly-facts',facts_sql);assert before_startup==after_startup,'STARTUP_WROTE_STATE';assert env.sql('database-identity-after',identity_sql)==identity,'DATABASE_SUBSTITUTED'
  result.update(status='R1_T01_ORIGINAL_DEFECT_REPRODUCED',same_database=True,actual_executor_commit=True,physical_tables=9,APPLIED_version=1,APPLIED_checksum=step_sha,runtime_profile_before='WithinObservedProfile',runtime_after_issues=['UnexpectedObjects','IncompletePrivilegeCoverage'],original_startup_progress='Connected',original_startup_blocker='DatabaseInvalid',actual_ledger_compatible=True,startup_readonly_facts_unchanged=True)
 except Exception as error:result['failure_class']=type(error).__name__
 finally:
  try:
   after=manifest(repo);put('HISTORICAL_INPUTS_AFTER.json',after);assert before==after;assert not git(repo,'status','--porcelain');result['all_historical_inputs_unchanged']=True
  except Exception as error:result.update(status='HISTORICAL_INPUT_INTEGRITY_FAILED',integrity_failure_class=type(error).__name__)
  try:env.cleanup()
  except Exception as error:result.update(status='CLEANUP_FAILED',cleanup_failure_class=type(error).__name__)
  for step in env.steps:
   for stream in ('stdout','stderr'):
    path='logs/'+step['id']+'.'+stream+'.txt'
    if(env.out/path).is_file():published.add(path)
  for path in ('INITIALIZATION.json','CLEANUP.json'):
   if(env.out/path).is_file():published.add(path)
  result['steps']=env.steps;put('RESULT.json',result)
  hashes={}
  for path in sorted(published):data=(env.out/path).read_bytes();env.guard.inspect(data);hashes[path]=hashlib.sha256(data).hexdigest()
  put('HASHES.json',hashes)
 print(json.dumps({k:result.get(k)for k in ('status','case','historical_product','harness_source','all_historical_inputs_unchanged','failure_class')}));return result['status']!='R1_T01_ORIGINAL_DEFECT_REPRODUCED'

if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--native',choices=('provision','execute'));p.add_argument('--stage',choices=('baseline','migration','startup'))
 for name in ('historical','cargo-home','rustup-home','target','signing-python','output'):p.add_argument('--'+name,type=Path)
 a=p.parse_args()
 if a.native:native(a.native,a.stage)
 else:
  assert all(getattr(a,name)for name in ('historical','cargo_home','rustup_home','target','signing_python','output'))
  raise SystemExit(driver(a))
