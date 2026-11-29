"""Finite documentary checks only. No SQL, network, cryptographic or restore code."""
from pathlib import Path
from datetime import datetime,timedelta,timezone
import json,hashlib
import jsonschema
r=Path(__file__).resolve().parents[3];s=json.loads((r/'schemas/cold-restore.schema.json').read_text());d=s['$defs'];v=json.loads((r/'evidence/stream-4/COLD_RESTORE_VECTORS.json').read_text());inv=json.loads((r/'COLD_RESTORE_INVENTORY.json').read_text());ports=json.loads((r/'COLD_RESTORE_PORTS.json').read_text())['ports'];H=lambda x:hashlib.sha256(json.dumps(x,sort_keys=True,separators=(',',':')).encode()).hexdigest();T=lambda x:datetime.fromisoformat(x.replace('Z','+00:00'))
jsonschema.Draft202012Validator.check_schema(s)
for x in v['definitions']+v['full_bound_lease_trace']+v['state_fixtures']:jsonschema.Draft202012Validator({**d[x['definition']],'$defs':d},format_checker=jsonschema.FormatChecker()).validate(x['instance'])
refs=0
def walk(z):
 global refs
 if isinstance(z,dict):
  for k,x in z.items():
   if k=='$ref':assert x.startswith('#/$defs/') and x.split('/')[-1] in d;refs+=1
   else:walk(x)
 elif isinstance(z,list):
  for x in z:walk(x)
walk(s)
storage=(r/'COLD_RESTORE_STORAGE.md').read_text()
for e in inv['records']:
 if e['table'].startswith('external_cold.'):
  table=storage.split('CREATE TABLE '+e['table']+' (')[1].split('\n);')[0]
  for name in d[e['record']]['properties']:assert '\n '+name+' ' in table
 assert {f['name'] for f in e['fields']}==set(d[e['record']]['properties'])
 for f in e['fields']:assert f['schema']==d[e['record']]['properties'][f['name']]
for e in inv.get('transient_codecs',[]):
 q=d[e['record']];assert {f['name'] for f in e['fields']}==set(q.get('properties',{'items':q.get('items')}))
for p in ports:
 assert p['callers'] and p['guard'] and p['transport']['capture']=='DISABLED'
 for key in ['request_schema','result_schema','error_schema']:assert p[key].split('/')[-1] in d
assert len({p['id'] for p in ports})==len(ports)
def allowed(w):
 c=w['control'];case=w['case'];l=w['lease'];p=w['requester_proof'];a=w['authorizer_proof'];step=w['step'];now=T(w['now'])
 flags=['pin_verified','policy_current','profile_current','provider_signatures_verified','requester_current','authorizer_current','release_verified','backup_verified','host_permissions_verified','old_host_fence_confirmed','external_head_available']
 return all(w[x] for x in flags) and all([
 not w['effects_enabled'],not w['unresolved_previous'],c['state']=='RESTORE_LOCKED',case['state']=='OPEN',l['state']=='ACTIVE',now<T(l['expires_at']),now<T(case['expires_at']),now<T(step['ticket_expires_at']),c['auth_generation']==l['auth_generation']==w['external_auth_generation'],c['fence']==l['fence']==step['fence'],c['case_id']==l['case_id']==step['case_id']==case['id'],c['lease_id']==l['id']==step['lease_id'],p['id']==l['requester_proof_id'],a['id']==l['authorizer_proof_id'],p['roster_id']==l['requester_roster_id'],a['roster_id']==l['authorizer_roster_id'],p['subject']!=a['subject'],p['roster_id']!=a['roster_id'],p['fingerprint']!=a['fingerprint'],p['state']==a['state']=='BOUND',p['consume_receipt_id']==a['consume_receipt_id']==l['issue_receipt_id'],p['binding']==a['binding'],p['binding']['purpose']=='LEASE_APPROVE',p['binding_sha256']==a['binding_sha256']==H(p['binding']),p['auth_generation']==a['auth_generation']==l['parent_auth_generation'],l['auth_generation']==l['parent_auth_generation']+1,H(w['target'])==case['target_sha256']==l['target_sha256']==step['target_sha256'],step['expected_progress_sha256']==case['progress_sha256'],step['sequence']==case['progress_sequence']+1,case['progress_sequence']>=2,step['length_bytes']<=67108864,step['state']=='PREPARED',step['action']=='RESTORE_CHUNK'])
assert allowed(v['positive_missing_primary_model'])
assert v['positive_missing_primary_model']['primary_available'] is False
assert v['positive_missing_primary_model']['case']['rto_work_seconds']==0
for x in v['negative_models']:assert not allowed(x['model']),x['case']
# Missing-primary producer and long-resume constraints are separate from active execution predicate.
def lease_issue(two_fresh,independent,current,unused,same_binding,elapsed):return two_fresh and independent and current and unused and same_binding and 0<=elapsed<=120
assert lease_issue(True,True,True,True,True,119)
for args in [(False,True,True,True,True,119),(True,False,True,True,True,119),(True,True,False,True,True,119),(True,True,True,False,True,119),(True,True,True,True,False,119),(True,True,True,True,True,121),(True,True,True,True,True,-1)]:assert not lease_issue(*args)
def outcome(marker):return {'EXACT_COMMITTED':'ORIGINAL_RECEIPT_NO_SQL','AMBIGUOUS':'UNKNOWN_FENCED','PROVEN_ROLLBACK':'NEW_ATTEMPT_REQUIRES_CURRENT_TICKET'}[marker]
assert outcome('EXACT_COMMITTED')=='ORIGINAL_RECEIPT_NO_SQL' and outcome('AMBIGUOUS')=='UNKNOWN_FENCED'
def ready(control,ack_generation,head_generation,barriers,switch,effects):return control=='NORMAL' and ack_generation==head_generation and barriers and switch and effects is False
assert ready('NORMAL',5,5,True,True,False)
for args in [('REOPEN_PENDING',5,5,True,True,False),('NORMAL',4,5,True,True,False),('NORMAL',5,5,False,True,False),('NORMAL',5,5,True,False,False),('NORMAL',5,5,True,True,True)]:assert not ready(*args)
def genesis_ready(state,fence,case_id,lease_id,installation_verified,current_trust):
 return state=='NORMAL' and fence==0 and case_id is None and lease_id is None and installation_verified and current_trust
assert genesis_ready('NORMAL',0,None,None,True,True)
assert not genesis_ready('NORMAL',1,'completed-case',None,True,True)
assert not genesis_ready('NORMAL',0,None,None,False,True)
assert not genesis_ready('RESTORE_LOCKED',0,None,None,True,True)
def work_seconds(start,end):
 total=0;day=start.replace(hour=0,minute=0,second=0,microsecond=0)
 while day<end:
  if day.weekday()<5:total+=max(0,(min(end,day+timedelta(hours=15))-max(start,day+timedelta(hours=7))).total_seconds())
  day+=timedelta(days=1)
 return int(total)
assert work_seconds(T('2026-11-27T14:30:00Z'),T('2026-11-30T10:30:00Z'))==14400
assert work_seconds(T('2026-11-27T14:30:00Z'),T('2026-11-30T10:30:01Z'))>14400
assert (T('2026-11-29T07:00:00Z')-T('2026-11-28T00:00:00Z')).total_seconds()>86400
print(json.dumps({'scope':'DOCUMENTARY_SHAPES_AND_FINITE_MODELS_ONLY','result':'PASS','definitions':len(d),'full_shape_instances':len(v['definitions']),'full_lifecycle_shapes':len(v['state_fixtures']),'bound_trace_records':len(v['full_bound_lease_trace']),'negative_execution_models':len(v['negative_models']),'additional_lease_negatives':7,'readiness_negatives':5,'fixed_ports':len(ports),'inventory_records':len(inv['records']),'transient_codecs':len(inv.get('transient_codecs',[])),'local_refs':refs,'missing_primary_positive':True,'fresh_install_genesis_branch':'PASS','lost_ack_and_unknown_model':'PASS','RPO_RTO_boundaries':'PASS','SQL':'NOT_RUN','crypto':'NOT_RUN','runtime':'NOT_RUN','independent_review':'PENDING'},indent=2))
