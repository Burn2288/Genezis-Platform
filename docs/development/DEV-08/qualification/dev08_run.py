"""DEV08 orchestrator scaffold: explicit authorization, exact source, old API retained."""
import argparse,json,os,subprocess,sys,tempfile
from pathlib import Path
from dev08_common import *
def preflight(repo,binding):
 assert binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'
 source=binding['source'];assert git(repo,'rev-parse','HEAD').decode().strip()==source
 assert source_tree(repo,source)==binding['tree']
 assert binding['old_program_sha256']==old_pins(repo,source) and binding['new_program_sha256']==new_pins(repo,source)
 child=binding['regression_binding'];assert child['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'and child['source']==source and child['tree']==binding['tree']
 # No expensive old run begins while new native execution/fact verification is incomplete.
 for path in [DEV08/'qualification/dev08_native_driver.py',DEV08/'qualification/dev08_native_facts.py','crates/runtime/tests/dev08_transaction_real.rs']:
  assert (repo/path).is_file()and path.as_posix()in binding['new_program_sha256'],'MISSING_NATIVE_IMPLEMENTATION:'+path.as_posix()
 return child
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binding','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args();assert a.qualification_authorized and __debug__
 repo=a.repo.resolve();b=json.loads(a.binding.read_bytes());child=preflight(repo,b);assert not a.output.exists();a.output.mkdir(parents=True)
 # Preserve original CLI and exact new source; do not set GITHUB_SHA to an old revision.
 with tempfile.TemporaryDirectory(prefix='dev08-control-')as tmp:
  control=Path(tmp)/'regression-binding.json';control.write_text(json.dumps(child))
  argv=[sys.executable,str(repo/OLD/'run.py'),'--repo',str(repo),'--binding',str(control),'--output',str(a.output/'regression'),'--qualification-authorized']
  code=subprocess.call(argv);assert code==0,'OLD_REGRESSION_FAILED'
  old_module(repo,'dev08_retained_collect','collect.py').validate(repo,a.output/'regression',child)
  driver=[sys.executable,str(repo/DEV08/'qualification/dev08_native_driver.py'),'--repo',str(repo),'--binding',str(a.binding),'--output',str(a.output/'native')]
  assert subprocess.call(driver)==0,'NEW_NATIVE_FAILED'
 # Final guarded packaging/result is intentionally unavailable until native facts contract is implemented.
 raise SystemExit('DEV08_FINAL_PACKAGING_NOT_IMPLEMENTED: no completion verdict emitted')
