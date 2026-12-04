"""Minimal synthetic tests of full suite APIs/gates; no product or PG bodies."""
import sys;sys.dont_write_bytecode=True
import json,tempfile,subprocess
from pathlib import Path
from unittest.mock import patch
from reporting import require,encoded,digest,safe_paths
import dev10_native_suite as suite

def check():
 checks=[]
 draft=dict(schema='DEV10_NATIVE_FACT_CONTRACT_DRAFT_V1',status='PARTIAL_UNFROZEN',cases=[])
 try:suite.validate_contract(draft)
 except ValueError:checks.append('actual-partial-contract-rejected')
 else:raise ValueError('PARTIAL_NATIVE_CONTRACT_ACCEPTED')
 normal=suite.paths();require(normal and len(normal)==len(set(normal)),'FINITE_PATHS');safe_paths(normal);checks.append('actual-full-native-finite-path-profile')
 with tempfile.TemporaryDirectory(prefix='dev10-suite-utility-')as tmp:
  root=Path(tmp);binary=root/'probe';binary.write_bytes(b'synthetic-not-executable');record=root/'build.json';record.write_bytes(encoded(dict(source='a'*40,tree='b'*40,actual_exit=0,binaries=[dict(sha256=digest(binary.read_bytes()))])))
  with patch.object(suite,'ALL_CASES',{'refresh-rotate'}):
   contract=dict(schema='DEV10_NATIVE_FACT_CONTRACT_V1',status='IMPLEMENTED_WITH_EXACT_S4_API',coverage_complete=True,coverage_gaps=[],cases=[dict(id='refresh-rotate')],artifact_paths=suite.paths())
   binding=dict(source='a'*40,tree='b'*40,native_contract=contract)
   def fake_case(repo,binpath,build,case,out):
    out.mkdir(parents=True);(out/'RESULT.json').write_bytes(encoded(dict(status='SYNTHETIC_NOT_PRODUCT')));(out/'CLEANUP.json').write_bytes(encoded(dict(status='CLEANUP_COMPLETE')));return 0
   with patch.object(suite,'validate_contract',return_value=['refresh-rotate']),patch.object(suite,'validate_binding',return_value=binding),patch.object(suite,'clean'),patch.object(suite,'run_case',side_effect=fake_case)as child,patch.object(suite.subprocess,'run',return_value=subprocess.CompletedProcess([],0,b'dev10_identity_real: test\n',b'')):
    code=suite.run(root,binding,binary,record,root/'out')
   value=json.loads((root/'out/RESULT.json').read_bytes());require(code==0 and child.call_count==1 and value['status']=='EXECUTION_COMPLETE_REQUIRES_INDEPENDENT_NATIVE_VALIDATOR'and value['ready']is False,'SUITE_FALSE_PASS');checks.append('actual-suite-api-synthetic-boundary-no-product-pass')
   bad=dict(contract,coverage_complete=False)
   try:suite.validate_contract(bad)
   except ValueError:checks.append('actual-suite-incomplete-coverage-gate')
   else:raise ValueError('INCOMPLETE_COVERAGE_ACCEPTED')
   bad=dict(contract,artifact_paths=contract['artifact_paths']+['D:outside'])
   try:suite.validate_contract(bad)
   except ValueError:checks.append('actual-suite-finite-profile-tamper')
   else:raise ValueError('SUITE_UNLISTED_PATH_ACCEPTED')
 return dict(status='DEV10_NATIVE_SUITE_SYNTHETIC_API_PREFLIGHT_VERIFIED',checks=checks,product_execution='NOT_RUN',body_processes_executed=0,full_native_contract='PARTIAL_GATE_CLOSED',achieved_level='NONE',production_ready=False)
if __name__=='__main__':print(json.dumps(check(),indent=2))
