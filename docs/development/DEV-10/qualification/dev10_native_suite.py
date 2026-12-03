"""Full frozen-control orchestration, CLOSED until complete native validator/contract.
No S5 CLI can freeze a contract or promote partial evidence to product PASS.
"""
import sys;sys.dont_write_bytecode=True
import argparse,json,subprocess
from pathlib import Path
from reporting import require,encoded,digest,Guard,safe_paths,regular_bytes
from dev10_source import clean
from dev10_control import validate as validate_binding
from dev10_partial_native import ALL_CASES,run as run_case
CASE_FILES=('SUBJECT.json','commands.json','probe.stdout.txt','probe.stderr.txt','SNAPSHOT_COMPARISON.json','ACTUAL_REFUSAL_FACTS.json','FACTS.json','CLEANUP.json','RESULT.json')
SUITE_FILES=('BUILD_APPLICABILITY.json','CASE_INVENTORY.json','COMMANDS.json','CLEANUP.json','RESULT.json')
def paths():
 normal=list(SUITE_FILES)+['cases/'+case+'/'+p for case in sorted(ALL_CASES)for p in CASE_FILES]
 safe_paths(normal);return normal

def failure_paths():return paths()+['cases/'+case+'/FAILURE_PHASE_COMPARISONS.json'for case in sorted(ALL_CASES)]
def validate_contract(contract):
 require(contract['schema']=='DEV10_NATIVE_FACT_CONTRACT_V1'and contract['status']=='IMPLEMENTED_WITH_EXACT_S4_API','NATIVE_CONTRACT_UNFROZEN_OR_PARTIAL')
 require(contract['coverage_complete']is True and contract['coverage_gaps']==[],'INCOMPLETE_NATIVE_COVERAGE')
 ids=[c['id']for c in contract['cases']];require(ids==sorted(ALL_CASES),'NATIVE_CASE_INVENTORY')
 require(contract['artifact_paths']==paths(),'NATIVE_FINITE_ARTIFACT_PROFILE')
 from dev10_native_facts import validate_contract as validate_semantics
 validate_semantics(contract)
 return ids

def run(repo,binding,binary,build_record,output):
 validate_binding(repo,binding);ids=validate_contract(binding['native_contract'])
 require(not output.exists(),'OUTPUT_EXISTS');clean(repo,binding['source']);output.mkdir(parents=True)
 guard=Guard();records=[];case_rows=[];failure=None
 def persist(p,v):guard.persist(output/p,encoded(v))
 try:
  record=json.loads(build_record.read_bytes());require(record['source']==binding['source']and record['tree']==binding['tree']and record['actual_exit']==0,'SUITE_BINARY_SOURCE')
  require(any(digest(binary.read_bytes())==v['sha256']for v in record['binaries']),'SUITE_BINARY_HASH')
  persist('BUILD_APPLICABILITY.json',record)
  # Same binary actually used below, not a historical inventory receipt.
  for args in (['--list','--format','terse'],['--ignored','--list','--format','terse']):
   p=subprocess.run([str(binary),*args],capture_output=True,timeout=30);records.append(dict(argv=[str(binary),*args],actual_exit=p.returncode,stdout_sha256=digest(p.stdout),stderr_sha256=digest(p.stderr)));require(p.returncode==0 and p.stdout==b'dev10_identity_real: test\n','ACTUAL_SUITE_TARGET_INVENTORY')
  persist('CASE_INVENTORY.json',dict(source=binding['source'],cases=ids,ignored_target_counter={'dev10_identity_real':1},actual_binary_sha256=digest(binary.read_bytes())))
  for case in ids:
   target=output/'cases'/case;code=run_case(repo,binary,build_record,case,target);records.append(dict(case=case,actual_exit=code));row=json.loads(regular_bytes(target,'RESULT.json'));case_rows.append(dict(case=case,actual_exit=code,status=row['status']))
   if code!=0:failure=dict(step='native-case',case=case,actual_exit=code);break
  clean(repo,binding['source'])
 except Exception as e:
  if failure is None:failure=dict(step='native-suite',error_class=type(e).__name__)
 finally:
  cleanup=True
  for row in case_rows:
   value=json.loads(regular_bytes(output/'cases'/row['case'],'CLEANUP.json'));cleanup=cleanup and value['status']=='CLEANUP_COMPLETE'
  persist('CLEANUP.json',dict(status='CLEANUP_COMPLETE'if cleanup else'CLEANUP_INCOMPLETE',case_count=len(case_rows)))
  persist('COMMANDS.json',records)
  persist('RESULT.json',dict(schema='DEV10_NATIVE_SUITE_RESULT_V1',status='PARTIAL'if failure or not cleanup else'EXECUTION_COMPLETE_REQUIRES_INDEPENDENT_NATIVE_VALIDATOR',source=binding['source'],tree=binding['tree'],case_rows=case_rows,planned_case_count=len(ids),failure=failure,ready=False,production_ready=False,achieved_level='NONE'))
 return 1 if failure or not cleanup else 0
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binding','binary','build-record','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 try:require(a.qualification_authorized,'NOT_AUTHORIZED');code=run(a.repo.resolve(),json.loads(a.binding.read_bytes()),a.binary,a.build_record,a.output)
 except Exception as e:print(json.dumps(dict(status='NATIVE_SUITE_REJECTED',error_class=type(e).__name__,product_execution='NOT_RUN')));code=1
 raise SystemExit(code)
