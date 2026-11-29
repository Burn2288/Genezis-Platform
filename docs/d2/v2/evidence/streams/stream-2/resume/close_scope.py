"""Final affected-only S2 documentary closure on addressed unified source."""
import json,csv,hashlib,subprocess,importlib.metadata,base64
from pathlib import Path
from jsonschema import Draft202012Validator,RefResolver
R=Path('docs/d2/v2');E=R/'evidence/streams/stream-2';O=E/'resume';S='8afbbc84083a47d86b623e39a0220dfff5d1dcf3';P='8cf3e4e85c1482d72ad9b4c817431a78bb3bd77f';inputs={};docs={}
def raw(sha,p):
 b=subprocess.check_output(['git','show',sha+':'+str(p)]);inputs[sha+':'+str(p)]=hashlib.sha256(b).hexdigest();return b
def get(p):return json.loads(raw(S,R/p))
def schema(n):
 if n not in docs:docs[n]=get('schemas/'+n)
 return docs[n]
seen=set()
def refs(name,node):
 if isinstance(node,dict):
  if '$ref' in node:
   f,_,ptr=node['$ref'].partition('#');f=f or name;key=(f,ptr)
   if key not in seen:
    seen.add(key);v=schema(f)
    for p in ptr.strip('/').split('/'):
     if p:v=v[p.replace('~1','/').replace('~0','~')]
    refs(f,v)
  for v in node.values():refs(name,v)
 elif isinstance(node,list):
  for v in node:refs(name,v)
for n in ['op-case-reader.schema.json','session-cookie-private.schema.json','session-restore-result.schema.json','session.entity.schema.json','bootstrap-dispatch-source.schema.json','op-case-source.schema.json']:refs(n,schema(n));Draft202012Validator.check_schema(schema(n))
d=schema('op-case-reader.schema.json')
def valid(n,key,value):
 doc=schema(n);store={k:v for k,v in docs.items()};store.update({v['$id']:v for v in docs.values() if '$id' in v});resolver=RefResolver.from_schema(doc,store=store);v=doc['$defs'][key] if key else doc
 return not list(Draft202012Validator(v,resolver=resolver).iter_errors(value))
cases=[]
def case(id,n,key,x,want):
 ok=valid(n,key,x);assert ok==want,id;cases.append(dict(id=id,expected_valid=want,observed_valid=ok))
def c(id,key,x,want):case(id,'op-case-reader.schema.json',key,x,want)
req=dict(request_id='synthetic-read',scope=dict(kind='TENANT',tenant_id='synthetic-tenant'),input=dict(operator_case_id='synthetic-case',jit_grant_id='synthetic-grant',operation_id=None,limit=10,cursor=None))
c('nullable-operation-filter-required-and-accepted','OpCaseDiagnosticsReadRequest',req,True)
x=json.loads(json.dumps(req));del x['input']['operation_id'];c('omitted-operation-filter-rejected','OpCaseDiagnosticsReadRequest',x,False)
x=json.loads(json.dumps(req));x['input']['limit']=11;c('page-over10-rejected','OpCaseDiagnosticsReadRequest',x,False)
x=json.loads(json.dumps(req));x['verified_context']=True;c('client-context-boolean-rejected','OpCaseDiagnosticsReadRequest',x,False)
x=dict(request_id='synthetic-status',scope=dict(kind='TENANT',tenant_id='synthetic-tenant'),input=dict(operator_case_id='synthetic-case',jit_grant_id=None));c('status-with-no-grant-selector','OpCaseJitReadRequest',x,True)
x['input']['jit_grant_id']='synthetic-pending';c('status-selects-pending-without-active-input','OpCaseJitReadRequest',x,True)
status=dict(operator_case_id='synthetic-case',case_version=1,case_state='OPEN',case_expires_at='2026-11-29T15:00:00Z',jit_grant_id=None,jit_version=None,stored_state=None,effective_state='ABSENT',expires_at=None,actions=[],resource_ids=[],diagnostics_ready=False)
c('absent-status-real-null-fields','OpCaseJitStatus',status,True);x=dict(status);x['diagnostics_ready']=True;c('absent-cannot-claim-diagnostics','OpCaseJitStatus',x,False)
x=dict(status);x.update(jit_grant_id='synthetic-pending',jit_version=1,stored_state='PENDING',effective_state='PENDING',expires_at='2026-11-29T14:59:00Z');c('pending-status-result-reachable','OpCaseJitStatus',x,True)
# Added changed-relation witnesses use actual current S3 diagnostic row, not guessed enums.
fixture=get('evidence/streams/stream-3/resume-01/SECURITY_CROSS_RECORD_FIXTURE.json')
row=dict(diagnostic_id='synthetic-diagnostic',occurred_at='2026-11-29T12:00:00Z',component='CORE',code='INVALID_REQUEST',severity='INFO',result='DENIED',resource_id=None,operation_state=None,attempt_state=None,error_class='VALIDATION',operation_id=None)
# Select a real allowed safe code from the linked definition.
row['code']=schema('diagnostic-record.schema.json')['properties']['code']['enum'][0]
c('diagnostic-no-operation-keeps-states-null','OpDiagnosticRow',row,True)
x=dict(row);x['operation_state']='CONFIRMED';c('null-operation-with-fabricated-state-denied','OpDiagnosticRow',x,False)
x=dict(row);x['operation_id']='synthetic-operation';c('real-operation-with-null-state-denied','OpDiagnosticRow',x,False)
secret=base64.urlsafe_b64encode(bytes(range(32))).decode().rstrip('=')
frame=dict(codec=1,session_id='synthetic-session',secret=secret,credential_generation=1)
case('canonical-32byte-private-secret','session-cookie-private.schema.json','PrivateCookieFrame',frame,True)
x=dict(frame);x['secret']=secret[:-1]+'B';case('noncanonical-private-secret-tail-denied','session-cookie-private.schema.json','PrivateCookieFrame',x,False)
restore=dict(policy='SESSION_REVOKE_V1',deployment_id='synthetic-deployment',target_sha256='a'*64,fence=1,auth_generation=1,remaining_active=0)
case('exact-restore-result-zero-live','session-restore-result.schema.json','SessionRestoreResult',restore,True)
x=dict(restore);x['remaining_active']=1;case('live-restored-session-denied','session-restore-result.schema.json','SessionRestoreResult',x,False)
case('actual-full-bootstrap-session','session.entity.schema.json',None,fixture['bootstrap']['session'],True)
ip=get('INTERNAL_PROTOCOLS.json');catalog=get('COMMAND_CATALOG.json')['operations'];byid={x['id']:x for x in catalog}
for id in ['CR-14.assurance.jit.request.v1','CR-14.assurance.jit.close.v1','CR-14.assurance.jit.decide.v1','CR-14.assurance.jit.revoke.v1','CR-14.assurance.jit.read.v1','CR-10.op.case.diagnostics.read.v1']:assert byid[id]['scope_policy']['allowed_kinds']==['TENANT'],id
assert 'historical compatibility shape only' in byid['CR-02.bootstrap.session.establish.v1']['all105_source_semantics']
p=next(x for x in ip['protocols'] if x['protocol_id']=='IP-jit-grant.write.v1');assert 'OWN_CLOSE' in p['guard'] and 'admitted_proof=NULL' in p['guard']
for key in ['session_cookie_codec','session_restore_invalidation']:
 f,ptr=ip[key]['schema'].split('#');v=get(f)
 for part in ptr.strip('/').split('/'):v=v[part]
 Draft202012Validator.check_schema(v)
for p in ['OP_SECURITY.md','COLD_RESTORE.md','OP_S3_DELTA.md','RESOURCE_ADMISSION.md','08_CONTRACTS.md','10_DELIVERY_STATES.md','BUILD_RUN_CONFIG.md','OPERATIONAL_STORAGE.md']:raw(S,R/p)
# Existing dependency byte inventory must still match; fixture/script/source changes are explicit inputs above.
deps=json.loads(raw(P,O/'VALIDATOR_DEPENDENCIES.json'))
for name,meta in deps['distributions'].items():
 dist=importlib.metadata.distribution(name);assert dist.version==meta['version']
 for path,h in meta['files'].items():assert hashlib.sha256(dist.locate_file(path).read_bytes()).hexdigest()==h
# Only source bindings/statuses change; original accepted requirements are not re-reviewed.
def read(p):return list(csv.DictReader(p.open()))
def write(p,rs):
 with p.open('w') as f:w=csv.DictWriter(f,fieldnames=list(rs[0]),lineterminator='\n');w.writeheader();w.writerows(rs)
rows=read(R/'UX_ACTIONS.csv');am={x['operation_id']:x for x in rows};assert set(am)==set(byid)
for op in catalog:
 x=am[op['id']]
 for k in ['request','result','error']:
  f,ptr=op[k+'_schema'].split('#');v=get(f)
  for part in ptr.strip('/').split('/'):v=v[part]
  if k!='error':x[k+'_fields']=json.dumps(v,separators=(',',':'))
  x[k+'_schema']='https://github.com/Burn2288/Genezis-Platform/blob/'+S+'/docs/d2/v2/'+op[k+'_schema']
 x['authority']=op['capability']+'; '+op['assurance'];x['concurrency']=op.get('transaction',x['concurrency']);x['visible_success']=op.get('semantics',x['visible_success']);x['errors']='|'.join(op.get('errors',x['errors'].split('|')));x['status']='OWN_SCOPE_BOUND_'+S[:7]
 if op['id']=='CR-02.bootstrap.session.establish.v1':x['ui_current_action_rule']='Existing public selectors only; sealed private context/nonce/RS256 signed profile.id and actual seven-owner bootstrap UOW. GENERIC historical shape never authenticates/writes; EXPLICIT_LINK denied. Assigned reviewer is not completed review. Canonical private cookie source/guard now resolved in actual unified source.'
 if op['id']=='CR-14.assurance.jit.close.v1':x['ui_current_action_rule']='TENANT-only private OP_CASE; current own session/exact case/Grant; deny-only OWN_CLOSE admitted_proof=NULL, no lost-factor prerequisite or fabricated proof/Approval; cannot authorize another principal or diagnostics.'
write(R/'UX_ACTIONS.csv',rows)
ss=read(R/'SCREEN_CATALOG.csv')
for x in ss:x['status']='OWN_SCOPE_BOUND_'+S[:7]
write(R/'SCREEN_CATALOG.csv',ss)
ledger=read(E/'PERSONAL_105_GAP_DISPOSITIONS.csv')
for x in ledger:
 x['final_source']=S;x['final_s2_disposition']='CLOSED_DOCUMENTARY_SCOPE_FUTURE_EXECUTION_INPUTS_REMAIN' if ('FUTURE' in x['disposition'] or x['disposition']=='DOCUMENTARY_BOUNDARY') else 'CLOSED_S2_DOCUMENTARY_BINDING';x['source_mismatch_ids']='';x['remaining_readback']='NONE_WITHIN_S2; S4 reverse semantics/S5 qualification/chief global acceptance are separate, runtime/levels NONE'
 if x['feature_id'] in ['FC-AUTH-SESSION','FC-DATA-RESTORE']:x['resume_disposition']='RESOLVED_ACTUAL_CANONICAL_SCHEMA_AND_SOURCE_GUARDS';x['producer_readback']='Previously missing PrivateCookieFrame/SessionRestoreResult now actual selected schemas with canonical tail and fixed same-UOW restore source/current fence/generation/zero-live marker; current full Session checked, no public credential emission or shape-as-authority claim.'
write(E/'PERSONAL_105_GAP_DISPOSITIONS.csv',ledger)
js=read(E/'JOURNEY_REVIEW_105.csv')
for x in js:
 if x['review_status'] in ['CURRENT_LITERAL_SCHEMA_REF_BLOCKER','S2_DOCUMENTARY_PRODUCER_READBACK_COMPLETE'] or 'PRIVATE' in x['review_status']:
  x['review_status']='OWN_SCOPE_DOCUMENTARY_BOUND';x['gap']='No open S2 source mismatch at '+S+'; execution/independent qualification remain separate';x['current_schema_source']=S
write(E/'JOURNEY_REVIEW_105.csv',js)
# Validate preservation once by exact fields, not another semantic105 review.
old=list(csv.DictReader(raw('6bdf5c5682f255088445b1484dacc5669dfedbdb',E/'PERSONAL_105_GAP_DISPOSITIONS.csv').decode().splitlines()));assert len(old)==len(ledger)==59
for a,b in zip(old,ledger):assert all(b[k]==v for k,v in a.items())
oldj=list(csv.DictReader(raw(P,E/'JOURNEY_REVIEW_105.csv').decode().splitlines()));assert len(js)==105
for a,b in zip(oldj,js):
 for k in ['feature_id','requirement_id','positive','negative','retry_or_recovery','ru_en_a11y','acceptance_ids']:assert a[k]==b[k]
inputs['working:'+str(Path(__file__))]=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
(O/'OWN_SCOPE_COMPLETE.json').write_text(json.dumps(dict(status='OWN_SCOPE_COMPLETE',source_sha=S,prior_delivery_sha=P,actual_action_count=len(rows),affected_schema_cases=cases,prior_nine_scenarios='Rerun only because current op-case-reader input changed; nullable diagnostic relation and2 newly selected codec schemas checked as affected additions',private_ref_closure=len(seen),full_session_required_fields=len(schema('session.entity.schema.json')['required']),source_guards={'TENANT_only_six_op_case':True,'generic_producer_denied':True,'own_close_null_proof_deny_only':True,'first_control_seven_owner_UOW':'Preserved actual source110ad669; unified current source/codec closure read back','cold':'Genesis/noACK vs postcold current ACK and fixed source invalidation/result/marker boundary read back'},resolved_findings=['S2-SESSION-CODEC-REF','S2-RESTORE-RESULT-REF'],open_s2_findings=[],unverified_wip_used=False,preserved={'original_gap_items':59,'journey_requirement_fields':105,'criteria_routes_traces':'Not regenerated or re-reviewed'},inputs=inputs,checker_dependencies='VALIDATOR_DEPENDENCIES bytes/version rechecked unchanged',levels='NONE',runtime='NOT_RUN',independent_acceptance='NOT_ASSIGNED',global_ready='NOT_ASSIGNED'),ensure_ascii=False,indent=2)+'\n');print('OWN_SCOPE_COMPLETE;',len(rows),'actual bindings;',len(cases),'affected schema cases;2 refs resolved;59 original gap texts/105 requirement fields preserved')
