"""One Chief-frozen full run: unchanged regression API, actual new native paths, guarded delivery."""
import argparse,hashlib,json,os,re,shutil,subprocess,sys,tempfile,time
from datetime import datetime,timezone
from pathlib import Path
import sys;sys.dont_write_bytecode=True
from dev08_common import *
def preflight(repo,binding):
 assert __debug__ and binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'
 source=binding['source'];assert git(repo,'rev-parse','HEAD').decode().strip()==source and source_tree(repo,source)==binding['tree']
 assert not git(repo,'diff','--name-only')and not git(repo,'diff','--cached','--name-only')and not git(repo,'ls-files','--others','--exclude-standard')
 assert binding['native_tamper_controls']==native_tamper_controls()
 assert binding['old_program_sha256']==old_pins(repo,source)and binding['new_program_sha256']==new_pins(repo,source)
 from collections import Counter
 base=baseline(repo);assert Counter(binding['feature_ignored'])==Counter(base['isolated_names'])and not(Counter(binding['default_ignored'])-Counter(base['isolated_names']))
 expected_extra=sorted(((Counter(binding['regression_binding']['feature_inventory'])-Counter(binding['feature_ignored']))-(Counter(binding['regression_binding']['default_inventory'])-Counter(binding['default_ignored']))).elements());assert binding['feature_only_ordinary']==expected_extra
 child=binding['regression_binding'];assert child['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'and child['source']==source and child['tree']==binding['tree']and child['program_sha256']==binding['old_program_sha256']
 from dev08_inventory import full_paths,definitions
 from dev08_native_facts import cases
 assert binding['artifact_paths']==full_paths(repo,child['artifact_paths'],binding['feature_only_ordinary'])and binding['requirements']==definitions(repo)
 assert len(binding['native_case_ids'])==len(set(binding['native_case_ids']))and set(binding['native_case_ids'])=={c['id']for c in cases(repo)}
 for path in [DEV08/'API_SEAMS.md',DEV08/'OWNERSHIP.md',DEV08/'CRITERIA.md',DEV08/'REQUIREMENTS_MATRIX.md',DEV08/'ENGINEER_PROMPT.txt',DEV08/'qualification/dev08_native_driver.py',DEV08/'qualification/dev08_native_facts.py','crates/runtime/tests/dev08_transaction_real.rs','crates/runtime/src/postgres/unit_of_work.rs','crates/runtime/src/postgres/unit_of_work/isolated.rs','crates/runtime/src/postgres/record_version.rs','crates/runtime/src/postgres/cas.rs','crates/runtime/src/postgres/idempotency.rs','crates/runtime/src/postgres/transaction_audit.rs']:
  assert (repo/path).is_file()and Path(path).as_posix()in binding['new_program_sha256'],'MISSING_NATIVE_IMPLEMENTATION'
 return child

def main(repo,binding_path,out):
 b=json.loads(binding_path.read_bytes());child=preflight(repo,b);assert not out.exists();out.mkdir(parents=True)
 sys.path.insert(0,str(repo/OLD));from privacy import Guard
 guard=Guard();steps=[];result=dict(status='CHANGES_REQUIRED',source=b['source'],tree=b['tree'],control_sha256=hashlib.sha256(binding_path.read_bytes()).hexdigest(),workflow_sha=os.environ.get('GITHUB_SHA'),ready=False,production_ready=False,achieved_level='NONE',steps=steps)
 temporary=None;temporary_path=None
 def persist(p,data):guard.persist(out/p,data)
 def js(p,v):persist(p,(json.dumps(v,indent=2)+'\n').encode())
 def run(id,argv,env=None,expected=0,timeout=10800):
  start=datetime.now(timezone.utc).isoformat();clock=time.monotonic()
  try:p=subprocess.run(argv,cwd=repo,env=env,capture_output=True,timeout=timeout)
  except subprocess.TimeoutExpired as e:p=subprocess.CompletedProcess(argv,124,e.stdout or b'',e.stderr or b'')
  persist('logs/'+id+'.stdout.txt',p.stdout);persist('logs/'+id+'.stderr.txt',p.stderr);steps.append(dict(id=id,argv=argv,actual_exit=p.returncode,expected_exit=expected,started_utc=start,duration_seconds=time.monotonic()-clock));assert p.returncode==expected,'SAFE_STEP_FAILED:'+id
  return p.stdout,p.stderr
 try:
  temporary=tempfile.TemporaryDirectory(prefix='dev08-private-full-');temporary_path=Path(temporary.name);control=temporary_path/'regression-binding.json';control.write_text(json.dumps(child))
  # Old working tree/venv/material/binaries remain private; copy only its verified finite allowlist.
  oldworking=temporary_path/'regression-working';argv=[sys.executable,str(repo/OLD/'run.py'),'--repo',str(repo),'--binding',str(control),'--output',str(oldworking),'--qualification-authorized']
  # Old runner logs are intentionally NOT added as new unbounded files; actual command/exit is retained.
  run('old-regression',argv,timeout=10800)
  old_module(repo,'dev08_retained_collect','collect.py').validate(repo,oldworking,child)
  for path in child['artifact_paths']:f=oldworking/path;assert f.is_file()and not f.is_symlink();guard.persist(out/'regression'/path,f.read_bytes())
  # Compile from the real exact source; new cfg only selects the owned new native integration target.
  env={k:v for k,v in os.environ.items()if k not in ('RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER','RUSTDOCFLAGS','PYTHONOPTIMIZE','PYTHONPATH')};env.update(CARGO_HOME=str(Path.home()/'.cargo'),RUSTUP_HOME=str(Path.home()/'.rustup'),CARGO_TARGET_DIR=str(temporary_path/'native-target'),RUSTFLAGS='--cfg dev08_real_qualification --check-cfg=cfg(dev08_real_qualification)',PYTHONDONTWRITEBYTECODE='1');env.pop('PYTHONOPTIMIZE',None)
  raw,_=run('native-build',['cargo','+1.85.0','test','-p','genezis-runtime','--test','dev08_transaction_real','--features','dev07-isolated-harness','--no-run','--locked','--message-format=json'],env=env,timeout=1800)
  artifacts=[json.loads(line)for line in raw.splitlines()if line.startswith(b'{')];binary=[v['executable']for v in artifacts if v.get('executable')and v['target']['name']=='dev08_transaction_real'];assert len(binary)==1
  result['native_binary_sha256']=hashlib.sha256(Path(binary[0]).read_bytes()).hexdigest()
  lib=[v for v in artifacts if v.get('reason')=='compiler-artifact'and v['target']['name']=='genezis_runtime'and 'lib'in v['target']['kind']];assert len(lib)==1;rlibs=[f for f in lib[0]['filenames']if f.endswith('.rlib')];assert len(rlibs)==1
  feature_receipts=[]
  for index,name in enumerate(b['feature_only_ordinary']):
   stdout,stderr=run('feature-unit-'+str(index),['cargo','+1.85.0','test','-p','genezis-runtime','--lib','--locked','--features','dev07-isolated-harness',name,'--','--exact','--nocapture'],env=env,timeout=1800)
   names=re.findall(rb'^test (\S+) \.\.\. ok$',stdout,re.M);assert names==[name.encode()]
   feature_receipts.append(dict(name=name,actual_exit=0,passed=1))
  js('FEATURE_ORDINARY_RECEIPT.json',feature_receipts)
  private_receipts=[]
  for label,name in [('uow','UnitOfWork'),('binding','TransactionBinding')]:
   source=temporary_path/(label+'.rs');source.write_bytes((repo/DEV08/('fixtures/private_'+label+'.rs')).read_bytes())
   stdout,stderr=run('private-'+label,['rustup','run','1.85.0','rustc','--edition=2021',str(source),'--extern','genezis_runtime='+rlibs[0],'-L','dependency='+str(Path(rlibs[0]).parent),'--out-dir',str(temporary_path)],expected=1,timeout=60);assert b'E0603'in stderr and b'private'in stderr;private_receipts.append(dict(type=name,actual_exit=1,error='E0603'))
  js('PRIVATE_API_RECEIPT.json',dict(status='PRIVATE_STORAGE_BOUNDARY_REJECTED',probes=private_receipts))
  run('native-driver',[sys.executable,str(repo/DEV08/'qualification/dev08_native_driver.py'),'--repo',str(repo),'--binary',binary[0],'--output',str(out/'native')],timeout=1800)
  legacy=json.loads((out/'regression/legacy/RESULT.json').read_bytes());native_result=json.loads((out/'native/RESULT.json').read_bytes());assert native_result['tools_image_id']==legacy['clean_regression']['installed_CLI']['image_id']
  from dev08_native_facts import validate as validate_native
  receipt=validate_native(repo,out/'native',b);assert json.loads((out/'native/RESULT.json').read_bytes())['native_binary_sha256']==result['native_binary_sha256'];js('NATIVE_RECEIPT.json',receipt)
  selfcheck_stdout,_=run('native-selfcheck',[sys.executable,str(repo/DEV08/'qualification/dev08_selfcheck.py'),'--repo',str(repo),'--output',str(out/'native')],timeout=300)
  verify_native_selfcheck(json.loads(selfcheck_stdout),b['native_tamper_controls'])
  # Exact prior per-name counters remain separate from new native execution counts.
  oldresult=json.loads((out/'regression/RESULT.json').read_bytes());baseline_input=baseline(repo);assert oldresult['isolated_name_executions']==baseline_input['isolated_name_executions']
  from collections import Counter
  result.update(status='DEV08_ENGINEERING_CHECKS_COMPLETE',old_isolated_name_executions=oldresult['isolated_name_executions'],new_isolated_name_executions=receipt['isolated_name_executions'],isolated_name_executions=dict(Counter(oldresult['isolated_name_executions'])+Counter(receipt['isolated_name_executions'])),ordinary_names=oldresult['ordinary_names']+b['feature_only_ordinary'])
 except Exception as error:
  result.update(failure_class=type(error).__name__,privacy_blocked=type(error).__name__=='PrivateOutputBlocked')
  # Preserve only finite guarded child evidence even on failure, never scratch material.
  if 'oldworking'in locals()and oldworking.exists():
   for path in child['artifact_paths']:
    f=oldworking/path
    if f.is_file()and not f.is_symlink():guard.persist(out/'regression'/path,f.read_bytes())
 finally:
  if temporary is not None:temporary.cleanup()
  oldclean=(out/'regression/RESULT.json').is_file()and json.loads((out/'regression/RESULT.json').read_bytes()).get('cleanup_complete')is True
  nativeclean=(out/'native/CLEANUP.json').is_file()and json.loads((out/'native/CLEANUP.json').read_bytes()).get('status')=='CLEANUP_COMPLETE'
  clean=dict(status='CLEANUP_COMPLETE'if oldclean and nativeclean and temporary_path is not None and not temporary_path.exists()else'CLEANUP_INCOMPLETE',private_staging_absent=temporary_path is not None and not temporary_path.exists(),residual_resources=[]if oldclean and nativeclean else['incomplete-child-cleanup-evidence'])
  js('CLEANUP.json',clean);js('commands.json',steps)
  success=result['status']=='DEV08_ENGINEERING_CHECKS_COMPLETE'and clean['status']=='CLEANUP_COMPLETE'
  if not success:result['status']='CHANGES_REQUIRED'
  rows=[dict(id=id,source=b['source'],tree=b['tree'],actual='PASS'if success else'NOT_RUN',actual_exit=0 if success else None,**definition)for id,definition in b['requirements'].items()];js('REQUIREMENTS_RESULTS.json',rows)
  hashes={};missing=[]
  for path in b['artifact_paths']:
   if path=='RESULT.json':continue
   file=out/path
   if not file.is_file():missing.append(path);continue
   guard.inspect(file.read_bytes());hashes[path]=hashlib.sha256(file.read_bytes()).hexdigest()
  if missing:result['status']='CHANGES_REQUIRED'
  result.update(output_hashes=hashes,missing_outputs=missing);js('RESULT.json',result)
 print(json.dumps({'status':result['status'],'source':b['source'],'ready':False}));return result['status']!='DEV08_ENGINEERING_CHECKS_COMPLETE'
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binding','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args();assert a.qualification_authorized;raise SystemExit(main(a.repo.resolve(),a.binding,a.output))
