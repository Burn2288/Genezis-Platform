"""Bind published S4 private UX definitions; common producer integration remains pending."""
import csv,json,hashlib,subprocess,posixpath
from pathlib import Path
R=Path('docs/d2/v2');E=R/'evidence/streams/stream-2';O=E/'resume';S='673a987ed51926452e4e9a107049bc1e5fb7e191';C='fa09ddae28765d35133a52ce5e535752a380c003';A='8a9427856dc5ded821d5bd3460635331a5e9a437';P='95c3184b036e57216bae956ae4fc54ffb0db5b8e';inputs={};unavailable=[]
def blob(sha,p):
 b=subprocess.check_output(['git','show',sha+':'+str(p)],stderr=subprocess.DEVNULL);inputs[sha+':'+str(p)]=hashlib.sha256(b).hexdigest();return b
def get(sha,p):return json.loads(blob(sha,p))
def read(p):return list(csv.DictReader(p.open()))
def write(p,rs):
 with p.open('w') as f:w=csv.DictWriter(f,fieldnames=list(rs[0]),lineterminator='\n');w.writeheader();w.writerows(rs)
d=get(S,R/'schemas/op-case-reader.schema.json');bs=get(S,R/'schemas/bootstrap-telegram-identity-source.schema.json');ports=get(S,R/'OP_INTERNAL_PORTS.json')
for n in ['12_AUTH_PRIVACY.md','OP_SECURITY.md','COLD_RESTORE.md','OP_S3_DELTA.md','OP_INVENTORY.json','schemas/session-cookie-private.schema.json','schemas/session-restore-result.schema.json']:
 try:blob(S,R/n)
 except subprocess.CalledProcessError:
  # Explicit unchanged common codec source is separate from S4 security semantics.
  try:blob(C,R/n)
  except subprocess.CalledProcessError:unavailable.append({'path':str(R/n),'sources_checked':[S,C],'status':'NOT_PRESENT_PRIVATE_CODEC_INTEGRATION_READBACK_REQUIRED'})
blob(A,R/'OPERATIONAL_STORAGE.md');blob('1c3677e',R/'INTERNAL_PROTOCOLS.json')
for n in ['UX_ACTIONS.csv','SCREEN_CATALOG.csv','evidence/streams/stream-2/PERSONAL_105_GAP_DISPOSITIONS.csv','evidence/streams/stream-2/JOURNEY_REVIEW_105.csv']:blob(P,R/n)
rs=read(R/'UX_ACTIONS.csv');defs={
'CR-14.assurance.jit.read.v1':('OpCaseJitReadRequest','OpCaseJitReadResult'),
'CR-10.op.case.diagnostics.read.v1':('OpCaseDiagnosticsReadRequest','OpCaseDiagnosticsReadResult')}
bindings=[]
for x in rs:
 if x['operation_id'] not in defs:continue
 req,res=defs[x['operation_id']]
 for kind,key in [('request',req),('result',res),('error','OpCaseReadError')]:
  x[kind+'_schema']='https://github.com/Burn2288/Genezis-Platform/blob/'+S+'/docs/d2/v2/schemas/op-case-reader.schema.json#/$defs/'+key
  if kind!='error':x[kind+'_fields']=json.dumps(d['$defs'][key],separators=(',',':'))
 x['errors']='|'.join(d['$defs']['OpCaseReadError']['properties']['code']['enum']);x['status']='S4_DEFINITION_BOUND_COMMON_PRODUCER_READBACK_PENDING';x['waiting']='Current read only; ABSENT/PENDING status does not require ACTIVE JIT; diagnostic content requires independent exact approved product grant';x['unknown']='Reauthorize same case/versions/cursor; no new proof/approval/JIT/Operation or secret replay';x['cancel']='Leave read screen; no state mutation or grant change'
 x['ui_current_action_rule']='Current private OpSession and assigned case; no Cookie/installation/deployment-JIT alias. '+('input.operator_case_id and required nullable jit_grant_id; render stored_state separately from effective_state and diagnostics_ready' if req=='OpCaseJitReadRequest' else 'input.operator_case_id,jit_grant_id,required nullable operation_id,limit1..10,required nullable cursor; grant+approval scope intersection/current privacy, nullable row operation remains null; no fake Operation')
 bindings.append(dict(operation_id=x['operation_id'],common_wrapper_source=C,private_definition_source=S,request=req,result=res,error='OpCaseReadError',status='DEFINITION_READBACK_COMPLETE_COMMON_PRODUCER_INTEGRATION_PENDING'))
write(R/'UX_ACTIONS.csv',rs)
ss=read(R/'SCREEN_CATALOG.csv')
for x in ss:
 if x['screen_id']=='OP_CASE_NATIVE':x.update(input_fields='Exact OpCaseJitReadRequest or OpCaseDiagnosticsReadRequest; private OpSession FD, TENANT target selector',read_projection='Actual stored_state/effective_state/diagnostics_ready; exact approved redacted diagnostics; required nullable filter/row operation_id',states='ABSENT|PENDING|ACTIVE|CLOSED|EXPIRED|REJECTED|REVOKED|CASE_CLOSED|CASE_EXPIRED',status='S4_DEFINITIONS_BOUND_COMMON_PRODUCER_READBACK_PENDING')
if not any(x['screen_id']=='BOOTSTRAP_IDENTITY' for x in ss):
 x=dict(ss[0]);x.update(screen_id='BOOTSTRAP_IDENTITY',visible_to='Prospective nominee using independent Telegram identity route',title='Verified Telegram entry before project setup',operations='CR-02.bootstrap.session.establish.v1',input_fields='Fixed begin/verify/status/bind adapters; same private context cookie/CSRF, provider library nonce; no supplied identity/project ID',read_projection='Own BootstrapStatus under same context; sealed bind references then restricted session safe status',states='ISSUED|VERIFIED|BOUND|CONSUMED|EXPIRED|REVOKED',status='S4_PRIVATE_FLOW_BOUND_COMMON_CONSUME_READBACK_PENDING');ss.append(x)
write(R/'SCREEN_CATALOG.csv',ss)
# Closed original59 evidence, no second backlog.
ledger=list(csv.DictReader(blob(P,E/'PERSONAL_105_GAP_DISPOSITIONS.csv').decode().splitlines()))
updates={
'BOUND_RESOURCE_COMMON_BOOTSTRAP_PRIVATE_PENDING':'Nonce-bound RS256 fixed Telegram verifier takes signed profile.id, not OIDC sub/client identity/token/getMe. begin->verify candidate/private identity reservation->trusted nomination service->bind sealed final receipt->existing restricted-session root, one same-primary consume UOW. Only CREATE_RESERVED or EXISTING_EXACT_BINDING; EXISTING_EXPLICIT_LINK denies. assigned reviewer_id is not completed review; independent actual staged-project review remains mandatory. Full S4 definitions read; actual next S3 source must prove provider/session/nomination caller+source/UOW and first-control chain.',
'BOUND_COMMON_OP_CASE_PRIVATE_PENDING':'Full S4 OpCase reader definitions read: status current assigned case reaches ABSENT/PENDING without ACTIVE JIT; diagnostics separate approved exact product grant and subset/current source chain. Required-but-nullable operation_id/cursor and real nullable row states; no fake Operation. Bootstrap nonce generations and cold readiness preserve genesis vs post-cold ACK, no old receipt reuse. Actual next common producer/readback remains required.',
'BOUND_COMMON_SOURCE_PRIVATE_SECURITY_READBACK_PENDING':'Full S4 private/session/cold meaning read: server-only context/current epochs, restricted idle reauth, no secret reemission, restore invalidates old session/pre-session generations. TrustedReviewerRegistry reviewer remains own identity/exact target, assigned actor not completed bootstrap review; actual configured people future inputs. Actual next S3 common writer/caller/restore source readback still required.'}
for x in ledger:
 old=x['resume_disposition'];x['private_source']=S if old in updates else '';x['private_readback']=updates.get(old,'Unchanged common-product/previous documentary disposition; no new private dependency inferred')
 if old in updates:x['resume_disposition']='PRIVATE_DEFINITIONS_BOUND_COMMON_PRODUCER_READBACK_PENDING';x['remaining_readback']='INPUT_REQUIRED_NEXT_S3_INTEGRATION_SHA: exact changed bootstrap provider/session/nomination roots,UOW,OP_CASE source grant/approval/proof/audit/read joins,cold/restore common guards; then affected-only final readback'
 if x['feature_id']=='FC-ATTR-CAPTURE':x['private_readback']='Campaign operational storage dependency closed by S1 '+A+':OPERATIONAL_STORAGE.md and common publisher STAGED correction1c3677e; absence of separate SOURCE_INPUT_STORAGE.md is not a missing contract.'
write(E/'PERSONAL_105_GAP_DISPOSITIONS.csv',ledger)
js=list(csv.DictReader(blob(P,E/'JOURNEY_REVIEW_105.csv').decode().splitlines()));lm={x['feature_id']:x for x in ledger}
for x in js:
 y=lm.get(x['feature_id'])
 if y and y['private_source']:
  x['review_status']=y['resume_disposition'];x['gap']=y['private_readback'];x['exact_definition_review']='S4 '+S+' private definitions personally read; common source fa09dda remains until next integration SHA, no inferred producer completion'
write(E/'JOURNEY_REVIEW_105.csv',js)
# Preserve exact private adapter contract mappings outside product Registry denominator.
adapters=[]
for p in ports['bootstrap_namespace']['ports']:
 row={k:p[k] for k in ['id','request_schema','result_schema','error_schema','callers','transport','guard','transaction'] if k in p};row['source']=S;adapters.append(row)
(O/'PRIVATE_BINDINGS.json').write_text(json.dumps(dict(status='PRIVATE_DEFINITIONS_BOUND_COMMON_PRODUCER_READBACK_PENDING',common_source=C,private_source=S,readers=bindings,bootstrap_adapters=adapters,private_definitions={'op-case-reader':d,'bootstrap-telegram-identity-source':bs},runtime='NONE',independent_acceptance='NOT_ASSIGNED'),ensure_ascii=False,indent=2)+'\n')
inputs['working:'+str(O/'private_prose.py')]=hashlib.sha256((O/'private_prose.py').read_bytes()).hexdigest()
inputs['working:'+str(Path(__file__))]=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
(O/'PRIVATE_INPUTS.json').write_text(json.dumps(dict(private_source=S,common_source=C,campaign_storage_source=A,prior_delivery=P,inputs=inputs,unavailable_inputs=unavailable,scope='Published private definitions and UX readback; common producer integration still pending'),indent=2)+'\n')
print('Bound2 reader definitions and',len(adapters),'private bootstrap adapters;59 gap texts and105 journey requirements retained; next common SHA required')
