"""Independent exact-source collector: retained semantics + actual dispatch/PG evidence."""
import sys;sys.dont_write_bytecode=True
import argparse,json,re,sys
from collections import Counter
from pathlib import Path,PurePosixPath
from dev09_common import *
from dev09_binding import validate_binding
from dev09_inventory import cases
from dev09_native_facts import validate as native_validate,cases as native_cases
from dev09_dev08_adapter import collect as old_collect

def recorded_regression_argv(argv):
 assert type(argv)is list and len(argv)==10 and all(type(v)is str and v for v in argv)
 assert argv[2]=='run'and argv[3::2]==['--repo','--binding','--output','--qualification-authorized']
 for index in (0,1,4,6,8):
  raw=argv[index];p=PurePosixPath(raw)
  assert p.is_absolute()and p.anchor=='/'and '..'not in p.parts and str(p)==raw and '\\'not in raw and '\x00'not in raw
 assert argv[1]==str(PurePosixPath(argv[4])/ROOT.as_posix()/'qualification/dev09_dev08_adapter.py')

def verify_outputs(output,binding,require_selfcheck=True):
 assert output.is_dir()and not output.is_symlink();actual=[]
 for p in output.rglob('*'):
  assert not p.is_symlink(),'SYMLINK_OUTPUT'
  if p.is_file():actual.append(p.relative_to(output).as_posix())
  else:assert p.is_dir(),'NONREGULAR_OUTPUT'
 expected=set(binding['artifact_paths'])
 if not require_selfcheck:expected.discard('SELF_CHECK.json');actual=[p for p in actual if p!='SELF_CHECK.json']
 assert set(actual)==expected and len(actual)==len(set(actual)),'OUTPUT_SET_MISMATCH'
 result=read(output,'RESULT.json')
 assert result['status']=='DEV09_ENGINEERING_EXECUTION_COMPLETE_PENDING_DELIVERY'and result['source']==binding['source']and result['tree']==binding['tree']
 assert result['production_ready']is False and result['achieved_level']=='NONE'and result['ready']is False and not result['missing_outputs']
 hashes=dict(result['output_hashes'])
 if not require_selfcheck:hashes.pop('SELF_CHECK.json',None)
 assert set(hashes)==expected-{'RESULT.json'}
 for p,h in hashes.items():assert sha((output/safe_path(p)).read_bytes())==h,'OUTPUT_HASH:'+p
 return result

def requirement_rows(repo,output,binding):
 # R is deliberately NOT_RUN until the separate append-only Delivery object exists.
 # Never label a local source hash check as an observed Delivery commit.
 _,proof=old_collect(repo,output/'regression',binding['regression_binding']);assert proof==binding['adapter_receipt']
 # DEV08 returns a compact verification manifest, not the validated raw result.
 # Read actual counters only after its mandatory independent semantic validation.
 old=read(output,'regression/RESULT.json')
 b=baseline(repo);assert not(Counter(b['ordinary_counter'])-Counter(old['ordinary_names']))and old['isolated_name_executions']==b['isolated_counter']
 native=native_validate(repo,output/'native',binding)
 installed=read(output,'regression/native/RESULT.json');current=read(output,'native/RESULT.json')
 assert installed['tools_image_id']==current['tools_image_id']and installed['runtime_library_sha256']==current['runtime_library_sha256']
 from dev09_private_api import validate as private_validate
 private_validate(repo,output)
 commands=read(output,'commands.json')if(output/'commands.json').exists()else None
 if commands is not None:
  assert [s['id']for s in commands]==['dev08-regression','locked-build','new-module-tests','dev09-native']
  for s in commands:assert type(s['actual_exit'])is int and s['actual_exit']==0
  recorded_regression_argv(commands[0]['argv'])
  assert '--locked'in commands[1]['argv']and '--no-run'in commands[1]['argv']and '--test'in commands[1]['argv']and 'dev09_dispatch_real'in commands[1]['argv']
  assert PurePosixPath(commands[3]['argv'][1])==PurePosixPath(commands[0]['argv'][4])/ROOT.as_posix()/'qualification/dev09_native_driver.py'
 module_stdout=(output/'logs/new-module-tests.stdout.txt').read_bytes()
 module_names=re.findall(rb'^test (\S+) \.\.\. ok$',module_stdout,re.M)
 assert dict(Counter(n.decode()for n in module_names))=={n:c for n,c in binding['inventories']['profiles']['module']['counter'].items()if n.startswith('command_dispatch::')}
 build=[json.loads(line)for line in(output/'logs/locked-build.stdout.txt').read_bytes().splitlines()if line.startswith(b'{')]
 assert any(v.get('reason')=='build-finished'and v.get('success')is True for v in build)
 inv=read(output,'INVENTORY.json');assert inv['source']==binding['source']and inv['tree']==binding['tree']and inv['binary_sha256']==read(output,'native/RESULT.json')['native_binary_sha256']
 assert len(inv['listings'])==2
 for row,ignored in zip(inv['listings'],[False,True]):
  assert row['ignored']is ignored and row['actual_exit']==0 and row['counter']=={'dev09_dispatch_real':1}
  assert row['stdout']=='dev09_dispatch_real: test\n'
 result=[];groups=read(repo,ROOT/'fixtures/cases.json')['groups']
 for group in 'ABCDEFGHIJKLMNOPQR':
  proofs=['native/cases/'+c['id']+'/FACTS.json'for c in native_cases(repo)if c['group']==group]
  if group=='J':proofs+=['PRIVATE_API_RECEIPT.json','logs/scoped-read.stderr.txt','logs/direct-send.stderr.txt']
  if group=='A':proofs=['logs/locked-build.stdout.txt','INVENTORY.json','regression/RESULT.json']
  if group in ('P','Q'):proofs=['regression/RESULT.json','regression/REQUIREMENTS_RESULTS.json','regression/logs/native-selfcheck.stdout.txt']
  if group=='R':proofs=['SOURCE_DIFF_VERIFICATION.json']
  assert proofs,'MISSING_SEMANTIC_GROUP:'+group
  result.append(dict(requirement_id='DEV09-'+group,normative_source='DEV-09/ENGINEER_PROMPT.txt §6; DEV-09/CRITERIA.md; stream-5/NORMATIVE_REVIEW.md',expected=groups[group],actual='NOT_RUN'if group=='R'else'PASS',exit_status=None if group=='R'else 0,evidence_path=proofs,source_sha=binding['source']))
 return result

def validate(repo,output,binding,require_selfcheck=True):
 repo=repo.resolve();validate_binding(repo,binding);result=verify_outputs(output,binding,require_selfcheck)
 sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'));from privacy import Guard
 guard=Guard()
 for p in binding['artifact_paths']:
  if p=='SELF_CHECK.json'and not require_selfcheck:continue
  guard.inspect((output/p).read_bytes())
 assert read(output,'ADAPTER_RECEIPT.json')==binding['adapter_receipt']
 assert read(output,'NATIVE_RECEIPT.json')==native_validate(repo,output/'native',binding)
 from dev09_native_selfcheck import check_receipt as check_native_selfcheck
 check_native_selfcheck(read(output,'NATIVE_SELF_CHECK.json'))
 rows=read(output,'REQUIREMENTS_RESULTS.json')
 for row in rows:
  if row['actual']=='PASS':assert type(row['exit_status'])is int and row['exit_status']==0
  else:assert row['actual']=='NOT_RUN'and row['requirement_id']=='DEV09-R'and row['exit_status']is None
 assert rows==requirement_rows(repo,output,binding)
 assert read(output,'commands.json')==result['steps']
 clean=read(output,'CLEANUP.json');assert clean==dict(status='CLEANUP_COMPLETE',private_staging_absent=True,retained_regression=True,native=True)
 proof=read(output,'SOURCE_DIFF_VERIFICATION.json');assert proof==dict(source=binding['source'],tree=source_tree(repo,binding['source']),consumed_sha256=source_pins(repo,binding['source']),delivery_commit_status='NOT_CREATED_YET',h8_preserved=True)
 if require_selfcheck:
  from dev09_selfcheck import check_receipt
  check_receipt(read(output,'SELF_CHECK.json'))
 return dict(status='DEV09_EXECUTION_VERIFIED_DELIVERY_NOT_RUN',source=binding['source'],tree=binding['tree'],requirements=18,delivery='NOT_RUN',production_ready=False,achieved_level='NONE')
if __name__=='__main__':
 try:
  p=argparse.ArgumentParser(description=__doc__)
  for n in ('repo','output','binding'):p.add_argument('--'+n,type=Path,required=True)
  p.add_argument('--stage',type=Path);a=p.parse_args();repo=a.repo.resolve();binding=json.loads(a.binding.read_bytes());result=validate(repo,a.output,binding)
  if a.stage is not None:
   from privacy import Guard
   guard=Guard();assert not a.stage.exists()
   for path in binding['artifact_paths']:guard.persist(a.stage/'evidence'/path,(a.output/path).read_bytes())
   guard.persist(a.stage/'REVIEW_MANIFEST.json',(json.dumps(result,indent=2)+'\n').encode())
  print(json.dumps(result,sort_keys=True))
 except Exception as error:
  from dev09_diagnostics import summary
  summary(step='collector',error=error);raise SystemExit(1)
