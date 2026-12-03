"""Synthetic utility faults only; no product/native/legacy test execution."""
import sys;sys.dont_write_bytecode=True
import contextlib,hashlib,io,json,os,tempfile,subprocess
from pathlib import Path
REPO=Path(__file__).resolve().parents[4]
sys.path.insert(0,str(REPO/'docs/development/DEV-09/qualification'))
from dev09_diagnostics import publish,guard_for,summary
from dev09_collect import verify_outputs

def main():
 checks=[];allowed=['logs/step.stdout.txt','RESULT.json','missing.json'];meta=dict(source='1'*40,tree='2'*40,control='3'*40,run='123',attempt='2')
 with tempfile.TemporaryDirectory(prefix='int05-synthetic-') as tmp:
  root=Path(tmp)
  def case(name,mutate=None,reason='FINITE_PARTIAL_PRESERVED',stage='runner'):
   folder=root/name;out=folder/'actual';out.mkdir(parents=True);(out/'logs').mkdir();(out/allowed[0]).write_bytes(b'synthetic safe output\n')
   (out/'RESULT.json').write_text(json.dumps(dict(status='PARTIAL',ready=False,production_ready=False,achieved_level='NONE')))
   if mutate:mutate(out)
   dest=folder/'published';m=publish(out,dest,allowed,meta,guard_for(REPO),stage)
   assert m['status']=='PARTIAL' and not m['ready'] and not m['production_ready'] and m['achieved_level']=='NONE' and m['internal_cause']=='UNKNOWN' and m['reason']==reason
   files={p.relative_to(dest).as_posix() for p in dest.rglob('*') if p.is_file()}
   assert files==set(m['hashes'])|{'DIAGNOSTIC_MANIFEST.json'}
   assert set(m['missing'])==set(allowed)-set(m['hashes'])
   for path,h in m['hashes'].items():assert hashlib.sha256((dest/path).read_bytes()).hexdigest()==h
   if reason!='FINITE_PARTIAL_PRESERVED':assert files=={'DIAGNOSTIC_MANIFEST.json'} and not m['hashes']
   try:verify_outputs(dest,dict(artifact_paths=allowed,**meta))
   except (AssertionError,KeyError):pass
   else:raise AssertionError('PARTIAL_ACCEPTED_AS_SUCCESS')
   checks.append(dict(id=name,reason=reason,files=sorted(files),missing_count=m['missing_count'],success_collector_rejected=True))
   return m
  m=case('finite-partial');assert m['missing']==['missing.json'] and len(m['hashes'])==2
  case('private',lambda out:(out/allowed[0]).write_bytes(b'DEV09_PRIVATE_synthetic_canary'), 'PRIVACY_BLOCKED')
  case('dsn-private',lambda out:(out/allowed[0]).write_bytes(b'postgresql://synthetic:secret@invalid/db'), 'PRIVACY_BLOCKED')
  def symlink(out):(out/allowed[0]).unlink();(out/allowed[0]).symlink_to('/etc/passwd')
  case('symlink',symlink,'SYMLINK')
  def fifo(out):(out/allowed[0]).unlink();os.mkfifo(out/allowed[0])
  case('nonregular',fifo,'NONREGULAR')
  case('unlisted',lambda out:(out/'untrusted-filename').write_bytes(b'unlisted'), 'UNLISTED')
  case('unlisted-directory',lambda out:(out/'extra').mkdir(), 'UNLISTED')
  for field,value in [('status','PASS'),('status','READY'),('ready',True),('production_ready',True),('achieved_level','CORE')]:
   def mutate(out,field=field,value=value):
    p=out/'RESULT.json';v=json.loads(p.read_bytes());v[field]=value;p.write_text(json.dumps(v))
   case('false-'+field+'-'+str(value),mutate,'FALSE_SUCCESS')
  def completed(out):
   p=out/'RESULT.json';v=json.loads(p.read_bytes());v['status']='DEV09_ENGINEERING_EXECUTION_COMPLETE_PENDING_DELIVERY';p.write_text(json.dumps(v))
  case('collector-failure-after-producer-complete',completed,stage='collector')
  case('malformed-result',lambda out:(out/'RESULT.json').write_bytes(b'{'), 'READ_REJECTED')
  # The root must not be followed even if all target bytes would be safe.
  link=root/'root-link';link.symlink_to(root/'finite-partial/actual',target_is_directory=True)
  m=publish(link,root/'root-link-stage',allowed,meta,guard_for(REPO),'runner');assert m['reason']=='SYMLINK' and not m['hashes'];checks.append(dict(id='root-symlink',reason=m['reason']))
  # Real runner control flow; substitute only preflight and subprocess boundary.
  # The first fake child exits 7; no product executable or old runner is invoked.
  from unittest.mock import patch
  import dev09_run
  injected=root/'injected-binding.json'
  injected.write_text(json.dumps(dict(source='1'*40,tree='2'*40,regression_binding={},artifact_paths=['RESULT.json','CLEANUP.json','commands.json','logs/dev08-regression.stdout.txt','logs/dev08-regression.stderr.txt'])))
  for name,data,cls in [('child-exit',b'synthetic child output','AssertionError'),('guard-block',b'DEV07_PRIVATE_synthetic','PrivateOutputBlocked')]:
   buffer=io.StringIO();out=root/name
   with patch.object(dev09_run,'preflight',return_value=REPO),patch.object(dev09_run.subprocess,'run',return_value=subprocess.CompletedProcess(['synthetic'],7,data,b'')) as fake,contextlib.redirect_stdout(buffer):
    code=dev09_run.main(REPO,injected,out)
   assert code==1 and fake.call_count==1
   line=json.loads(buffer.getvalue());assert line['step']=='dev08-regression' and line['actual_exit']==7 and line['failure_class']==cls and type(line['missing_count'])is int
   assert json.loads((out/'commands.json').read_bytes())[0]['actual_exit']==7
   checks.append(dict(id='runner-'+name,actual_exit=7,failure_class=cls,child_processes_executed=0))
  # Exercise real CLI failure boundaries with invalid synthetic metadata only.
  bad=root/'bad-binding.json';bad.write_bytes(b'{')
  q=REPO/'docs/development/DEV-09/qualification'
  for program,extra in [('dev09_run.py',[]),('dev09_collect.py',[])]:
   p=subprocess.run([sys.executable,str(q/program),'--repo',str(REPO),'--binding',str(bad),'--output',str(root/'absent'),*extra],capture_output=True)
   assert p.returncode==1 and not p.stderr and json.loads(p.stdout)['diagnostic']=='DEV09_FAILURE'
   checks.append(dict(id=program+'-safe-cli-failure',actual_exit=p.returncode))
  dest=root/'binding-rejected'
  p=subprocess.run([sys.executable,str(q/'dev09_diagnostics.py'),'--repo',str(REPO),'--binding',str(bad),'--output',str(root/'finite-partial/actual'),'--stage',str(dest),'--failure-stage','runner'],capture_output=True)
  assert p.returncode==0 and not p.stderr
  m=json.loads((dest/'DIAGNOSTIC_MANIFEST.json').read_bytes());assert m['reason']=='BINDING_REJECTED' and not m['hashes'] and len(list(dest.iterdir()))==1
  checks.append(dict(id='unvalidated-binding-manifest-only',passed=True))
  buffer=io.StringIO()
  with contextlib.redirect_stdout(buffer):summary(step='dev08-regression',exit_code=7,error=ValueError('UNSAFE_EXCEPTION_TEXT'),missing=3)
  raw=buffer.getvalue();assert 'UNSAFE_EXCEPTION_TEXT' not in raw
  assert json.loads(raw)==dict(diagnostic='DEV09_FAILURE',step='dev08-regression',actual_exit=7,failure_class='ValueError',missing_count=3)
  checks.append(dict(id='safe-stdout-summary',passed=True))
 return dict(status='INT05_SYNTHETIC_UTILITY_CHECKS_PASSED',checks=checks,test_scope='synthetic metadata/fault-injected publisher only',product_native_module_legacy_bodies='NOT_RUN',first_ci_internal_cause='UNKNOWN',achieved_level='NONE',production_ready=False)
if __name__=='__main__':print(json.dumps(main(),indent=2))
