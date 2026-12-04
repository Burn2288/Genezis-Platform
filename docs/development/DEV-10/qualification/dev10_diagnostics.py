"""Finite full-run failure publisher. Invalid/unsafe inputs emit fixed metadata only."""
import sys;sys.dont_write_bytecode=True
import argparse,json,shutil,tempfile
from pathlib import Path
from reporting import Guard,require,encoded,digest,finite_files,regular_bytes
from dev10_source import head,tree
from dev10_control import validate
STEPS={'preflight','dev09-body','locked-build','identity-module','dev10-native','postprocess','collect','cleanup','unknown'}
def failure(step,exit_code,error,missing=None):
 return dict(step=step if step in STEPS else'unknown',actual_exit=exit_code if type(exit_code)is int else None,error_class=type(error).__name__ if type(error).__name__ in {'ValueError','KeyError','OSError','TimeoutError','PrivacyBlocked','FileNotFoundError'}else'Unknown',missing_count=missing if type(missing)is int else None)
def publish(output,stage,allowed,subject,failed,guard):
 require(not stage.exists()and not stage.is_symlink(),'STAGE_EXISTS')
 for p in [stage,*stage.parents]:require(not p.is_symlink(),'SYMLINK_STAGE')
 stage.parent.mkdir(parents=True,exist_ok=True);scratch=Path(tempfile.mkdtemp(prefix='dev10-diagnostics-',dir=stage.parent));hashes={};reason='FINITE_PARTIAL'
 try:
  try:
   actual=finite_files(output,allowed)if output.exists()else set()
   for p in sorted(actual):
    data=regular_bytes(output,p);guard.persist(scratch/p,data);hashes[p]=digest(data)
   if 'RESULT.json'in actual:
    r=json.loads(regular_bytes(output,'RESULT.json'));require(r.get('ready')is False and r.get('production_ready')is False and r.get('achieved_level')=='NONE'and r.get('status')in ('PARTIAL','EXECUTION_COMPLETE_PENDING_DELIVERY'),'FALSE_SUCCESS')
  except (ValueError,OSError,KeyError,TypeError):
   shutil.rmtree(scratch);scratch.mkdir();hashes={};reason='PAYLOAD_REJECTED_SAFE_METADATA_ONLY'
  m=dict(schema='DEV10_DIAGNOSTIC_V1',status='PARTIAL',subject=subject,failure=failed,reason=reason,hashes=hashes,missing=sorted(set(allowed)-set(hashes)),ready=False,production_ready=False,achieved_level='NONE')
  guard.persist(scratch/'DIAGNOSTIC_MANIFEST.json',encoded(m));scratch.rename(stage);return m
 finally:
  if scratch.exists():shutil.rmtree(scratch)
def main(a):
 subject=dict(source=head(a.repo),tree=tree(a.repo,head(a.repo)));allowed=[];guard=Guard();failed=failure(a.step,None,ValueError('fixed'))
 try:
  b=json.loads(a.binding.read_bytes());validate(a.repo,b);allowed=b.get('failure_artifact_paths',b['artifact_paths'])
 except Exception:
  require(not a.stage.exists(),'STAGE_EXISTS');a.stage.mkdir(parents=True);guard.persist(a.stage/'DIAGNOSTIC_MANIFEST.json',encoded(dict(status='PARTIAL',reason='CONTROL_REJECTED_NO_PAYLOAD',subject=subject,ready=False,production_ready=False,achieved_level='NONE')));return
 publish(a.output,a.stage,allowed,subject,failed,guard)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binding','output','stage'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--step',choices=sorted(STEPS),default='unknown');a=p.parse_args()
 try:main(a)
 except Exception as e:print(json.dumps(failure('unknown',1,e)));raise SystemExit(1)
