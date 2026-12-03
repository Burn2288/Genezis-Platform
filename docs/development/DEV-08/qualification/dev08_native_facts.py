"""Independent semantics from complete PG snapshots and actual native stdout, not PASS flags."""
import hashlib,json,math,re,subprocess
from collections import Counter
from datetime import datetime,timedelta
from pathlib import Path
from dev08_observer import decode,linked,same_database,unchanged,TABLES
D=Path('docs/development/DEV-08')
def cases(repo):
 rows=json.loads((repo/D/'fixtures/native_cases.json').read_bytes());ids=[r['id']for r in rows];assert len(ids)==len(set(ids));return rows
SCOPE={'TENANT_A':('TENANT','fixture-tenant-a'),'TENANT_B':('TENANT','fixture-tenant-b'),'OWNER_A':('GLOBAL_OWNER','fixture-owner-a'),'OWNER_B':('GLOBAL_OWNER','fixture-owner-b')}
def digest(request,target):
 expected=request.get('expected','1');assert re.fullmatch('[1-9][0-9]*',expected);digits=expected.rstrip('0');exact=digits+'e'+str(len(expected)-len(digits))
 envelope={'input':{'value_exact':str(request['value'])},'target':target,'expected_version_exact':exact,'contract_version':1}
 return hashlib.sha256(json.dumps(envelope,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()).hexdigest()
def validate_case(folder,spec):
 probes=json.loads((folder/'BACKEND_ABSENCE.json').read_bytes());assert type(probes)is list and 1<=len(probes)<=60
 previous_elapsed=0.0;rounding_tolerance=.000002
 for attempt,probe in enumerate(probes):
  assert type(probe)is dict and set(probe)=={'attempt','count','query_timeout_seconds','elapsed_seconds'}
  assert type(probe['attempt'])is int and probe['attempt']==attempt
  assert type(probe['count'])is int and probe['count']>=0
  elapsed=probe['elapsed_seconds'];timeout=probe['query_timeout_seconds']
  assert type(elapsed)in(int,float)and math.isfinite(elapsed)and previous_elapsed<=elapsed<=5.0+rounding_tolerance
  assert type(timeout)in(int,float)and math.isfinite(timeout)and 0<timeout<=1.0
  assert timeout<=5.0-previous_elapsed+rounding_tolerance,'OBSERVER_TIMEOUT_EXCEEDS_REMAINING_BUDGET'
  if timeout<1.0:assert 5.0-timeout<=elapsed+rounding_tolerance,'OBSERVER_REMAINING_CLOCK_INCONSISTENT'
  if attempt<len(probes)-1:assert probe['count']>0
  previous_elapsed=elapsed
 assert probes[-1]['count']==0
 before=decode((folder/'before.json').read_bytes());after=decode((folder/'after.json').read_bytes());same_database(before,after)
 stdout=(folder/'stdout.txt').read_bytes();assert re.findall(rb'^test (\S+) \.\.\.',stdout,re.M)==[b'dev08_transaction_real']and b'1 passed; 0 failed; 0 ignored;'in stdout
 assert b'DEV08_PRODUCTION_AUTHORITY AuthorityUnavailable NotAttempted'in stdout
 timing_lines=[line for line in stdout.splitlines()if b'DEV08_UOW_TIMING'in line]
 timing_mode={'L-deadline':b'deadline','L-cancellation':b'cancellation'}.get(spec['id'])
 if timing_mode is None:assert not timing_lines,'UNEXPECTED_UOW_TIMING_MARKER'
 else:
  assert len(timing_lines)==1,'MISSING_OR_DUPLICATE_UOW_TIMING_MARKER'
  timing=re.fullmatch(rb'DEV08_UOW_TIMING scope=execute_fixture mode=(deadline|cancellation) elapsed_us=([0-9]+) bound_us=([0-9]+)',timing_lines[0])
  assert timing is not None and timing[1]==timing_mode
  assert int(timing[3])==2000000 and int(timing[2])<2000000,'UOW_TIMING_BOUND_EXCEEDED'
 payload=re.findall(rb'DEV08_OUTCOMES (\[.*\])',stdout);assert len(payload)==1;out=json.loads(payload[0]);requests=[v for g in spec['request']['groups']for v in g];assert len(out)==len(requests)
 assert stdout.count(b'DEV08_CONCURRENT_CONNECTED_BARRIER participants=2')==sum(len(g)==2 for g in spec['request']['groups'])
 trace=(folder/'syscalls.txt').read_text();assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1 and not re.search(r'\b(?:bind|listen|accept4?)\(',trace)
 errors=[v['kind']for v in out if v['outcome']=='Error'];assert Counter(errors)==Counter(spec['expected_errors']),'WRONG_TYPED_ERROR'
 for v in out:
  if v['outcome']=='Error':assert set(v)=={'outcome','kind','commit_status'}and v['commit_status']==('NotConfirmed'if v['kind']=='CommitNotConfirmed'else'Rejected'if v['kind']=='CommitRejected'else'Confirmed'if v['kind']=='CommitConfirmedCleanupFailed'else'NotAttempted')
  elif v['outcome']=='Committed':assert set(v)=={'outcome','receipt_id','record_id','version','replay'}and type(v['version'])is int and v['version']>0 and type(v['replay'])is bool
  else:assert set(v)=={'outcome'}and v['outcome']in('RolledBack','DroppedWithoutCommit')
 if spec['id']=='C-rollback':assert out==[{'outcome':'RolledBack'}]
 if spec['id']=='C-drop':assert out==[{'outcome':'DroppedWithoutCommit'}]
 actual_new=[v for v in out if v['outcome']=='Committed'and not v['replay']];assert len(actual_new)==(0 if spec['setup']=='ack-loss'else spec['committed_results'])
 if spec['setup']=='ack-loss':
  assert out[0]=={'outcome':'Error','kind':'CommitNotConfirmed','commit_status':'NotConfirmed'}and len(out)==2 and out[1]['outcome']=='Committed'and out[1]['replay']is True and out[1]['version']==1
  durable=decode((folder/'ack-durable-before-drop.json').read_bytes());assert durable==after
  held=json.loads((folder/'ack-held-after-durable.json').read_bytes());report=json.loads((folder/'ack-proxy-report.json').read_bytes());assert held['mode']=='hold'and held['held_bytes']>0 and held['server_bytes']>held['forwarded_server_bytes']and report['status']=='STOPPED'and report['closed_pairs']==1 and report['packet_buffers_persisted']is False
  pending=json.loads((folder/'ack-barrier-observations.json').read_bytes());assert any('|advisory|active|t'in p['stdout']for p in pending)
  assert after['tables']['idempotency_record'][0]['payload_digest']==digest(spec['request']['groups'][0][0],None)
 if spec['unchanged']:unchanged(before,after)
 counts=linked(after);assert counts['committed_results']==spec['committed_results'];assert counts['records']==spec.get('expected_records',1 if spec['committed_results']else 0)
 if spec['record_version']is not None:assert all(row['version']==spec['record_version']for row in after['tables']['record'])
 if 'operator_action'not in spec:assert before['tables']['authority']==after['tables']['authority']
 else:
  control_before=decode((folder/'operator-before.json').read_bytes());control_after=decode((folder/'operator-after.json').read_bytes());same_database(control_before,control_after)
  for table in TABLES:
   if table not in {'authority'if spec['operator_action']in('revoke','delete','restore-denial')else'idempotency_record'if spec['operator_action']=='expire-receipt'else'record'}:assert control_before['tables'][table]==control_after['tables'][table]
  # Operator changes are explicit pre-request fixtures, never attributed to runtime.
  assert control_after['tables']['authority']==after['tables']['authority']
  if spec['operator_action']in('revoke','delete','restore-denial','expire-receipt'):unchanged(control_after,after)
  if spec['operator_action']=='observe-only':unchanged(control_before,control_after);unchanged(control_after,after)
 last=None;position=0;seen=[]
 for group in spec['request']['groups']:
  targets=[None if r['operation']=='create'else(last if r['target']=='$last'else r['target'])for r in group]
  for request,target in zip(group,targets):
   outcome=out[position];position+=1
   if outcome['outcome']=='Committed':
    scope=SCOPE[request.get('scope','TENANT_A')];actor='fixture-actor-'+request.get('actor','A').lower();command='dev08.fixture.'+request['operation']+'.v1'
    rows=[i for i in after['tables']['idempotency_record']if (i['scope_kind'],i['scope_id'],i['actor_id'],i['command_id'],i['contract_version'],i['target_key'],i['client_key'])==(*scope,actor,command,1,target,request['key'])];assert len(rows)==1;i=rows[0];assert i['payload_digest']==digest(request,target)
    assert i['result']['record_id']==outcome['record_id']and i['result']['version']==outcome['version']and i['result']['mutation_receipt_id']==outcome['receipt_id']
    if spec.get('operator_action')!='expire-receipt':assert datetime.fromisoformat(i['expires_at'])-datetime.fromisoformat(i['created_at'])==timedelta(days=7)
    if not outcome['replay']:seen.append((scope,outcome['record_id'],outcome['version'],i['payload_digest']))
  for outcome in out[position-len(group):position]:
   if outcome['outcome']=='Committed':last=outcome['record_id']
 for record in after['tables']['record']:
  matching=[d for scope,id,version,d in seen if (*scope,id,version)==(record['scope_kind'],record['scope_id'],record['record_id'],record['version'])]
  if matching:assert len(set(matching))==1 and record['payload_sha256']==matching[0]
 if spec['id']=='G-original-replay':assert out[0]['receipt_id']==out[-1]['receipt_id']and out[-1]['replay']and out[-1]['version']==1
 if spec['id']=='I-concurrent-identical':assert len({o['receipt_id']for o in out})==1 and sorted(o['replay']for o in out)==[False,True]
 return dict(case=spec['id'],actual='PASS',native_executions=1,operations=len(out),counts=counts)
def validate(repo,output,binding,subset=None):
 result=json.loads((output/'RESULT.json').read_bytes());assert result['source']==binding['source']and result['tree']==binding['tree']and result['status']=='DEV08_TARGETED_NATIVE_COMPLETE_NOT_FULL_QUALIFICATION'
 specs={c['id']:c for c in cases(repo)};expected=binding['native_case_ids']if subset is None else subset;assert len(expected)==len(set(expected))and set(expected)<=set(specs)
 if subset is None:assert set(expected)==set(specs)and result['subset']is None
 else:assert result['subset']==subset
 assert len(result['cases'])==len(set(r['id']for r in result['cases']))
 for row in result['cases']:assert row['source']==binding['source']and row['tree']==binding['tree']and row['actual']=='PASS'and row['actual_exit']==0
 assert not result['uncompleted']
 for step in result['steps']:assert step['actual_exit']in step['expected_exits']
 assert (output/'logs/pg-version.stdout.txt').read_bytes().strip()==b'160008'
 assert b'e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33'in(output/'logs/image.stdout.txt').read_bytes()
 from dev08_inventory import native_paths
 driver=subprocess.check_output(['git','-C',str(repo),'show',binding['source']+':docs/development/DEV-08/qualification/dev08_native_driver.py']);version=re.search(rb"'driver_profile_version':([1-9][0-9]*)",driver);profile=int(version[1])if version else 1
 assert profile in(1,2,3,4)and result.get('driver_profile_version',1)==profile
 if profile>=4:assert(output/'logs/dev08-role-boundary.stdout.txt').read_text().splitlines()==['f|f|f|f|f','f|f|f|t|f']
 if profile>=3:assert(output/'logs/dev08-client-check-confirm.stdout.txt').read_bytes().strip()==b'100ms'
 assert {p.relative_to(output).as_posix()for p in output.rglob('*')if p.is_file()}==set(native_paths(repo,subset,profile))
 for p in output.rglob('*'):assert not p.is_symlink()
 ids=[r['id']for r in result['cases']];assert len(ids)==len(set(ids))and set(ids)==set(expected)
 historical=json.loads(subprocess.check_output(['git','-C',str(repo),'show',binding['source']+':docs/development/DEV-08/fixtures/native_cases.json']));historical={c['id']:c for c in historical}
 for id in expected:assert historical[id]==specs[id],'ACTUAL_SOURCE_CASE_DEFINITION_CHANGED'
 rows=[validate_case(output/'cases'/id,specs[id])for id in expected]
 for facts in rows:assert json.loads((output/'cases'/facts['case']/'FACTS.json').read_bytes())==facts
 assert re.fullmatch('[0-9a-f]{64}',result['native_binary_sha256'])
 for id in expected:
  metadata=json.loads((output/'logs'/(id+'-native.stdout.txt')).read_bytes());assert metadata=={'actual_exit':0,'uid':10001,'native_name':'dev08_transaction_real'}
 for step in result['steps']:
  exits=[0,1]if step['id'].startswith(('cleanup-container-','cleanup-volume-'))or step['id']=='cleanup-network'else[0]
  assert step['expected_exits']==exits and step['actual_exit']in exits
 cleanup=json.loads((output/'CLEANUP.json').read_bytes());assert cleanup['status']=='CLEANUP_COMPLETE'and cleanup['private_host_staging_absent']and cleanup['network_absent']and not cleanup['failures']
 return {'status':'DEV08_NATIVE_FACTS_VERIFIED','cases':rows,'isolated_name_executions':{'dev08_transaction_real':len(rows)}}
