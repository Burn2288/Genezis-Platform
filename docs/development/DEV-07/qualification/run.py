"""Chief-authorized frozen-X7 qualification; no historic pins/environment spoofing."""
import argparse,hashlib,importlib.util,json,os,re,stat,subprocess,sys,time
from collections import Counter
from datetime import datetime,timezone
from pathlib import Path
from privacy import Guard
BASE='06dd02ce55f27cd5c202ab285d6942adb286bc2a';HERE='docs/development/DEV-07/'
def module(name,path):
 spec=importlib.util.spec_from_file_location(name,path);obj=importlib.util.module_from_spec(spec);spec.loader.exec_module(obj);return obj
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for name in ('repo','binding','output'):p.add_argument('--'+name,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 assert __debug__ and a.qualification_authorized
 repo=a.repo.resolve();binding=json.loads(a.binding.read_bytes());assert binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'
 assert binding['requirements']==__import__('plan').definitions(repo)
 sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R1/qualification'))
 from r1_inventory import definitions as r1_definitions,historical_inventory
 assert binding['r1_requirements']==r1_definitions(repo)
 assert binding['historical_dev07_inventory']==historical_inventory(repo)
 sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R2/qualification'))
 from r2_inventory import definitions as r2_definitions,historical_inventory as r2_historical,column_definitions,historical_r2_inventory
 assert binding['r2_admission_requirements']==r2_definitions(repo)and binding['historical_R1_inventory']==r2_historical(repo)
 assert binding['column_budget_requirements']==column_definitions(repo)and binding['historical_R2_inventory']==historical_r2_inventory(repo)
 from receipts import program_hashes
 assert binding['program_sha256']==program_hashes(repo)
 assert set(binding['requirement_ids'])==set(binding['requirements'])
 source=binding['source'];tree=binding['tree'];git=lambda *args:subprocess.check_output(['git','-C',str(repo),*args])
 assert git('rev-parse','HEAD').decode().strip()==source and git('rev-parse',source+'^{tree}').decode().strip()==tree
 assert git('rev-parse',source+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
 assert not git('ls-tree','-r','--name-only',source,'--',HERE+'qualification/control_binding.json'),'actual control binding must stay outside X7'
 assert git('merge-base','--is-ancestor',BASE,source)==b''
 # Exact reused program bytes, not a relabelled old collector or patched runner.
 for folder in ('docs/development/DEV-05/CORRECTION-R1/evidence','docs/development/DEV-06/evidence'):
  paths=json.loads(git('show',BASE+':'+folder+'/program_paths.json'))
  for path in paths:assert git('show',source+':'+path)==git('show',BASE+':'+path)
 out=a.output.resolve();assert not out.exists();out.mkdir(parents=True);guard=Guard();steps=[]
 env={k:v for k,v in os.environ.items()if not k.startswith(('CARGO_','RUSTUP_'))and k not in ('RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER')}
 cargo_home=Path.home()/'.cargo';rustup_home=Path.home()/'.rustup';env.update(PYTHONDONTWRITEBYTECODE='1',CARGO_HOME=str(cargo_home),RUSTUP_HOME=str(rustup_home),CARGO_INCREMENTAL='0');env['PATH']=str(cargo_home/'bin')+os.pathsep+env.get('PATH','')
 assert set(binding['artifact_paths'])==set(module('source_artifact_inventory',repo/HERE/'qualification/inventory.py').expected(repo))
 result={'status':'CHANGES_REQUIRED','source':source,'tree':tree,'workflow_sha':os.environ.get('GITHUB_SHA'),'run_id':os.environ.get('GITHUB_RUN_ID'),'run_attempt':os.environ.get('GITHUB_RUN_ATTEMPT'),'binding_sha256':hashlib.sha256(a.binding.read_bytes()).hexdigest(),'ready':False,'production_ready':False,'achieved_level':'NONE','audit_1':'PENDING','audit_2':'PENDING','merge':'NOT_MERGED','DEV08':'NOT_AUTHORIZED','steps':steps,'privacy_blocked':False}
 def run(id,argv,cwd=None,timeout=600,expected=0):
  started=datetime.now(timezone.utc).isoformat();clock=time.monotonic()
  try:r=subprocess.run(argv,cwd=cwd or out,env=env,capture_output=True,timeout=timeout)
  except subprocess.TimeoutExpired as error:r=subprocess.CompletedProcess(argv,124,error.stdout or b'',error.stderr or b'')
  for stream,data in [('stdout',r.stdout),('stderr',r.stderr)]:guard.persist(out/'logs'/(id+'.'+stream+'.txt'),data)
  steps.append({'id':id,'argv':argv,'started_at_UTC':started,'elapsed_seconds':round(time.monotonic()-clock,6),'actual_exit':r.returncode,'expected_exit':expected});assert r.returncode==expected,'SAFE_STEP_FAILED:'+id;return r.stdout
 try:
  run('legacy-import-preflight',[sys.executable,str(repo/HERE/'qualification/legacy_summary.py'),'--repo',str(repo),'--receipt',str(repo/'docs/development/DEV-05/CORRECTION-R1/evidence/final/RESULT.json')])
  run('rustup',['rustup','toolchain','install','1.85.0','--profile','minimal'])
  signing=out/'private-signing';run('signing-venv',[sys.executable,'-m','venv','--copies',str(signing)])
  requirements=json.loads((repo/'docs/development/DEV-06/evidence/test_requirements.json').read_bytes())
  python=signing/'bin/python';run('signing-dependencies',[str(python),'-m','pip','install',*[name+'=='+version for name,version in requirements['signing_dependencies'].items()]])
  run('image-pull',['docker','pull',module('exact_pg_environment',repo/HERE/'qualification/environment.py').IMAGE])
  # Existing final-mode legacy runner genuinely executes X7; old code unchanged.
  legacy_runner=repo/'docs/development/DEV-05/CORRECTION-R1/evidence/run_checks.py'
  run('legacy',[sys.executable,str(legacy_runner),'--repo',str(repo),'--source-sha',source,'--source-tree',tree,'--checker-sha',source,'--mode','final','--qualification-authorized','--output',str(out/'legacy'),'--cargo-home',str(cargo_home),'--rustup-home',str(rustup_home),'--signing-python',str(python)],timeout=7200)
  legacy=json.loads((out/'legacy/RESULT.json').read_bytes());assert legacy['status']=='S5_DEV05_R1_ENGINEERING_CHECKS_COMPLETE'
  result['legacy_counts']=json.loads(run('legacy-summary',[sys.executable,str(repo/HERE/'qualification/legacy_summary.py'),'--repo',str(repo),'--receipt',str(out/'legacy/RESULT.json')]))
  root=out/'legacy'/Path(*(['regression']*7))/'source';assert(root/'Cargo.toml').is_file();env['CARGO_TARGET_DIR']=str(root.parent/'target');cargo=['cargo','+1.85.0']
  run('clean-locked-release',cargo+['build','--workspace','--release','--locked'],cwd=root)
  raw=run('workspace-tests',cargo+['test','--workspace','--locked'],cwd=root);passed=[name.decode()for name in re.findall(rb'^test (\S+) \.\.\. ok$',raw,re.M)]
  def inventory(id,args):return re.findall(r'^(\S+): test$',run(id,cargo+['test','--workspace','--locked',*args,'--','--list'],cwd=root).decode(),re.M)
  default=inventory('default-inventory',[]);ignored= re.findall(r'^(\S+): test$',run('default-ignored',cargo+['test','--workspace','--locked','--','--ignored','--list'],cwd=root).decode(),re.M)
  feature=inventory('feature-inventory',['--features','dev07-isolated-harness']);feature_ignored=re.findall(r'^(\S+): test$',run('feature-ignored',cargo+['test','--workspace','--locked','--features','dev07-isolated-harness','--','--ignored','--list'],cwd=root).decode(),re.M)
  assert Counter(default)==Counter(binding['default_inventory'])and Counter(feature)==Counter(binding['feature_inventory']);assert Counter(passed)==Counter(default)-Counter(ignored)
  run('feature-release-denial',cargo+['check','-p','genezis-runtime','--release','--locked','--features','dev07-isolated-harness'],cwd=root,expected=101)
  assert b'dev07-isolated-harness is forbidden in non-debug builds'in(out/'logs/feature-release-denial.stderr.txt').read_bytes()
  prior=json.loads(git('show',BASE+':docs/development/DEV-06/evidence/final/RESULT.json'));assert len(prior['rust_tests']['ordinary_names'])==257 and not(Counter(prior['rust_tests']['ordinary_names'])-Counter(passed))
  assert not(Counter(binding['historical_dev07_inventory']['ordinary'])-Counter(passed))
  assert set(binding['historical_dev07_inventory']['ignored'])<=set(ignored)|set(feature_ignored)
  assert not(Counter(binding['historical_R1_inventory']['ordinary'])-Counter(passed))
  assert not(Counter(binding['historical_R2_inventory']['ordinary'])-Counter(passed))
  assert set(binding['historical_R2_inventory']['isolated_names'])==set(ignored)|set(feature_ignored)
  assert set(binding['historical_R1_inventory']['isolated_names'])<=set(ignored)|set(feature_ignored)
  result.update(ordinary_names=passed,default_inventory=default,default_ignored=ignored,feature_inventory=feature,feature_ignored=feature_ignored)
  def binary(id,target,extra=None):
   args=cargo+['test','-p','genezis-runtime',*(['--lib']if target=='genezis_runtime'else['--test',target]),*(extra or[]),'--no-run','--locked','--message-format=json'];raw=run(id,args,cwd=root);found=[json.loads(line)['executable']for line in raw.splitlines()if line.startswith(b'{')and json.loads(line).get('reason')=='compiler-artifact'and json.loads(line).get('executable')and json.loads(line).get('target',{}).get('name')==target];assert len(found)==1;return found[0]
  runtime=binary('integration-binary','dev06_config_runtime')
  run('real-secrets',[sys.executable,str(root/'docs/development/DEV-06/evidence/check_secret_environment.py'),'--runtime-binary',runtime,'--with-ttl','--output',str(out/'secrets')],timeout=180)
  clock=run('clock',['docker','run','--rm','--network','none','--read-only','genezis-dev05-s5-tools:bookworm','python3','-c',"from datetime import datetime,timezone;print(datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))"]).decode().strip()
  run('material',[str(python),str(root/'docs/development/DEV-05/fixtures/generate.py'),'--utc',clock,'--output',str(out/'private-startup-material')])
  run('startup',[sys.executable,str(root/'docs/development/DEV-06/evidence/startup_suite.py'),'--repo',str(root),'--runtime-binary',runtime,'--material',str(out/'private-startup-material/material.json'),'--output',str(out/'startup')])
  rb=binary('r2-binary-release','dev06_r2_release_binding');sb=binary('r2-binary-secret','dev06_r2_secret_port')
  run('r2-material',[str(python),str(root/'docs/development/DEV-06/evidence/r2_material.py'),'--material',str(out/'private-startup-material/material.json'),'--output',str(out/'private-r2-material.json')])
  run('r2-native',[sys.executable,str(root/'docs/development/DEV-06/evidence/r2_suite.py'),'--repo',str(root),'--release-binary',rb,'--secret-binary',sb,'--material',str(out/'private-r2-material.json'),'--output',str(out/'r2')])
  startup=json.loads((out/'startup/RESULT.json').read_bytes());secrets=json.loads((out/'secrets/RESULT.json').read_bytes());r2=json.loads((out/'r2/RESULT.json').read_bytes())
  assert startup['status']=='REAL_INSTALLED_STARTUP_CASES_COMPLETE'and len(startup['cases'])==5;assert secrets['real_ttl_60_seconds']=='PASS';assert r2['status']=='R2_REAL_INSTALLED_ACCEPTANCE_COMPLETE'and len(r2['cases'])==10
  q=module('old_35_matrix',root/'docs/development/DEV-06/evidence/qualification_matrix.py');rows=q.evaluate(root/'docs/development/DEV-06/fixtures/requirements.json',passed+['PRIVACY_GUARD','ALL209_AND_DISCOVERED_TESTS','LEGACY_COUNTS','SOURCE_TREE_VERIFIED'],startup,secrets)
  run('old-privacy-guard',[sys.executable,str(root/'docs/development/DEV-06/evidence/privacy_selfcheck.py')]);assert len(rows)==35 and all(row['actual']=='PASS'for row in rows)
  r2rows=module('old_14_matrix',root/'docs/development/DEV-06/evidence/r2_acceptance.py').evaluate_r2(r2,result['legacy_counts']);assert len(r2rows)==14
  guard.persist(out/'OLD_35_ROWS.json',(json.dumps(rows,indent=2)+'\n').encode());guard.persist(out/'OLD_14_ROWS.json',(json.dumps(r2rows,indent=2)+'\n').encode())
  native=binary('dev07-binary','dev07_postgres_real',['--features','dev07-isolated-harness']);lib=binary('s1-native-binary','genezis_runtime',['--features','dev07-isolated-harness'])
  cases=json.loads((root/HERE/'fixtures/cases.json').read_bytes());groups=[('postgres',[x['id']for x in cases if x['kind']not in ('expired','no_tls')])]+[(kind,[x['id']for x in cases if x['kind']==kind])for kind in ('expired','no_tls')]
  actual=[];cleanup=[]
  for name,ids in groups:
   run(name,[sys.executable,str(root/HERE/'qualification/suite.py'),'--repo',str(repo),'--binary',native,'--s1-binary',lib,'--core-binary',str(root.parent/'target/release/genezis-core'),'--signing-python',str(python),'--output',str(out/name),'--cases',*ids],timeout=3600)
   sub=json.loads((out/name/'RESULT.json').read_bytes());assert sub['tools_image_id']==legacy['clean_regression']['installed_CLI']['image_id'];assert sub['status']=='TARGETED_REAL_POSTGRES_CASES_COMPLETE_NOT_FULL_QUALIFICATION';actual+=sub['cases'];cleanup.append(json.loads((out/name/'CLEANUP.json').read_bytes())['status']=='CLEANUP_COMPLETE')
  assert {x['id']for x in actual}=={x['id']for x in cases}
  run('s2-operator',[sys.executable,str(root/HERE/'qualification/s2_operator.py'),'--repo',str(repo),'--binary',lib,'--output',str(out/'s2-operator')],timeout=300)
  assert json.loads((out/'s2-operator/RESULT.json').read_bytes())['status']=='S2_ACTUAL_OPERATOR_TEST_COMPLETE_NOT_TLS_ADMISSION'
  cleanup.append(json.loads((out/'s2-operator/CLEANUP.json').read_bytes())['status']=='CLEANUP_COMPLETE')
  r1binary=binary('r1-binary','dev07_r1_composition',['--features','dev07-isolated-harness'])
  run('r1',[sys.executable,str(root/'docs/development/DEV-07/CORRECTION-R1/qualification/r1_suite.py'),'--repo',str(repo),'--binary',r1binary,'--signing-python',str(python),'--output',str(out/'r1')],timeout=1800)
  from r1_collect import validate as r1_validate
  r1receipt=r1_validate(repo,out/'r1',source,tree)
  run('r1-selfcheck',[sys.executable,str(root/'docs/development/DEV-07/CORRECTION-R1/qualification/r1_collect.py'),'--repo',str(repo),'--output',str(out/'r1'),'--source',source,'--tree',tree,'--selfcheck'])
  r1rows=[dict(id=id,source=source,tree=tree,actual='PASS',actual_exit=0,definition=definition)for id,definition in binding['r1_requirements'].items()]
  guard.persist(out/'R1_REQUIREMENTS_RESULTS.json',(json.dumps(r1rows,indent=2)+'\n').encode())
  cleanup.append(json.loads((out/'r1/CLEANUP.json').read_bytes())['status']=='CLEANUP_COMPLETE');result['r1_actual_receipt']=r1receipt
  run('r1-operator',[sys.executable,str(root/'docs/development/DEV-07/CORRECTION-R1/qualification/r1_suite.py'),'--repo',str(repo),'--binary',lib,'--signing-python',str(python),'--output',str(out/'r1-operator'),'--operator-only'],timeout=600)
  from r1_collect import validate_operator
  result['r1_operator_receipt']=validate_operator(repo,out/'r1-operator',source,tree);cleanup.append(json.loads((out/'r1-operator/CLEANUP.json').read_bytes())['status']=='CLEANUP_COMPLETE')
  run('r2-admission',[sys.executable,str(root/'docs/development/DEV-07/CORRECTION-R2/qualification/r2_suite.py'),'--repo',str(repo),'--binary',r1binary,'--signing-python',str(python),'--output',str(out/'sql-admission-r2')],timeout=1800)
  from r2_collect import validate as r2_validate
  r2_admission=r2_validate(repo,out/'sql-admission-r2',source,tree);result['r2_admission_receipt']=r2_admission
  run('r2-admission-selfcheck',[sys.executable,str(root/'docs/development/DEV-07/CORRECTION-R2/qualification/r2_collect.py'),'--repo',str(repo),'--output',str(out/'sql-admission-r2'),'--source',source,'--tree',tree,'--selfcheck'])
  guard.persist(out/'R2_ADMISSION_REQUIREMENTS_RESULTS.json',(json.dumps([dict(id=id,source=source,tree=tree,actual='PASS',actual_exit=0,definition=definition)for id,definition in binding['r2_admission_requirements'].items()],indent=2)+'\n').encode());cleanup.append(json.loads((out/'sql-admission-r2/CLEANUP.json').read_bytes())['status']=='CLEANUP_COMPLETE')
  guard.persist(out/'COLUMN_BUDGET_REQUIREMENTS_RESULTS.json',(json.dumps([dict(id=id,source=source,tree=tree,actual='PASS',actual_exit=0,definition=definition)for id,definition in binding['column_budget_requirements'].items()],indent=2)+'\n').encode())
  from receipts import isolated_counts
  executed=isolated_counts(out)
  assert set(executed)==set(ignored)|set(feature_ignored)
  assert dict(Counter(executed)-Counter(r2_admission['isolated_name_executions']))==binding['historical_R1_inventory']['isolated_name_executions']
  assert dict(Counter(executed)-Counter(r2_admission['column_budget_name_executions']))==binding['historical_R2_inventory']['isolated_name_executions']
  result.update(isolated_name_executions=executed,historical_isolated_invocations=sum(executed[name]for name in requirements['isolated_tests'])+sum(executed[name]for name in requirements['r2_isolated_tests'].values()),old_A_N_rows=35,old_R2_rows=14,cleanup_complete=all(cleanup))
  actual_rows=[{'id':x['id'],'group':x['group'],'scope':'actual isolated SQL/production API; no installation authority','normative_source':binding['requirements'][x['id']]['norm'],'expected':binding['requirements'][x['id']]['expected'],'actual':'PASS','actual_exit':0,'evidence':binding['requirements'][x['id']]['evidence'],'source':source,'tree':tree,'imitations':['synthetic certificates/credentials/signed test release; real PG16.8']}for x in actual]
  actual_rows+=[{'id':id,'group':row['group'],'normative_source':row['norm'],'scope':'actual locked source/build/regression','expected':row['expected'],'actual':'PASS','actual_exit':0,'evidence':row['evidence'],'source':source,'tree':tree,'imitations':[]}for id,row in binding['requirements'].items()if row['group']in ('A','R')]
  assert {x['group']for x in actual_rows}==set('ABCDEFGHIJKLMNOPQR');guard.persist(out/'REQUIREMENTS_RESULTS.json',(json.dumps(actual_rows,indent=2)+'\n').encode())
  source_rows=[]
  for raw in git('ls-tree','-r','-z',source).split(b'\0'):
   if raw:
    meta,path=raw.split(b'\t');mode,kind,oid=meta.decode().split();name=path.decode();file=root/name;assert kind=='blob'and stat.S_ISREG(file.lstat().st_mode)and stat.S_IMODE(file.stat().st_mode)==(0o755 if mode=='100755'else 0o644);data=file.read_bytes();assert hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid;source_rows.append(dict(path=name,mode=mode,type=kind,git_blob=oid,sha256=hashlib.sha256(data).hexdigest()))
  guard.persist(out/'SOURCE_INPUTS.json',(json.dumps(source_rows,indent=2)+'\n').encode());result['status']='DEV07_ENGINEERING_CHECKS_COMPLETE'
 except Exception as error:result.update(failure_class=type(error).__name__,privacy_blocked=type(error).__name__=='PrivateOutputBlocked')
 finally:
  if not(out/'COLUMN_BUDGET_REQUIREMENTS_RESULTS.json').exists():
   guard.persist(out/'COLUMN_BUDGET_REQUIREMENTS_RESULTS.json',(json.dumps([dict(id=id,source=source,tree=tree,actual='NOT_RUN',actual_exit=None)for id in binding['column_budget_requirements']],indent=2)+'\n').encode())
  if not(out/'R2_ADMISSION_REQUIREMENTS_RESULTS.json').exists():
   guard.persist(out/'R2_ADMISSION_REQUIREMENTS_RESULTS.json',(json.dumps([dict(id=id,source=source,tree=tree,actual='NOT_RUN',actual_exit=None)for id in binding['r2_admission_requirements']],indent=2)+'\n').encode())
  if not(out/'R1_REQUIREMENTS_RESULTS.json').exists():
   guard.persist(out/'R1_REQUIREMENTS_RESULTS.json',(json.dumps([dict(id=id,source=source,tree=tree,actual='NOT_RUN',actual_exit=None)for id in binding['r1_requirements']],indent=2)+'\n').encode())
  if not(out/'REQUIREMENTS_RESULTS.json').exists():
   pending=[dict(id=id,group=row['group'],actual='NOT_RUN',actual_exit=None,source=source,tree=tree,reason='qualification incomplete; inspect guarded completed steps',evidence=row['evidence'])for id,row in binding['requirements'].items()]
   guard.persist(out/'REQUIREMENTS_RESULTS.json',(json.dumps(pending,indent=2)+'\n').encode())
  hashes={};missing=[]
  for path in binding['artifact_paths']:
   if path=='RESULT.json':continue
   file=out/path
   if not file.is_file():result['status']='CHANGES_REQUIRED';missing.append(path);continue
   data=file.read_bytes();guard.inspect(data);hashes[path]=hashlib.sha256(data).hexdigest()
  result['missing_outputs']=missing;result['output_hashes']=hashes;guard.persist(out/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode())
 print(json.dumps({'status':result['status'],'source':source,'ready':False}));return result['status']!='DEV07_ENGINEERING_CHECKS_COMPLETE'
if __name__=='__main__':raise SystemExit(main())
