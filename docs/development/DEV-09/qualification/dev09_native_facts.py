"""Independent actual dispatcher wire/trace and complete PostgreSQL state checks."""
import json,math,re,sys
from pathlib import Path
sys.dont_write_bytecode=True
from dev09_common import ROOT,read,sha,git
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'DEV-08/qualification'))
from dev08_observer import decode,same_database,linked,unchanged
from dev08_native_facts import digest
STAGES=['Received','Bounded','Selected','Validated','Admitted','ExecutionEntered','OutputChecked','Released']

def cases(repo):
 rows=read(repo,ROOT/'fixtures/native_cases.json')['cases'];assert len(rows)==len({r['id']for r in rows})
 for row in rows:assert re.fullmatch('[A-O]-[A-Za-z0-9-]+',row['id'])and row['group']==row['id'][0]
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

def schema_metadata(repo,meta):
 from decimal import Decimal
 contracts=read(repo,ROOT/'fixtures/schema_bindings.json');contract=contracts[meta['child']]
 assert Decimal(meta['version'])==1 and meta['manifest']=='V2'and Decimal(meta['generation'])>=1
 assert re.fullmatch('[0-9a-f]{64}',meta['fingerprint'])and meta['owner']=='MOD-06'and meta['lane']=='Normal'
 assert meta['handler_id']==contract['handler_id']and meta['kind']==contract['kind']
 source=(repo/'crates/runtime/src/command_dispatch/execution.rs').read_text()
 for role,record in contract['roles'].items():
  actual=re.search(r'const '+record['constant']+r': &str = r#"(.*?)"#;',source,re.S);assert actual is not None
  assert actual[1]==record['source']and sha(actual[1].encode())==record['sha256']
  assert meta[role+'_schema']==record['reference']and meta[role+'_sha256']==record['sha256']

def closed_wire(value,schema):
 kind=schema['type']
 if kind=='object':
  assert type(value)is dict and set(schema.get('required',[]))<=set(value)
  assert not(set(value)-set(schema['properties']))and schema['additionalProperties']is False
  for key,child in value.items():closed_wire(child,schema['properties'][key])
 elif kind=='string':
  assert type(value)is str;value.encode('utf-8')
  assert schema.get('minLength',0)<=len(value)<=schema.get('maxLength',len(value))
 elif kind=='integer':assert type(value)is int and schema.get('minimum',value)<=value<=schema.get('maximum',value)
 elif kind=='boolean':assert type(value)is bool
 elif kind=='null':assert value is None
 else:raise AssertionError('UNSUPPORTED_OBSERVER_SCHEMA')
 if 'const'in schema:assert type(value)is type(schema['const'])and value==schema['const']
 if 'enum'in schema:assert value in schema['enum']

def observation(repo,o):
 if o['outcome']not in ('Success','Error'):return
 stages=o['trace'];assert type(stages)is list and stages==STAGES[:len(stages)]and stages
 assert type(o['handler_calls'])is int and 0<=o['handler_calls']<=1
 if 'ExecutionEntered'not in stages:assert o['handler_calls']==0
 if o['outcome']=='Success':
  assert stages==STAGES and isinstance(o['wire'],dict)and o['handler_calls']==1
  assert o['commit_status']==('Confirmed'if o['selected']['kind']=='ProtectedMutation'else'NotAttempted')
 else:assert 'wire'not in o and o['commit_status']in ('NotAttempted','Rejected','NotConfirmed','Confirmed')
 if 'Selected'in stages:
  assert o['selected']is not None;schema_metadata(repo,o['selected'])
  if o['outcome']=='Success':
   schema=read(repo,ROOT/'fixtures/schema_bindings.json')[o['selected']['child']]['roles']['result']['source'];closed_wire(o['wire'],json.loads(schema))
 else:assert o['selected']is None and o['handler_calls']==0

def registry_record(probe,activation=False):
 from decimal import Decimal
 for label in ('before','after'):
  record=probe[label];assert set(record)=={'fingerprint','generation','count'}and re.fullmatch('[0-9a-f]{64}',record['fingerprint'])
  assert Decimal(record['generation'])>=1 and type(record['count'])is int and record['count']>0
 assert Decimal(probe['held_generation'])==Decimal(probe['before']['generation'])and probe['held_count']==probe['before']['count']
 if activation:
  assert probe['error']is None and Decimal(probe['after']['generation'])==Decimal(probe['before']['generation'])+1
  assert probe['after']['count']==probe['before']['count']+1 and probe['after']['fingerprint']!=probe['before']['fingerprint']
 else:assert probe['error']is not None and probe['before']==probe['after']

def pg_checks(before,after,spec,observations,folder):
 same_database(before,after);linked(before);counts=linked(after)
 kind=spec['expected'].get('pg_assertion')
 if kind is None:unchanged(before,after);return counts
 b=before['tables'];a=after['tables'];assert b['authority']==a['authority']
 writes=kind in ('commit','owner-commit','update','replay','payload-conflict','stale-cas','ack-loss','confirmed-revoke')
 for row in a['authority']+b['authority']:
  for field in ('allowed','revoked','deleted','restore_ready'):assert type(row[field])is bool
  assert type(row['contract_version'])is int and row['contract_version']==1 and type(row['epoch'])is int and row['epoch']>=1
 if not writes:unchanged(before,after)
 else:
  for name in ['record','idempotency_record','mutation_receipt','audit_event','event']:
   assert len(a[name])-len(b[name])==(1 if name=='record'or kind!='update'else 2)
  scope='fixture-owner-a'if kind=='owner-commit'else'fixture-tenant-a'
  assert all(r['scope_id']==scope and r['actor_id']=='fixture-actor-a'for r in a['idempotency_record'])
  expected_children={'dev08.fixture.create.v1','dev08.fixture.update.v1'}if kind=='update'else{spec['expected']['selected_child']}
  assert {r['command_id']for r in a['idempotency_record']}==expected_children
  assert all(r['contract_version']==1 for r in a['idempotency_record'])
  from datetime import datetime,timedelta
  payload=json.loads(spec['request']['wire'])
  for claim in a['idempotency_record']:
   update=claim['command_id']=='dev08.fixture.update.v1'
   assert claim['scope_kind']==('GLOBAL_OWNER'if kind=='owner-commit'else'TENANT')
   assert claim['client_key']==('dev09-update-key'if update else payload['idempotency_key'])
   expected_value=42 if update else payload['input']['value']
   expected_target=a['record'][0]['record_id']if update else None
   assert claim['target_key']==expected_target and claim['payload_digest']==digest({'expected':'1','value':expected_value},expected_target)
   assert datetime.fromisoformat(claim['expires_at'])-datetime.fromisoformat(claim['created_at'])==timedelta(days=7)
  for record in a['record']:
   matching=[i for i in a['idempotency_record']if i['result']['record_id']==record['record_id']and i['result']['version']==record['version']]
   assert len(matching)==1 and record['payload_sha256']==matching[0]['payload_digest']
   assert record['version']==(2 if kind=='update'else 1)
  for o in observations:
   if o['outcome']=='Success':
    out=o['wire']['result'];receipt=next(r for r in a['mutation_receipt']if r['id']==out['receipt_id'])
    claim=next(r for r in a['idempotency_record']if r['mutation_receipt_id']==receipt['id'])
    assert receipt['command_id']==claim['command_id']==o['selected']['child']and claim['contract_version']==1
    assert out['record_id']==receipt['aggregate_id']and out['version']==receipt['aggregate_version']
    assert o['commit_status']=='Confirmed'
  if kind=='replay':assert len(observations)==2 and observations[0]['wire']['result']['replay']is False and observations[1]['wire']['result']['replay']is True and observations[0]['wire']['result']['receipt_id']==observations[1]['wire']['result']['receipt_id']
  if kind in ('payload-conflict','stale-cas'):assert len(observations)==2 and observations[0]['outcome']=='Success'and observations[1]['outcome']=='Error'
  if kind in ('replay','payload-conflict','stale-cas'):
   original=decode((folder/'operator-before.json').read_bytes());operator_after=decode((folder/'operator-after.json').read_bytes());unchanged(original,operator_after);unchanged(original,after)
 if kind=='commit-rejected':assert observations[-1]['commit_status']=='Rejected'
 if kind=='ack-loss':
  assert len(observations)==2 and observations[0]['outcome']=='Error'and observations[0]['commit_status']=='NotConfirmed'
  assert observations[1]['wire']['result']['replay']is True
  durable=decode((folder/'ack-durable-before-drop.json').read_bytes());unchanged(durable,after)
  held=read(folder,'ack-held-after-durable.json');report=read(folder,'ack-proxy-report.json')
  assert held['mode']=='hold'and held['held_bytes']>0 and held['server_bytes']>held['forwarded_server_bytes']
  assert report['status']=='STOPPED'and report['closed_pairs']==1 and report['packet_buffers_persisted']is False
  pending=read(folder,'ack-barrier-observations.json');assert any('|advisory|active|t'in p['stdout']for p in pending)
 if kind=='confirmed-revoke':
  assert len(observations)==1 and observations[0]['outcome']=='Error'and observations[0]['commit_status']=='Confirmed'and 'wire'not in observations[0]
  durable=decode((folder/'ack-durable-before-release.json').read_bytes());unchanged(durable,after)
  assert (folder/'source-revoked-before-ack.txt').read_bytes()==b'REVOKED\n'
  released=read(folder,'ack-released-after-source-revoke.json');assert released['mode']=='pass'and released['control_epoch']==3
 if kind=='audit-denial':assert observations[-1]['outcome']=='Error'and observations[-1]['commit_status']=='NotAttempted'
 return counts

def validate_case(folder,spec):
 backend(json.loads((folder/'BACKEND_ABSENCE.json').read_bytes()))
 before=decode((folder/'before.json').read_bytes());after=decode((folder/'after.json').read_bytes())
 raw=(folder/'stdout.txt').read_bytes();assert re.findall(rb'^test (\S+) \.\.\.',raw,re.M)==[b'dev09_dispatch_real']and b'1 passed; 0 failed; 0 ignored;'in raw
 markers=re.findall(rb'DEV09_OBSERVATIONS (.+)$',raw,re.M);assert len(markers)==1
 evidence=json.loads(markers[0]);assert evidence['case_id']==spec['id']and evidence['requested_child']==spec['request']['child']and evidence['requested_version']==spec['request']['version']
 observations=evidence['observations'];assert observations
 trace=(folder/'syscalls.txt').read_text();assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1 and not re.search(r'\b(?:bind|listen|accept4?)\(',trace)
 repo=Path(__file__).resolve().parents[4]
 for index,o in enumerate(observations):
  observation(repo,o)
  if o['outcome']in ('Success','Error')and o['selected']is not None:
   child=spec['request']['child']
   if spec['request']['mode']=='update-success'and index==0:child='dev08.fixture.create.v1'
   if spec['request']['mode']=='stale-cas'and index==1:child='dev08.fixture.update.v1'
   assert o['selected']['child']==child
   if o['outcome']=='Success':
    wire=json.loads(spec['request']['wire']);assert o['wire']['request_id']==wire['request_id']and o['wire']['scope_id']==wire['scope_id']
 expected=spec['expected'];last=observations[-1]
 if spec['group']=='D':assert last['lookup_error']=='UnknownCommand'
 if spec['group']=='E':assert last['lookup_error']=='UnsupportedCommandVersion'
 assert last['outcome']==expected['outcome']
 if last['outcome']=='RegistryValid':assert last['registered_count']==4
 for name in ['code','trace']:
  if name in expected:assert last[name]==expected[name]
 if 'result'in expected:assert last['wire']==expected['result']
 if 'handler_calls'in expected:
  if last['outcome']=='ReservedLanesDenied':
   assert all(p['error']is not None for p in last['probes'])
  else:assert type(last['handler_calls'])is int and last['handler_calls']==expected['handler_calls']
 if last['outcome']=='RegistryConflict':registry_record(last['probe']);assert last['probe']['error']=='RegistryConflict'
 if last['outcome']=='GenerationChecked':registry_record(last['stale']);registry_record(last['activation'],True);assert last['stale']['error']=='GenerationConflict'
 if last['outcome']=='ReservedLanesDenied':
  assert len(last['probes'])==3
  for probe in last['probes']:registry_record(probe)
 if last['outcome']=='PolicyBoundaryChecked':
  assert last['handler_calls']==0
  if 'dispatch'in last:
   o=last['dispatch'];observation(repo,o);assert o['outcome']=='Error'and o['code']=='Forbidden'and o['handler_calls']==0 and o['trace']==STAGES[:5]
  else:assert last['error']=='BindingMismatch'
 if last['outcome']=='ExtensionChecked':
  assert last['before_count']==1 and last['after_count']==2 and last['before_fingerprint']!=last['after_fingerprint']
  for name in ['old_echo','missing','new_echo','extension']:observation(repo,last[name])
  assert last['old_echo']['wire']==last['new_echo']['wire']
  assert last['missing']['outcome']=='Error'and last['missing']['lookup_error']=='UnknownCommand'and last['missing']['handler_calls']==0
  assert last['extension']['wire']['result']=={'length':10}
  assert last['extension']['selected']['handler_id']!=last['new_echo']['selected']['handler_id']
  assert last['extension']['selected']['result_sha256']!=last['new_echo']['selected']['result_sha256']
 if last['outcome']=='RedactionChecked':
  observation(repo,last['dispatch']);assert last['dispatch']['outcome']=='Error'and last['dispatch']['handler_calls']==0
  assert 'DEV09_PRIVATE_CANARY'not in last['display']and 'DEV09_PRIVATE_CANARY'not in last['dispatch']['debug']
 if spec['group']!='N':assert not re.search(r'\bconnect\(',trace),'READ_OR_DENIAL_USED_NETWORK'
 counts=pg_checks(before,after,spec,observations,folder)
 return dict(case=spec['id'],group=spec['group'],native_executions=1,actual_exit=0,observations=observations,atomic_counts=counts)

def validate(repo,output,binding,subset=None):
 from dev09_inventory import native_paths
 result=read(output,'RESULT.json');assert result['source']==binding['source']and result['tree']==binding['tree']and result['status']=='DEV09_TARGETED_NATIVE_COMPLETE_NOT_FULL_QUALIFICATION'
 specs={c['id']:c for c in cases(repo)};expected=binding.get('native_case_ids',list(specs))if subset is None else subset
 assert len(expected)==len(set(expected))and set(expected)<=set(specs)
 if subset is None:assert expected==list(specs)
 assert result['subset']==subset and not result['uncompleted']and result['qualification']is False and result['ready']is False
 assert len(result['cases'])==len({r['id']for r in result['cases']})and {r['id']for r in result['cases']}==set(expected)
 assert {p.relative_to(output).as_posix()for p in output.rglob('*')if p.is_file()}==set(native_paths(repo,subset))
 for p in output.rglob('*'):assert not p.is_symlink()
 for r in result['cases']:assert r['source']==binding['source']and r['tree']==binding['tree']and r['actual']=='PASS'and r['actual_exit']==0
 for step in result['steps']:
  exits=[0,1]if step['id'].startswith(('cleanup-container-','cleanup-volume-'))or step['id']=='cleanup-network'else[0]
  assert step['expected_exits']==exits and all(type(x)is int for x in step['expected_exits'])and type(step['actual_exit'])is int and step['actual_exit']in exits and step['private_stdin_recorded']is False
 assert result['driver_profile_version']==4 and re.fullmatch('[0-9a-f]{64}',result['native_binary_sha256'])
 assert set(result['runtime_library_sha256'])=={'ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1'}
 assert all(re.fullmatch('[0-9a-f]{64}',h)for h in result['runtime_library_sha256'].values())
 assert b'e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33'in(output/'logs/image.stdout.txt').read_bytes()
 assert (output/'logs/dev08-client-check-confirm.stdout.txt').read_bytes().strip()==b'100ms'
 assert (output/'logs/pg-version.stdout.txt').read_bytes().strip()==b'160008'
 assert (output/'logs/dev08-role-boundary.stdout.txt').read_text().splitlines()==['f|f|f|f|f','f|f|f|t|f']
 for id in expected:
  facts=validate_case(output/'cases'/id,specs[id]);assert read(output,'cases/'+id+'/FACTS.json')==facts
  metadata=read(output,'logs/'+id+'-native.stdout.txt');assert type(metadata['actual_exit'])is int and type(metadata['uid'])is int and metadata=={'actual_exit':0,'uid':10001,'native_name':'dev09_dispatch_real'}
 clean=read(output,'CLEANUP.json');assert clean['status']=='CLEANUP_COMPLETE'and clean['private_host_staging_absent']is True and clean['network_absent']is True and clean['failures']==[]
 assert clean['absence_checks']
 for row in clean['absence_checks']:assert type(row['actual_exit'])is int and row['actual_exit']==row['expected_exit']==1
 return dict(source=binding['source'],tree=binding['tree'],isolated_name_executions={'dev09_dispatch_real':len(expected)},case_ids=expected,production_ready=False,achieved_level='NONE')
