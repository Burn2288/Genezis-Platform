"""Independent actual dispatcher wire/trace and complete PostgreSQL state checks."""
import json,math,re,sys
from pathlib import Path
sys.dont_write_bytecode=True
from dev09_common import ROOT,read,sha,git
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'DEV-08/qualification'))
from dev08_observer import decode,same_database,linked,unchanged
STAGES=['Received','Bounded','Selected','Validated','Admitted','ExecutionEntered','OutputChecked','Released']

def cases(repo):
 rows=read(repo,ROOT/'fixtures/native_cases.json')['cases'];assert len(rows)==len({r['id']for r in rows})
 return rows

def backend(probes):
 assert type(probes)is list and 1<=len(probes)<=60
 elapsed=0
 for i,p in enumerate(probes):
  assert set(p)=={'attempt','count','query_timeout_seconds','elapsed_seconds'}and type(p['attempt'])is int and p['attempt']==i
  assert type(p['count'])is int and p['count']>=0
  end=p['elapsed_seconds'];timeout=p['query_timeout_seconds']
  assert type(end)in(int,float)and math.isfinite(end)and elapsed<=end<=5.000002
  assert type(timeout)in(int,float)and math.isfinite(timeout)and 0<timeout<=1 and timeout<=5-elapsed+.000002
  if timeout<1:assert 5-timeout<=end+.000002
  if i<len(probes)-1:assert p['count']>0
  elapsed=end
 assert probes[-1]['count']==0

def pg_checks(before,after,spec,observations):
 same_database(before,after);linked(before);counts=linked(after)
 kind=spec['expected'].get('pg_assertion')
 if kind is None:
  unchanged(before,after);return counts
 b=before['tables'];a=after['tables']
 assert b['authority']==a['authority']
 writes=kind in ('commit','replay','payload-conflict','stale-cas','ack-loss')
 if not writes:unchanged(before,after)
 else:
  for name in ['record','idempotency_record','mutation_receipt','audit_event','event']:assert len(a[name])-len(b[name])==1
  row=a['idempotency_record'][-1]
  assert row['command_id']==spec['expected']['selected_child']and row['contract_version']==spec['expected']['selected_version']
  assert row['scope_id']=='fixture-tenant-a'and row['actor_id']=='fixture-actor-a'and row['client_key']=='dev09-key'
  receipt=next(r for r in a['mutation_receipt']if r['id']==row['mutation_receipt_id'])
  assert receipt['command_id']==row['command_id']
  for o in observations:
   if o['outcome']=='Success':
    out=o['wire']['result'];assert out['receipt_id']==receipt['id']and out['record_id']==receipt['aggregate_id']and out['version']==receipt['aggregate_version']
  if kind=='replay':assert len(observations)==2 and observations[0]['wire']['result']['replay']is False and observations[1]['wire']['result']['replay']is True and observations[0]['wire']['result']['receipt_id']==observations[1]['wire']['result']['receipt_id']
  if kind in ('payload-conflict','stale-cas'):assert len(observations)==2 and observations[0]['outcome']=='Success'and observations[1]['outcome']=='Error'
 if kind=='commit-rejected':assert observations[-1]['commit_status']=='Rejected'
 if kind=='ack-loss':assert observations[0]['outcome']=='Error'and observations[0]['commit_status']=='NotConfirmed'
 if kind=='audit-denial':assert observations[-1]['outcome']=='Error'and observations[-1]['commit_status']=='NotAttempted'
 return counts

def validate_case(folder,spec):
 backend(json.loads((folder/'BACKEND_ABSENCE.json').read_bytes()))
 before=decode((folder/'before.json').read_bytes());after=decode((folder/'after.json').read_bytes())
 raw=(folder/'stdout.txt').read_bytes();assert re.findall(rb'^test (\S+) \.\.\.',raw,re.M)==[b'dev09_dispatch_real']and b'1 passed; 0 failed; 0 ignored;'in raw
 markers=re.findall(rb'^DEV09_OBSERVATIONS (.+)$',raw,re.M);assert len(markers)==1
 evidence=json.loads(markers[0]);assert evidence['case_id']==spec['id']and evidence['requested_child']==spec['request']['child']and evidence['requested_version']==spec['request']['version']
 observations=evidence['observations'];assert observations
 trace=(folder/'syscalls.txt').read_text();assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1 and not re.search(r'\b(?:bind|listen|accept4?)\(',trace)
 for o in observations:
  if o['outcome']in ('Success','Error'):
   stages=o['trace'];assert type(stages)is list and stages==STAGES[:len(stages)]and stages
   if o['outcome']=='Success':assert stages==STAGES and isinstance(o['wire'],dict)
   else:assert 'wire'not in o and o['commit_status']in ('NotAttempted','Rejected','NotConfirmed','Confirmed')
 expected=spec['expected'];last=observations[-1]
 assert last['outcome']==expected['outcome']
 if last['outcome']=='RegistryValid':assert last['registered_count']==4
 for name in ['code','trace']:
  if name in expected:assert last[name]==expected[name]
 if 'result'in expected:assert last['wire']==expected['result']
 # S4-owned actual handler/scoped-view counters are required; entering execution
 # or a producer PASS boolean is not a substitute for invocation observations.
 if 'handler_calls'in expected:
  counters=evidence['execution_counters'];assert set(counters)=={'handler_calls','foreign_reads','external_effects'}
  assert counters=={'handler_calls':expected['handler_calls'],'foreign_reads':0,'external_effects':0}
 counts=pg_checks(before,after,spec,observations)
 return dict(case=spec['id'],group=spec['group'],native_executions=1,actual_exit=0,observations=observations,atomic_counts=counts)

def validate(repo,output,binding,subset=None):
 from dev09_inventory import native_paths
 result=read(output,'RESULT.json');assert result['source']==binding['source']and result['tree']==binding['tree']and result['status']=='DEV09_TARGETED_NATIVE_COMPLETE_NOT_FULL_QUALIFICATION'
 specs={c['id']:c for c in cases(repo)};expected=list(specs)if subset is None else subset
 assert result['subset']==subset and not result['uncompleted']
 assert len(result['cases'])==len({r['id']for r in result['cases']})and {r['id']for r in result['cases']}==set(expected)
 assert {p.relative_to(output).as_posix()for p in output.rglob('*')if p.is_file()}==set(native_paths(repo,subset))
 for p in output.rglob('*'):assert not p.is_symlink()
 for r in result['cases']:assert r['source']==binding['source']and r['tree']==binding['tree']and r['actual']=='PASS'and r['actual_exit']==0
 for step in result['steps']:assert step['actual_exit']in step['expected_exits']
 assert (output/'logs/pg-version.stdout.txt').read_bytes().strip()==b'160008'
 assert (output/'logs/dev08-role-boundary.stdout.txt').read_text().splitlines()==['f|f|f|f|f','f|f|f|t|f']
 for id in expected:
  facts=validate_case(output/'cases'/id,specs[id]);assert read(output,'cases/'+id+'/FACTS.json')==facts
  assert read(output,'logs/'+id+'-native.stdout.txt')=={'actual_exit':0,'uid':10001,'native_name':'dev09_dispatch_real'}
 clean=read(output,'CLEANUP.json');assert clean['status']=='CLEANUP_COMPLETE'
 return dict(source=binding['source'],tree=binding['tree'],isolated_name_executions={'dev09_dispatch_real':len(expected)},case_ids=expected,production_ready=False,achieved_level='NONE')
