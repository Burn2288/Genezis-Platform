"""One fixed tmpfs capability check, not a product test or a retry mechanism."""
import argparse
import importlib.util
import json
import os
import platform
from pathlib import Path
import subprocess
import sys

X6='ec2534650b3b61b9c6fa7c281153ac7987bee980'
TREE='c7b66b4970b93c7e907778cf18e05d4d1dd427c1'


def main():
 p=argparse.ArgumentParser(description=__doc__)
 for key in ('repo','probe','tmpdir','report-stage'):p.add_argument('--'+key,type=Path,required=True)
 a=p.parse_args();repo=a.repo.resolve()
 def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
 assert git('rev-parse','HEAD').decode().strip()==X6 and git('rev-parse','HEAD^{tree}').decode().strip()==TREE
 guard='docs/development/DEV-06/evidence/privacy.py';fixtures='docs/development/DEV-06/fixtures/secret_cases.json'
 for path in (guard,fixtures):assert (repo/path).read_bytes()==git('show',X6+':'+path)
 spec=importlib.util.spec_from_file_location('tmpdir_privacy',repo/guard);privacy=importlib.util.module_from_spec(spec);spec.loader.exec_module(privacy)
 patterns=privacy.fixture_patterns(repo/fixtures)
 stage=a.report_stage.absolute();assert not stage.exists() and not stage.is_symlink();stage.mkdir()
 report={'status':'INFRASTRUCTURE_UNAVAILABLE_NO_PRODUCT_RUN','source':X6,'source_tree':TREE,
         'product_test_run':False,'CI_qualification_granted':False,'sleep_or_retry':False,'attempts':1,
         'platform':{'system':platform.system(),'machine':platform.machine(),'kernel':platform.release()},
         'assumption_scope':'selected tmpfs directory-entry size capability only; no universal mutation-detection guarantee'}
 code=2
 try:
  assert a.tmpdir.is_absolute() and a.tmpdir.parent==Path('/dev/shm'), 'fixed /dev/shm placement only; no fallback'
  baseline=subprocess.run([str(a.probe.resolve()),'--observe'],capture_output=True,timeout=10)
  privacy.inspect(baseline.stdout,patterns);privacy.inspect(baseline.stderr,patterns)
  assert baseline.returncode==0, 'native observation unavailable; no fallback or product execution'
  native=json.loads(baseline.stdout)
  assert native['status']=='OBSERVATION_ONLY_NOT_QUALIFICATION' and native['observations']==1
  privacy.persist_checked(stage/'native.stdout.json',baseline.stdout,patterns)
  privacy.persist_checked(stage/'native.stderr.txt',baseline.stderr,patterns)
  report['native_default_observation']=native
  os.mkdir(a.tmpdir,0o700)
  env=os.environ.copy();env['TMPDIR']=str(a.tmpdir)
  ran=subprocess.run([str(a.probe.resolve()),'--require-tmpfs'],env=env,capture_output=True,timeout=10)
  privacy.inspect(ran.stdout,patterns);privacy.inspect(ran.stderr,patterns)
  observed=json.loads(ran.stdout)
  report.update({'probe_exit':ran.returncode,'observation':observed})
  if ran.returncode==0:
   assert observed['status']=='TMPFS_CAPABILITY_PREFLIGHT_PASSED_NOT_QUALIFICATION'
   assert observed['tmpfs'] and observed['directory_size_changed'] and observed['rust_temp_dir_matches']
   assert observed['available_bytes_before_probe']>=536870912 and observed['observations']==1
   assert observed['sleep_or_retry'] is False and observed['product_test_run'] is False
   report['status']='TMPDIR_INFRASTRUCTURE_PREFLIGHT_PASSED_NOT_QUALIFICATION';code=0
  privacy.persist_checked(stage/'probe.stdout.json',ran.stdout,patterns)
  privacy.persist_checked(stage/'probe.stderr.txt',ran.stderr,patterns)
 except Exception as error:
  report['status']='INFRASTRUCTURE_UNAVAILABLE_NO_PRODUCT_RUN';code=2
  report['failure_class']=type(error).__name__
 privacy.persist_checked(stage/'TMPDIR_PREFLIGHT.json',(json.dumps(report,indent=2)+'\n').encode(),patterns)
 print(json.dumps({'status':report['status'],'probe_exit':report.get('probe_exit'),'qualification_granted':False}))
 return code


if __name__=='__main__':raise SystemExit(main())
