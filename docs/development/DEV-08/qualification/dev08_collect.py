"""Read-only full semantic collector; producer PASS and row counts alone never qualify."""
import argparse,hashlib,json,re,sys
from collections import Counter
from pathlib import Path,PurePosixPath
import sys;sys.dont_write_bytecode=True
from dev08_common import *
def validate_old_regression_argv(argv):
 # Recorded Linux producer paths are independent of the readback machine root.
 assert type(argv)is list and len(argv)==9 and all(type(v)is str and v for v in argv)
 assert argv[2]=='--repo'and argv[4]=='--binding'and argv[6]=='--output'and argv[8]=='--qualification-authorized'
 def absolute(value):
  path=PurePosixPath(value)
  assert path.is_absolute()and path.anchor=='/'and '..'not in path.parts and str(path)==value and '\\'not in value and '\x00'not in value
  return path
 for index in (0,1,3,5,7):absolute(argv[index])
 root=absolute(argv[3]);assert argv[1]==str(root/PurePosixPath(OLD.as_posix())/'run.py')

def validate(repo,output,binding):
 assert __debug__ and binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'
 assert source_tree(repo,binding['source'])==binding['tree']
 assert binding['old_program_sha256']==old_pins(repo,binding['source'])and binding['new_program_sha256']==new_pins(repo,binding['source'])
 from dev08_inventory import full_paths,definitions
 assert binding['artifact_paths']==full_paths(repo,binding['regression_binding']['artifact_paths'],binding['feature_only_ordinary'])and binding['requirements']==definitions(repo)
 child=binding['regression_binding'];assert child['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'and child['source']==binding['source']and child['tree']==binding['tree']
 old_module(repo,'dev08_retained_collector','collect.py').validate(repo,output/'regression',child)
 old=json.loads((output/'regression/RESULT.json').read_bytes());b=baseline(repo);assert not(Counter(b['ordinary'])-Counter(old['ordinary_names']))and old['isolated_name_executions']==b['isolated_name_executions']
 for name,count in b['requirements_counts'].items():assert len(child[name])==count
 from dev08_native_facts import validate as native_validate
 receipt=native_validate(repo,output/'native',binding);assert json.loads((output/'NATIVE_RECEIPT.json').read_bytes())==receipt
 private=json.loads((output/'PRIVATE_API_RECEIPT.json').read_bytes());assert private=={'status':'PRIVATE_STORAGE_BOUNDARY_REJECTED','probes':[{'type':'UnitOfWork','actual_exit':1,'error':'E0603'},{'type':'TransactionBinding','actual_exit':1,'error':'E0603'}]}
 for name in ['uow','binding']:assert b'E0603'in(output/'logs'/('private-'+name+'.stderr.txt')).read_bytes()
 selfcheck=json.loads((output/'logs/native-selfcheck.stdout.txt').read_bytes());verify_native_selfcheck(selfcheck,binding['native_tamper_controls'])
 result=json.loads((output/'RESULT.json').read_bytes());assert result['source']==binding['source']and result['tree']==binding['tree']and result['status']=='DEV08_ENGINEERING_CHECKS_COMPLETE'and result['ready']is False and result['production_ready']is False and result['achieved_level']=='NONE'and not result['missing_outputs']
 assert result['isolated_name_executions']==dict(Counter(old['isolated_name_executions'])+Counter(receipt['isolated_name_executions']))and result['ordinary_names']==old['ordinary_names']+binding['feature_only_ordinary']
 assert result['old_isolated_name_executions']==b['isolated_name_executions']and result['new_isolated_name_executions']==receipt['isolated_name_executions']
 native_result=json.loads((output/'native/RESULT.json').read_bytes());assert result['native_binary_sha256']==native_result['native_binary_sha256']
 legacy=json.loads((output/'regression/legacy/RESULT.json').read_bytes());assert native_result['tools_image_id']==legacy['clean_regression']['installed_CLI']['image_id']
 feature=json.loads((output/'FEATURE_ORDINARY_RECEIPT.json').read_bytes());assert feature==[dict(name=name,actual_exit=0,passed=1)for name in binding['feature_only_ordinary']]
 for i,name in enumerate(binding['feature_only_ordinary']):assert re.findall(rb'^test (\S+) \.\.\. ok$',(output/'logs'/('feature-unit-'+str(i)+'.stdout.txt')).read_bytes(),re.M)==[name.encode()]
 commands=json.loads((output/'commands.json').read_bytes());assert commands==result['steps'];ids=[step['id']for step in commands];assert ids==['old-regression','native-build']+['feature-unit-'+str(i)for i in range(len(binding['feature_only_ordinary']))]+['private-uow','private-binding','native-driver','native-selfcheck']
 for step in commands:
  expected=1 if step['id'].startswith('private-')else 0;assert step['actual_exit']==step['expected_exit']==expected
  if step['id']=='old-regression':validate_old_regression_argv(step['argv'])
  if step['id']=='native-build':assert '--locked'in step['argv']and '--no-run'in step['argv']and '--test'in step['argv']
 rows=json.loads((output/'REQUIREMENTS_RESULTS.json').read_bytes());ids=[r['id']for r in rows];assert len(ids)==len(set(ids))==16 and set(ids)==set(binding['requirements'])
 for row in rows:assert row==dict(id=row['id'],source=binding['source'],tree=binding['tree'],actual='PASS',actual_exit=0,**binding['requirements'][row['id']])
 cleanup=json.loads((output/'CLEANUP.json').read_bytes());assert cleanup==dict(status='CLEANUP_COMPLETE',private_staging_absent=True,residual_resources=[])
 paths=set(binding['artifact_paths']);assert {p.relative_to(output).as_posix()for p in output.rglob('*')if p.is_file()}==paths
 for p in output.rglob('*'):assert not p.is_symlink()
 assert set(result['output_hashes'])==paths-{'RESULT.json'}
 for path,h in result['output_hashes'].items():assert hashlib.sha256((output/path).read_bytes()).hexdigest()==h
 return {'status':'DEV08_ENGINEERING_FACTS_VERIFIED_NOT_INDEPENDENT_AUDIT','source':binding['source'],'tree':binding['tree'],'old_isolated_calls':160,'new':receipt['isolated_name_executions'],'requirements':16}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','binding'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--stage',type=Path);a=p.parse_args();a.repo=a.repo.resolve();binding=json.loads(a.binding.read_bytes());result=validate(a.repo,a.output,binding)
 if a.stage is not None:
  sys.path.insert(0,str(a.repo/OLD));from privacy import Guard
  guard=Guard();assert not a.stage.exists()
  for path in binding['artifact_paths']:guard.persist(a.stage/'evidence'/path,(a.output/path).read_bytes())
  guard.persist(a.stage/'REVIEW_MANIFEST.json',(json.dumps(result,indent=2)+'\n').encode())
 print(json.dumps(result,sort_keys=True))
