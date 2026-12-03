"""Single actual Source10 execution. Full authority comes only from frozen external control."""
import sys;sys.dont_write_bytecode=True
import argparse,json,os,re,subprocess,tempfile,time
from pathlib import Path
from reporting import require,Guard,encoded,digest,regular_bytes
from dev10_source import ROOT,clean
from dev10_control import validate as validate_binding
from dev10_diagnostics import failure
from dev10_dev09_adapter import collect as old_collect

def run(repo,binding_path,output):
 os.environ['PYTHONDONTWRITEBYTECODE']='1';binding=json.loads(binding_path.read_bytes());validate_binding(repo,binding)
 require(not output.exists()and not output.is_symlink(),'OUTPUT_EXISTS');output.mkdir(parents=True)
 guard=Guard();steps=[];failed=None;current='preflight';exit_code=None;private=None
 result=dict(schema='DEV10_FULL_RESULT_V1',status='PARTIAL',source=binding['source'],tree=binding['tree'],binding_sha256=digest(encoded(binding)),steps=steps,ready=False,production_ready=False,achieved_level='NONE')
 def js(path,value):guard.persist(output/path,encoded(value))
 def execute(id,argv,env=None,timeout=1800):
  nonlocal current,exit_code,failed
  current=id;exit_code=None;start=time.monotonic()
  try:p=subprocess.run(argv,cwd=repo,env=env,capture_output=True,timeout=timeout)
  except subprocess.TimeoutExpired as e:p=subprocess.CompletedProcess(argv,124,e.stdout or b'',e.stderr or b'')
  exit_code=p.returncode;steps.append(dict(id=id,argv=argv,actual_exit=p.returncode,duration_seconds=time.monotonic()-start))
  try:
   guard.persist(output/('logs/'+id+'.stdout.txt'),p.stdout);guard.persist(output/('logs/'+id+'.stderr.txt'),p.stderr)
   require(p.returncode==0,'STEP_FAILED')
  except Exception as error:
   if failed is None:failed=failure(current,exit_code,error)
   raise
  current='postprocess';exit_code=None;return p.stdout
 try:
  with tempfile.TemporaryDirectory(prefix='dev10-actual-private-')as tmp:
   private=Path(tmp);oldbinding=private/'dev09-binding.json';oldbinding.write_bytes(encoded(binding['regression_binding']));reviewed=private/'reviewed.json';reviewed.write_bytes(encoded(binding['reviewed_delta']))
   execute('dev09-body',[sys.executable,str(repo/ROOT/'qualification/dev10_dev09_adapter.py'),'run','--repo',str(repo),'--binding',str(oldbinding),'--reviewed-delta',str(reviewed),'--output',str(output/'regression'),'--qualification-authorized'],timeout=10800)
   compact,adapter=old_collect(repo,output/'regression',binding['regression_binding'],binding['reviewed_delta']);require(adapter==binding['adapter_receipt'],'ADAPTER');js('ADAPTER_RECEIPT.json',adapter)
   env={k:v for k,v in os.environ.items()if k not in ('PYTHONOPTIMIZE','PYTHONPATH','RUSTFLAGS','RUSTDOCFLAGS','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER')}
   env.update(CARGO_TARGET_DIR=str(private/'target'),PYTHONDONTWRITEBYTECODE='1',RUSTFLAGS='--cfg dev10_real_qualification --check-cfg=cfg(dev10_real_qualification)')
   build=execute('locked-build',['cargo','+1.85.0','test','-p','genezis-runtime','--test','dev10_identity_real','--features','dev07-isolated-harness','--locked','--no-run','--message-format=json'],env)
   artifacts=[json.loads(line)for line in build.splitlines()if line.startswith(b'{')];binaries=[v['executable']for v in artifacts if v.get('reason')=='compiler-artifact'and v.get('executable')and v['target']['name']=='dev10_identity_real'];require(len(binaries)==1,'NATIVE_BINARY')
   execute('identity-module',['cargo','+1.85.0','test','-p','genezis-runtime','--lib','--features','dev07-isolated-harness','--locked','identity::','--','--test-threads=1','--nocapture'],env)
   build_record=private/'native-build.json';build_record.write_bytes(encoded(dict(source=binding['source'],tree=binding['tree'],actual_exit=0,argv=steps[-2]['argv'],binaries=[dict(path=binaries[0],sha256=digest(Path(binaries[0]).read_bytes()))],pins={p:h for p,h in binding['program_sha256'].items()if p.startswith('crates/')or p in {'Cargo.toml','Cargo.lock','rust-toolchain.toml'}},selected_environment={k:env[k]for k in ('CARGO_TARGET_DIR','RUSTFLAGS')})))
   native=execute('dev10-native',[sys.executable,str(repo/ROOT/'qualification/dev10_native_suite.py'),'--repo',str(repo),'--binding',str(binding_path),'--binary',binaries[0],'--build-record',str(build_record),'--output',str(output/'native'),'--qualification-authorized'],env,timeout=7200)
   # Actual S5 driver/observer contract must be published before this target can
   # freeze; raw facts are independently validated, never a success probe bool.
   from dev10_collect import observations
   js('NATIVE_RECEIPT.json',observations(repo,output,binding))
  native_clean=json.loads(regular_bytes(output,'native/CLEANUP.json'));old_clean=json.loads(regular_bytes(output,'regression/CLEANUP.json'))
  js('CLEANUP.json',dict(status='CLEANUP_COMPLETE'if native_clean['status']=='CLEANUP_COMPLETE'and old_clean['status']=='CLEANUP_COMPLETE'and not private.exists()else'CLEANUP_INCOMPLETE',private_absent=not private.exists(),regression_complete=old_clean['status']=='CLEANUP_COMPLETE',native_complete=native_clean['status']=='CLEANUP_COMPLETE'))
  js('commands.json',steps)
  js('SOURCE_DIFF_VERIFICATION.json',dict(source=binding['source'],tree=binding['tree'],input_inventory_sha256=digest(encoded(binding['input_inventory'])),reviewed_delta=binding['reviewed_delta'],delivery='NOT_RUN'))
  from dev10_collect import semantic
  semantic(repo,output,binding)
  # Subject-labelled rows become PASS only after unchanged old validator and the
  # exact native semantic observer both accepted actual new execution bytes.
  js('REQUIREMENTS_RESULTS.json',[dict(id=id,status='NOT_RUN'if id=='DEV10-S'else'PASS',actual_exit=None if id=='DEV10-S'else 0,execution_source=binding['source'])for id in binding['criteria']])
  from dev10_selfcheck import receipt
  js('SELF_CHECK.json',receipt());result['status']='EXECUTION_COMPLETE_PENDING_DELIVERY'
 except Exception as error:
  if failed is None:failed=failure(current,exit_code,error)
  result['failure']=failed;print(json.dumps(failed),flush=True)
 finally:
  # First failure is retained, even if postprocess itself fails. No unchecked
  # exception text/argv/private data is printed in diagnostics.
  try:
   js('commands.json',steps)
   result['missing']=[p for p in binding['artifact_paths']if p!='RESULT.json'and not(output/p).is_file()]
   result['hashes']={}
   for p in binding['artifact_paths']:
    if p!='RESULT.json'and(output/p).is_file():
     data=regular_bytes(output,p);guard.inspect(data);result['hashes'][p]=digest(data)
   js('RESULT.json',result)
  except Exception as error:
   if failed is None:failed=failure('postprocess',None,error)
   print(json.dumps(failed),flush=True)
 if failed is not None or result['missing']:return 1
 try:
  from dev10_collect import validate
  from dev10_selfcheck import check
  js('SELF_CHECK.json',check(output,binding));result['hashes']['SELF_CHECK.json']=digest(regular_bytes(output,'SELF_CHECK.json'));js('RESULT.json',result)
  validate(repo,output,binding);clean(repo,binding['source']);return 0
 except Exception as error:
  result['status']='PARTIAL';result['failure']=failure('postprocess',None,error)
  print(json.dumps(result['failure']),flush=True)
  try:js('RESULT.json',result)
  except Exception:pass
  return 1
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binding','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 try:require(a.qualification_authorized,'NOT_AUTHORIZED');code=run(a.repo.resolve(),a.binding,a.output)
 except Exception as e:print(json.dumps(failure('preflight',None,e)));code=1
 raise SystemExit(code)
