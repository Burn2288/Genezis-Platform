"""Synthetic private snapshot utility checks; no Docker/PG/body execution."""
import sys;sys.dont_write_bytecode=True
import copy,json,subprocess
from unittest.mock import patch
from reporting import require,encoded
import dev10_private_snapshot as snap

def check():
 private='DEV10_PRIVATE_provider_subject_and_verifier';before={t:[]for t in snap.TABLES}
 before['provider_binding']=[dict(provider_subject=private)];before['session']=[dict(access_token_hash=private,refresh_token_hash=private)]
 raw=encoded(before);checks=[]
 require(snap.decode_private(raw)==before,'DECODE');checks.append('complete-private-shape')
 same=snap.compare_private(before,copy.deepcopy(before));require(same['all_tables_equal']and private not in json.dumps(same),'LEAK');checks.append('full-private-equal-no-value-export')
 after=copy.deepcopy(before);after['session'][0]['access_token_hash']='DEV10_PRIVATE_changed'
 diff=snap.compare_private(before,after);require(not diff['all_tables_equal']and before['session'][0]['access_token_hash']==private,'PRIVATE_COMPARE');require('DEV10_PRIVATE_'not in json.dumps(diff),'LEAK');checks.append('private-column-change-observed-without-value-export')
 with patch.object(snap.subprocess,'run',return_value=subprocess.CompletedProcess([],0,raw,b''))as child:
  require(snap.capture('s5-dev10-pg-synthetic')==before,'CAPTURE');require(child.call_args.kwargs['capture_output']is True and child.call_args.kwargs['input']==snap.query(),'FIXED_CAPTURE');checks.append('actual-fixed-capture-api-private-memory-only')
 for bad in [b'{"provider_subject":"'+private.encode()+b'"}',b'{',encoded({t:[]for t in snap.TABLES[:-1]})]:
  try:snap.decode_private(bad)
  except ValueError as e:require(str(e)=='PRIVATE_SNAPSHOT_REJECTED','PRIVATE_ERROR_LEAK');checks.append('malformed-incomplete-private-snapshot-safe-rejection')
  else:raise ValueError('ACCEPTED_PRIVATE_INPUT')
 with patch.object(snap.subprocess,'run',side_effect=RuntimeError(private)):
  try:snap.capture('s5-dev10-pg-synthetic')
  except ValueError as e:require(str(e)=='PRIVATE_SNAPSHOT_CAPTURE_FAILED'and e.__suppress_context__,'PRIVATE_ERROR_LEAK');checks.append('capture-failure-fixed-public-class')
  else:raise ValueError('EXPECTED_CAPTURE_FAILURE')
 return dict(status='DEV10_PRIVATE_SNAPSHOT_UTILITY_SYNTHETIC_VERIFIED',checks=checks,product_execution='NOT_RUN',body_processes_executed=0,native_db_execution=False,ready=False,production_ready=False,achieved_level='NONE')
if __name__=='__main__':print(json.dumps(check(),indent=2))
