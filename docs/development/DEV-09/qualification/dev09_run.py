"""One Chief-frozen additive run; old DEV08 semantics remain unchanged and explicit."""
import sys;sys.dont_write_bytecode=True
import argparse,json,os,re,subprocess,sys,tempfile,time
from pathlib import Path
from dev09_common import *
from dev09_binding import validate_binding
from dev09_dev08_adapter import collect as old_collect,receipt
from dev09_native_facts import validate as native_validate
from dev09_inventory import parse_inventory
from dev09_diagnostics import summary
failure_context=dict(step="preflight",exit_code=None)

def preflight(repo,binding):
 assert __debug__;repo=repo.resolve();validate_binding(repo,binding)
 assert git(repo,'rev-parse','HEAD').decode().strip()==binding['source']
 for args in [('diff','--name-only'),('diff','--cached','--name-only'),('ls-files','--others','--exclude-standard')]:assert not git(repo,*args),'DIRTY_SOURCE'
 for p in [ROOT/'API_SEAMS.md','crates/runtime/tests/dev09_dispatch_real.rs','.github/workflows/dev09-qualification.yml']:assert (repo/p).is_file()and str(p)in binding['new_program_sha256']
 return repo

def main(repo,binding_path,out):
 binding=json.loads(binding_path.read_bytes());repo=preflight(repo,binding);assert not out.exists();out.mkdir(parents=True)
 sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'));from privacy import Guard
 guard=Guard();steps=[];result=dict(status='PARTIAL',source=binding['source'],tree=binding['tree'],control_sha256=sha(binding_path.read_bytes()),workflow_sha=os.environ.get('GITHUB_SHA'),run_id=os.environ.get('GITHUB_RUN_ID'),run_attempt=os.environ.get('GITHUB_RUN_ATTEMPT'),ready=False,production_ready=False,achieved_level='NONE',steps=steps)
 def js(path,value):guard.persist(out/path,(json.dumps(value,indent=2)+'\n').encode())
 def run(id,argv,env=None,timeout=1800):
  failure_context.update(step=id,exit_code=None)
  started=time.monotonic()
  try:p=subprocess.run(argv,cwd=repo,env=env,capture_output=True,timeout=timeout)
  except subprocess.TimeoutExpired as e:p=subprocess.CompletedProcess(argv,124,e.stdout or b'',e.stderr or b'')
  failure_context['exit_code']=p.returncode
  steps.append(dict(id=id,argv=argv,actual_exit=p.returncode,duration_seconds=time.monotonic()-started))
  for stream,data in [('stdout',p.stdout),('stderr',p.stderr)]:guard.persist(out/'logs'/(id+'.'+stream+'.txt'),data)
  assert p.returncode==0,'STEP_FAILED:'+id
  failure_context.update(step="postprocess",exit_code=None)
  return p.stdout
 temporary=None;private=None
 try:
  temporary=tempfile.TemporaryDirectory(prefix='dev09-private-full-');private=Path(temporary.name)
  child=private/'dev08-binding.json';child.write_text(json.dumps(binding['regression_binding']))
  run('dev08-regression',[sys.executable,str(repo/ROOT/'qualification/dev09_dev08_adapter.py'),'run','--repo',str(repo),'--binding',str(child),'--output',str(out/'regression'),'--qualification-authorized'],timeout=10800)
  old,proof=old_collect(repo,out/'regression',binding['regression_binding']);assert proof==binding['adapter_receipt'];js('ADAPTER_RECEIPT.json',proof)
  env={k:v for k,v in os.environ.items()if k not in ('RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER','PYTHONOPTIMIZE','PYTHONPATH')}
  env.update(CARGO_HOME=str(Path.home()/'.cargo'),RUSTUP_HOME=str(Path.home()/'.rustup'),CARGO_TARGET_DIR=str(private/'native-target'),RUSTFLAGS='--cfg dev09_real_qualification --check-cfg=cfg(dev09_real_qualification)',PYTHONDONTWRITEBYTECODE='1')
  env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env.get('PATH','')
  raw=run('locked-build',['cargo','+1.85.0','test','-p','genezis-runtime','--test','dev09_dispatch_real','--features','dev07-isolated-harness','--locked','--no-run','--message-format=json'],env=env)
  artifacts=[json.loads(line)for line in raw.splitlines()if line.startswith(b'{')];binaries=[v['executable']for v in artifacts if v.get('reason')=='compiler-artifact'and v.get('executable')and v['target']['name']=='dev09_dispatch_real'];assert len(binaries)==1
  binary=Path(binaries[0]);listings=[]
  for ignored in [False,True]:
   p=subprocess.run([str(binary),'--list','--format','terse']+(['--ignored']if ignored else []),capture_output=True,timeout=60);assert p.returncode==0
   counter=parse_inventory(p.stdout);assert counter==binding['inventories']['profiles']['native']['ignored_counter'if ignored else'counter']
   listings.append(dict(ignored=ignored,counter=counter,actual_exit=0,stdout=p.stdout.decode(),stderr=p.stderr.decode()))
  module_stdout=run('new-module-tests',['cargo','+1.85.0','test','-p','genezis-runtime','--lib','--features','dev07-isolated-harness','--locked','command_dispatch::','--','--test-threads=1','--nocapture'],env=env)
  from collections import Counter
  module_names=re.findall(rb'^test (\S+) \.\.\. ok$',module_stdout,re.M);assert dict(Counter(n.decode()for n in module_names))=={n:c for n,c in binding['inventories']['profiles']['module']['counter'].items()if n.startswith('command_dispatch::')}
  libs=[v for v in artifacts if v.get('reason')=='compiler-artifact'and v['target']['name']=='genezis_runtime'and 'lib'in v['target']['kind']];assert len(libs)==1
  rlibs=[Path(f)for f in libs[0]['filenames']if f.endswith('.rlib')];assert len(rlibs)==1
  from dev09_private_api import run as private_api
  js('PRIVATE_API_RECEIPT.json',private_api(repo,rlibs[0],guard,out))
  js('INVENTORY.json',dict(source=binding['source'],tree=binding['tree'],binary_sha256=sha(binary.read_bytes()),listings=listings))
  run('dev09-native',[sys.executable,str(repo/ROOT/'qualification/dev09_native_driver.py'),'--repo',str(repo),'--binary',str(binary),'--output',str(out/'native')],timeout=2400)
  native=native_validate(repo,out/'native',binding);js('NATIVE_RECEIPT.json',native)
  from dev09_native_selfcheck import selfcheck as native_selfcheck
  js('NATIVE_SELF_CHECK.json',native_selfcheck(repo,out/'native',binding))
  # Final independent semantic collector constructs requirement rows only after
  # checking each case/retained package. No producer-created PASS is authority.
  from dev09_collect import requirement_rows
  js('REQUIREMENTS_RESULTS.json',requirement_rows(repo,out,binding))
  js('SOURCE_DIFF_VERIFICATION.json',dict(source=binding['source'],tree=source_tree(repo,binding['source']),consumed_sha256=source_pins(repo,binding['source']),delivery_commit_status='NOT_CREATED_YET',h8_preserved=True))
  result['status']='DEV09_ENGINEERING_EXECUTION_COMPLETE_PENDING_DELIVERY'
 except Exception as error:
  result.update(failure_class=type(error).__name__,privacy_blocked=type(error).__name__=='PrivateOutputBlocked')
  summary(**failure_context,error=error,missing=sum(not(out/p).is_file() for p in binding['artifact_paths']))
 finally:
  if temporary is not None:temporary.cleanup()
  regression_clean=(out/'regression/CLEANUP.json').is_file()and read(out,'regression/CLEANUP.json').get('status')=='CLEANUP_COMPLETE'
  native_clean=(out/'native/CLEANUP.json').is_file()and read(out,'native/CLEANUP.json').get('status')=='CLEANUP_COMPLETE'
  js('CLEANUP.json',dict(status='CLEANUP_COMPLETE'if regression_clean and native_clean and private is not None and not private.exists()else'CLEANUP_INCOMPLETE',private_staging_absent=private is not None and not private.exists(),retained_regression=regression_clean,native=native_clean))
  js('commands.json',steps)
  # Selfcheck is a read-only copied-package stage performed after the first complete
  # manifest; final collector verifies its exact named receipt independently.
  result.update(missing_outputs=[p for p in binding['artifact_paths']if p not in ('RESULT.json','SELF_CHECK.json')and not(out/p).is_file()],output_hashes={p:sha((out/p).read_bytes())for p in binding['artifact_paths']if p not in ('RESULT.json','SELF_CHECK.json')and(out/p).is_file()})
  js('RESULT.json',result)
 if result['status']=='DEV09_ENGINEERING_EXECUTION_COMPLETE_PENDING_DELIVERY'and not result['missing_outputs']:
  from dev09_selfcheck import selfcheck
  js('SELF_CHECK.json',selfcheck(repo,out,binding))
  result['output_hashes']['SELF_CHECK.json']=sha((out/'SELF_CHECK.json').read_bytes());js('RESULT.json',result)
 else:return 1
 from dev09_collect import validate
 validate(repo,out,binding);return 0
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binding','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 try:
  assert a.qualification_authorized;code=main(a.repo.resolve(),a.binding,a.output)
 except Exception as error:
  summary(**failure_context,error=error);code=1
 raise SystemExit(code)
