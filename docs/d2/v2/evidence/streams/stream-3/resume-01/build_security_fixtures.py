"""Build explicit synthetic source witnesses. No signing/provider/product execution."""
from pathlib import Path
import json,copy,re,hashlib
from datetime import datetime,timezone
R=Path('docs/d2/v2');O=R/'evidence/streams/stream-3/resume-01';F=R/'evidence/streams/stream-3'
def load(p):return json.loads((R/p).read_text())
def save(p,x):(R/p).write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n')
def gen(ref,depth=0):
 file,_,ptr=ref.partition('#');schema=load(file);s=schema
 for p in ptr.lstrip('/').split('/')if ptr else []:s=s[int(p)]if isinstance(s,list)else s[p.replace('~1','/').replace('~0','~')]
 def value(v,base,depth):
  if depth>25:raise ValueError('fixture depth')
  if '$ref'in v:
   f,_,p=v['$ref'].partition('#');return gen(str(Path(base).parent/f)+'#'+p if f else base+'#'+p,depth+1)
  if 'const'in v:return v['const']
  if 'enum'in v:return v['enum'][0]
  if 'oneOf'in v and 'properties'not in v:return value(v['oneOf'][0],base,depth+1)
  if 'anyOf'in v:return value(next((x for x in v['anyOf']if x.get('type')=='null'),v['anyOf'][0]),base,depth+1)
  t=v.get('type','object'if'properties'in v else'string')
  if isinstance(t,list):t='null'if'null'in t else t[0]
  if t=='object':return {k:value(v['properties'].get(k,{}),base,depth+1)for k in v.get('required',[])}
  if t=='array':return [value(v.get('items',{}),base,depth+1)for _ in range(v.get('minItems',0))]
  if t=='null':return None
  if t=='boolean':return False
  if t in ['integer','number']:return max(1,v.get('minimum',0))
  if v.get('format')=='date-time':return '2026-11-29T12:00:00Z'
  p=v.get('pattern','')
  if '86'in p:return 'A'*86
  if '43'in p:return 'A'*43
  if '0-9a-f'in p:return 'a'*64
  if p.startswith('^file:'):return 'file:///fixture?version=1'
  if p.startswith('^https:'):return 'https://example.invalid'
  if p.startswith('^/'):return '/fixture'
  if '[1-9]'in p:return '9001'
  if '\\.'in p:return 'aaa.bbb.ccc'
  return 'fixture'
 return value(s,file,depth)
records=[];vectors=[]
def add(name,ref,value):
 vectors.append({'case_id':name,'schema':ref,'value':copy.deepcopy(value),'expected_schema_valid':True,'runtime':'NOT_RUN'});return value
T='2026-11-29T12:00:00Z';D='2026-11-29T12:00:30Z';V='2026-11-29T12:00:10Z';EXP='2026-11-29T12:05:00Z';SC='schemas/bootstrap-telegram-identity-source.schema.json#/$defs/'
policy=gen(SC+'BootstrapTelegramPolicy');policy.update(deployment_id='deployment1',bootstrap_audience='bootstrap-audience1',client_id='9001',identity_bot_id='9001',origin='https://example.invalid',not_before=T,expires_at='2026-11-30T12:00:00Z')
ctx=gen(SC+'BootstrapTelegramContext');ctx.update(id='context1',deployment_id='deployment1',state='BOUND',bootstrap_audience=policy['bootstrap_audience'],client_id='9001',identity_bot_id='9001',expires_at=EXP,admission_id='admission1',candidate_receipt_id='candidate1',final_receipt_id='final1',consume_receipt_id=None)
adm=gen(SC+'BootstrapTelegramAdmission');adm.update(id='admission1',deployment_id='deployment1',state='BOUND',context_id='context1',identity_id='identity1',identity_admission='CREATE_RESERVED',identity_link_receipt_id=None,identity_epoch=1,existing_provider_binding_id=None,existing_provider_binding_version=None,provider='TELEGRAM',provider_subject='90001',audience=policy['bootstrap_audience'],client_id='9001',verified_at=V,expires_at=EXP,nomination_digest='e'*64,prospective_project_id='project1',final_receipt_id='final1',consume_receipt_id=None,provider_issued_at=int(datetime.fromisoformat(T.replace('Z','+00:00')).timestamp()),provider_expires_at=int(datetime.fromisoformat(EXP.replace('Z','+00:00')).timestamp()))
candidate=gen(SC+'VerifiedTelegramCandidateReceipt');candidate.update(receipt_id='candidate1',deployment_id='deployment1',context_id='context1',admission_id='admission1',identity_id='identity1',provider_subject='90001',audience=policy['bootstrap_audience'],identity_bot_id='9001',client_id='9001',verified_at=V,expires_at=EXP)
nom=gen(SC+'BootstrapNominationSourceReceipt');nom.update(receipt_id='nomination1',candidate_receipt_id='candidate1',context_id='context1',subject_id='identity1',bootstrap_audience=policy['bootstrap_audience'],prospective_project_id='project1',nomination_digest='e'*64,issued_at=V,expires_at=EXP,reviewer_id='reviewer1',reviewer_identity_ref='reviewer-identity1')
final=gen(SC+'VerifiedTelegramBootstrapReceipt');final.update({k:v for k,v in candidate.items()if k in final});final.update(receipt_id='final1',nomination_receipt_id='nomination1',nomination_digest='e'*64,prospective_project_id='project1',reviewer_id='reviewer1',reviewer_identity_ref='reviewer-identity1',reviewer_registry_version=nom['reviewer_registry_version']);final['kind']=load('schemas/bootstrap-telegram-identity-source.schema.json')['$defs']['VerifiedTelegramBootstrapReceipt']['properties']['kind']['const']
consume=gen(SC+'BootstrapConsumeSource');consume.update(context_id='context1',final_receipt_id='final1',nomination_receipt_id='nomination1',bootstrap_audience=policy['bootstrap_audience'],idempotency_key='bootstrap-key1',context_handle_id='sealed-handle1')
# For this ASCII/safe-integer fixture set, sorted compact JSON equals JCS; hash modeling is not signature/provider verification.
nonce_hash=hashlib.sha256(('A'*43).encode()).hexdigest()
policy_hash=hashlib.sha256(json.dumps(policy,sort_keys=True,separators=(',',':')).encode()).hexdigest()
nom_fields=['receipt_id','candidate_receipt_id','context_id','subject_id','bootstrap_audience','prospective_project_id','reviewer_id','reviewer_identity_ref','reviewer_registry_version','issued_at','expires_at']
nom_digest=hashlib.sha256(json.dumps(dict(version=1,**{k:nom[k]for k in nom_fields}),sort_keys=True,separators=(',',':')).encode()).hexdigest()
for v in [ctx,adm,candidate,final]:v['nonce_hash']=nonce_hash;v['policy_sha256']=policy_hash
for v in [adm,nom,final]:v['nomination_digest']=nom_digest
for name,value in [('BootstrapTelegramPolicy',policy),('BootstrapTelegramContext',ctx),('BootstrapTelegramAdmission',adm),('VerifiedTelegramCandidateReceipt',candidate),('BootstrapNominationSourceReceipt',nom),('VerifiedTelegramBootstrapReceipt',final),('BootstrapConsumeSource',consume)]:add('bootstrap '+name,SC+name,value)
full={c['entity']:copy.deepcopy(c['fixture'])for c in load('evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json')['entity_cases']}
identity=full['internal_identity'];identity.update(id='identity1',state='ESTABLISHED',identity_epoch=1,version=1,created_at=V,updated_at=V)
binding=full['provider_binding'];binding.update(id='provider-binding1',identity_id='identity1',provider='TELEGRAM',audience=policy['bootstrap_audience'],provider_subject='90001',state='VERIFIED',verified_at=V,version=1,created_at=V,updated_at=V)
nomrow=full['bootstrap_nomination'];nomrow.update(issuer_id=nom['signature']['issuer_id'],id='nomination1',subject_id='identity1',audience=policy['bootstrap_audience'],prospective_project_id='project1',reviewer_id='reviewer1',nomination_digest=nom_digest,issued_at=V,expires_at=EXP,revoked_at=None,state='ISSUED',version=1,created_at=V,updated_at=V)
session=full['session'];session.update(id='session1',tenant_id=None,subject_id='identity1',global_owner_id='identity1',scope_kind='GLOBAL_OWNER',purpose='BOOTSTRAP_RESTRICTED',bootstrap_nomination_id='nomination1',state='BOOTSTRAP',audience=policy['bootstrap_audience'],audience_source_kind='INDEPENDENT_BOOTSTRAP',audience_binding_id=None,binding_epoch=None,authority_class='BOOTSTRAP',session_epoch=1,identity_epoch=1,privacy_epoch=1,expires_at='2026-11-29T12:15:10Z',hard_expires_at='2026-11-29T20:00:10Z',last_activity_at=V,version=1,created_at=V,updated_at=V)
cat=load('COMMAND_CATALOG.json');ops={o['id']:o for o in cat['operations']};boot=ops['CR-02.bootstrap.session.establish.v1'];bres=copy.deepcopy(boot['examples']['valid_result']);bres.update(request_id='bootstrap-request1',correlation_id='correlation1');bres['result'].update(session_id='session1',subject_id='identity1',version=1,expires_at=session['expires_at'],purpose='BOOTSTRAP_RESTRICTED',bootstrap_nomination_id='nomination1',telegram_identity_verified=True)
receipt=full['mutation_receipt'];receipt.update(created_at=V,updated_at=V,id='mutation1',tenant_id=None,scope_kind='GLOBAL_OWNER',global_owner_id='identity1',actor_id='identity1',command_id=boot['id'],intent_id='final1',aggregate_id='session1',aggregate_version=1,committed_at=V)
audit=full['audit_event'];audit.update(created_at=V,updated_at=V,id='audit1',tenant_id=None,actor_id='identity1',aggregate_id='session1',aggregate_version=1,event_type='BOOTSTRAP_SESSION_ISSUED',safe_metadata={'request_id':'bootstrap-request1','result_code':'OK'})
dedup=full['idempotency_record'];dedup.update(created_at=V,updated_at=V,expires_at='2026-12-06T12:00:10Z',id='dedup1',tenant_id=None,scope_kind='GLOBAL_OWNER',global_owner_id='identity1',actor_id='identity1',command_id=boot['id'],target_key='final1',client_key='bootstrap-key1',result=bres)
consume_row=gen(SC+'BootstrapSessionConsume');consume_row.update(deployment_id='deployment1',context_id='context1',admission_id='admission1',final_receipt_id='final1',nomination_receipt_id='nomination1',identity_id='identity1',provider_binding_id='provider-binding1',session_id='session1',bootstrap_nomination_id='nomination1',mutation_receipt_id='mutation1',committed_at=V)
for e,v in [('internal_identity',identity),('provider_binding',binding),('bootstrap_nomination',nomrow),('session',session),('mutation_receipt',receipt),('audit_event',audit),('idempotency_record',dedup)]:add('bootstrap actual '+e,'schemas/'+e+'.entity.schema.json',v)
add('actual single private consume',SC+'BootstrapSessionConsume',consume_row)
source={'consume_source':consume,'context':ctx,'admission':adm,'candidate':candidate,'nomination':nom,'policy':policy,'existing_identity':None,'existing_provider_binding':None};add('sealed bootstrap owner source','schemas/bootstrap-dispatch-source.schema.json#/$defs/BootstrapDispatchSource',source)
# Common request witnesses contain both the real closed source and computed field snapshots.
ip=load('INTERNAL_PROTOCOLS.json');existing=load('evidence/streams/stream-3/R1_INTERNAL_VECTORS.json')['vectors'];byip={p['entity']:p for p in ip['protocols']}
for entity,rec in [('internal_identity',identity),('provider_binding',binding),('bootstrap_nomination',nomrow),('session',session),('mutation_receipt',receipt),('audit_event',audit),('idempotency_record',dedup)]:
 p=byip[entity];req=copy.deepcopy(next(v for v in existing if v['entity']==entity)['cases']['request']['positive']);req.update(target_id=rec['id'],expected_version=1,old_target=None,bootstrap_source=source,bootstrap_receipt=final);req['trusted_context'].update(actor_id='identity1',scope={'kind':'GLOBAL_OWNER','owner_subject_id':'identity1'},module_id=p['owner_module'],audience=policy['bootstrap_audience'],dispatch_origin='REGISTRY',command_id=boot['id'],contract_version=1,session_id=None,subject_id='identity1',identity_epoch=1,binding_epoch=None,membership_epoch=None,commit_at=V);req['source_records']={k:{'source_value':v,'authority_record_id':'admission1','authority_record_version':1,'observed_at':V}for k,v in rec.items()};add('bootstrap real writer '+entity,p['request_schema'],req)
 bad=copy.deepcopy(req);bad.pop('bootstrap_source');vectors.append({'case_id':'deny missing sealed source '+entity,'schema':p['request_schema'],'value':bad,'expected_schema_valid':False,'runtime':'NOT_RUN'})
# Concrete OP requester + independently assigned approver; never InternalIdentity aliases.
S='schemas/op-security.schema.json#/$defs/'
principal=gen(S+'OpPrincipal');principal.update(id='op-requester1',state='ACTIVE',deployment_id='deployment1',issuer_id='provider1',roster_id='roster1',subject='requester-subject1')
aprincipal=copy.deepcopy(principal);aprincipal.update(id='op-approver1',roster_id='roster2',subject='approver-subject1')
for k in ['provider_subject','identity_ref']:
 if k in principal:principal[k]='requester-subject1';aprincipal[k]='approver-subject1'
opsession=gen(S+'OpSession');opsession.update(id='op-session1',principal_id='op-requester1',factor_id='op-factor1',deployment_id='deployment1',provider_id='provider1',provider_key_id='provider-key1',source_assertion_id='op-login-assert1',state='ACTIVE',expires_at='2026-11-29T13:00:00Z')
acsession=copy.deepcopy(opsession);acsession.update(id='op-session2',principal_id='op-approver1',factor_id='op-factor2',source_assertion_id='op-login-assert2')
case=full['operator_case'];scope={'scope':{'kind':'TENANT','tenant_id':'tenant1'},'actions':['diagnostics.read'],'resource_ids':['resource1']};case.update(created_at='2026-11-29T12:00:05Z',updated_at='2026-11-29T12:00:05Z',id='case1',operator_identity_id='op-requester1',tenant_id='tenant1',scope=scope,state='OPEN',expires_at='2026-11-29T12:30:00Z',version=1)
approval=full['approval'];approval.update(created_at=V,updated_at=V,id='approval1',tenant_id='tenant1',intent_id='grant1',approver_subject_id='op-approver1',state='PENDING',expires_at='2026-11-29T12:10:00Z',version=1)
grant=full['jit_grant'];grant.update(created_at=V,updated_at=V,id='grant1',operator_case_id='case1',operator_identity_id='op-requester1',approval_id='approval1',scope=scope,state='PENDING',expires_at='2026-11-29T12:10:00Z',version=1)
intent_preimages={}
for label,cid,target,actor,sid in [('request','CR-14.assurance.jit.request.v1','case1','op-requester1','op-session1'),('decision','CR-14.assurance.jit.decide.v1','grant1','op-approver1','op-session2')]:
 public=ops[cid]['examples']['valid_request'];intent_preimages[label]={'realm':'TENANT_CASE','deployment_id':'deployment1','command_id':cid,'contract_version':1,'scope':public['scope'],'target_id':target,'expected_version':1,'normalized_input':public['input'],'case_id':'case1','case_version':1,'operator_principal_id':actor,'session_id':sid}
intent_hashes={k:hashlib.sha256(json.dumps(v,sort_keys=True,separators=(',',':')).encode()).hexdigest()for k,v in intent_preimages.items()}
reqreceipt=gen(S+'OpMutationReceipt');reqreceipt.update(id='op-request-receipt1',deployment_id='deployment1',actor_id='op-requester1',command_id='CR-14.assurance.jit.request.v1',target_id='case1',result_ref='grant1',intent_digest=intent_hashes['request'],committed_at=V)
reqproof=gen(S+'OpProof');reqproof.update(challenge_id='op-request-challenge1',updated_at=V,id='op-request-proof1',source_assertion_id='op-request-assert1',provider_key_id='provider-key1',principal_id='op-requester1',session_id='op-session1',factor_id='op-factor1',state='BOUND',binding_kind='LOCAL_MUTATION',mutation_receipt_id=reqreceipt['id'],bound_at=V,expires_at='2026-11-29T12:02:00Z');reqproof['action_binding'].update(action='OpJitRequest',phase='JIT_REQUEST',case_id='case1',target_id='case1',target_version=1,intent_digest=intent_hashes['request'],step_schema_version=None)
decproof=copy.deepcopy(reqproof);decproof.update(challenge_id='op-decision-challenge1',created_at='2026-11-29T12:00:20Z',updated_at=D,bound_at=D,expires_at='2026-11-29T12:02:20Z',id='op-decision-proof1',source_assertion_id='op-decision-assert1',provider_key_id='provider-key1',principal_id='op-approver1',session_id='op-session2',factor_id='op-factor2',mutation_receipt_id='op-decision-receipt1');decproof['action_binding'].update(action='OpJitDecide',phase='JIT_DECIDE',target_id='grant1',target_version=1,intent_digest=intent_hashes['decision'])
decreceipt=copy.deepcopy(reqreceipt);decreceipt.update(committed_at=D,id='op-decision-receipt1',actor_id='op-approver1',command_id='CR-14.assurance.jit.decide.v1',target_id='grant1',result_ref='grant1',intent_digest=intent_hashes['decision'])
approved=copy.deepcopy(approval);approved.update(state='APPROVED',version=2,updated_at=D)
active=copy.deepcopy(grant);active.update(state='ACTIVE',version=2,updated_at=D)
factor=gen(S+'OpFactor');factor.update(id='op-factor1',principal_id='op-requester1',provider_id='provider1',fingerprint='1'*64,source_assertion_id='op-login-assert1',state='ACTIVE')
afactor=copy.deepcopy(factor);afactor.update(id='op-factor2',principal_id='op-approver1',fingerprint='2'*64,source_assertion_id='op-login-assert2')
assertions=[];challenges=[]
for aid,person,fp in [('op-login-assert1',principal,'1'*64),('op-login-assert2',aprincipal,'2'*64),('op-request-assert1',principal,'1'*64),('op-decision-assert1',aprincipal,'2'*64)]:
 assertion=gen(S+'OpProviderAssertion');assertion.update(assertion_id=aid,issuer_id='provider1',subject=person['subject'],fingerprint=fp,deployment_id='deployment1',expires_at='2026-11-29T12:02:00Z');purpose='LOGIN'if'login'in aid else'STEP_UP';cid=aid.replace('-assert','-challenge');at='2026-11-29T12:00:20Z'if'decision'in aid else T;nonce={'op-login-assert1':'A'*43,'op-login-assert2':'B'*42+'A','op-request-assert1':'C'*42+'A','op-decision-assert1':'D'*42+'A'}[aid]
 assertion.update(purpose=purpose,challenge_id=cid,nonce=nonce,audience='https://op.example.invalid',rp_id='op.example.invalid',origin='https://op.example.invalid',auth_time=at,issued_at=at,expires_at='2026-11-29T12:01:20Z'if'decision'in aid else'2026-11-29T12:01:00Z');assertion['signature'].update(issuer_id='provider1',key_id='provider-key1')
 challenge=gen(S+'OpChallenge');challenge.update(id=cid,deployment_id='deployment1',purpose=purpose,provider_id='provider1',principal_id=None if purpose=='LOGIN'else person['id'],session_id=None if purpose=='LOGIN'else'op-session2'if person['id']=='op-approver1'else'op-session1',nonce=nonce,action_binding=None if purpose=='LOGIN'else copy.deepcopy(decproof['action_binding']if person['id']=='op-approver1'else reqproof['action_binding']),created_at=at,updated_at=D if'decision'in aid else V,expires_at=assertion['expires_at'],state='CONSUMED',roster_id=person['roster_id']);challenges.append(challenge);add('actual consumed OP challenge '+cid,S+'OpChallenge',challenge)
 assertions.append(assertion);add('actual assertion snapshot '+aid,S+'OpProviderAssertion',assertion)
providerkey=gen(S+'ProviderKey');providerkey.update(key_id='provider-key1',revoked=False,expires_at='2026-11-30T12:00:00Z');add('current provider key snapshot',S+'ProviderKey',providerkey)
for v in [factor,afactor]:add('actual independent factor '+v['id'],S+'OpFactor',v)
reviewer={'reviewer_id':'reviewer-entry1','identity_ref':'op-approver1','scopes':['operator.jit.decide','tenant-sha256:'+hashlib.sha256(b'tenant1').hexdigest(),'resource-sha256:'+hashlib.sha256(b'resource1').hexdigest()],'roles':['Approver'],'not_before':T,'expires_at':'2026-11-30T12:00:00Z','revoked':False}
add('actual scoped reviewer registry','schemas/trusted-reviewer-registry.schema.json',{'version':1,'reviewers':[reviewer]})
for n,v in [('OpPrincipal',principal),('OpPrincipal',aprincipal),('OpSession',opsession),('OpSession',acsession),('OpProof',reqproof),('OpProof',decproof),('OpMutationReceipt',reqreceipt),('OpMutationReceipt',decreceipt)]:add('actual OP source '+n+':'+v['id'],S+n,v)
for e,v in [('operator_case',case),('approval',approval),('approval',approved),('jit_grant',grant),('jit_grant',active)]:add('case product '+e+':'+v['state'],'schemas/'+e+'.entity.schema.json',v)
# Reachable pending/no-grant status and nullable operation diagnostics.
RS='schemas/op-case-reader.schema.json#/$defs/';statusreq={'request_id':'status-request1','scope':{'kind':'TENANT','tenant_id':'tenant1'},'input':{'operator_case_id':'case1','jit_grant_id':None}}
status={'request_id':'status-request1','result':{'operator_case_id':'case1','case_version':1,'case_state':'OPEN','case_expires_at':case['expires_at'],'jit_grant_id':'grant1','jit_version':1,'stored_state':'PENDING','effective_state':'PENDING','expires_at':grant['expires_at'],'actions':[],'resource_ids':[],'diagnostics_ready':False},'correlation_id':'correlation1'}
absent=copy.deepcopy(status);absent['result'].update(jit_grant_id=None,jit_version=None,stored_state=None,effective_state='ABSENT',expires_at=None)
code=load('schemas/diagnostic-record.schema.json')['properties']['code']['enum'][0]
diagreq={'request_id':'diagnostic-request1','scope':{'kind':'TENANT','tenant_id':'tenant1'},'input':{'operator_case_id':'case1','jit_grant_id':'grant1','operation_id':None,'limit':10,'cursor':None}}
diag={'request_id':'diagnostic-request1','result':{'operator_case_id':'case1','case_version':1,'jit_grant_id':'grant1','jit_version':2,'operation_id':None,'rows':[{'diagnostic_id':'diagnostic1','occurred_at':V,'component':'BOT_ADAPTER','code':code,'severity':'WARN','result':'DENIED','resource_id':'resource1','operation_id':None,'operation_state':None,'attempt_state':None,'error_class':'RIGHTS'}],'next_cursor':None},'correlation_id':'correlation1'}
for n,v in [('OpCaseJitReadRequest',statusreq),('OpCaseJitReadResult',status),('OpCaseJitReadResult',absent),('OpCaseDiagnosticsReadRequest',diagreq),('OpCaseDiagnosticsReadResult',diag)]:add('read '+n+(' absent'if v is absent else''),RS+n,v)
readAudit=gen(RS+'OpCaseReadAudit');readAudit.update(id='read-audit1',deployment_id='deployment1',op_principal_id='op-requester1',op_session_id='op-session1',operator_case_id='case1',case_version=1,jit_grant_id='grant1',jit_version=2,command_id='CR-10.op.case.diagnostics.read.v1',target_operation_id=None,result='ALLOWED',safe_code='READ_ALLOWED',occurred_at=V);add('complete safe read audit',RS+'OpCaseReadAudit',readAudit)
outer=copy.deepcopy(audit);outer.update(id='read-audit1',tenant_id='tenant1',actor_id='op-requester1',aggregate_id='case1',aggregate_version=1,event_type='OP_CASE_READ',safe_metadata={'op_case_read':readAudit});add('existing audit_event full OP_CASE projection','schemas/audit_event.entity.schema.json',outer)
denied=copy.deepcopy(outer);denied.update(id='read-denied1',tenant_id=None,actor_id=None,aggregate_id='read-denied1',aggregate_version=0);denied['safe_metadata']['op_case_read'].update(id='read-denied1',op_principal_id=None,op_session_id=None,operator_case_id=None,case_version=None,jit_grant_id=None,jit_version=None,result='DENIED',safe_code='UNAUTHENTICATED');add('denied self-audit no selector leak','schemas/audit_event.entity.schema.json',denied)
for cid,req,res in [('CR-14.assurance.jit.read.v1',statusreq,status),('CR-10.op.case.diagnostics.read.v1',diagreq,diag)]:
 o=ops[cid];err={'code':'NOT_FOUND','correlation_id':'correlation1','retryable':False};o['examples']={'valid_request':req,'valid_result':res,'valid_error':err,'semantic_negative':{'request':req,'precondition':'foreign assigned case or current private source unavailable','expected_error':'NOT_FOUND','expected_effect_count':0,'runtime_status':'NOT_RUN'}}
 pub=load('evidence/streams/stream-3/R1_PUBLIC_VECTORS.json');pub['vectors']=[v for v in pub['vectors']if v['operation_id']!=cid];examples={}
 for phase,value in [('request',req),('result',res),('error',err)]:bad=copy.deepcopy(value);bad['undeclared_field']='rejected';examples[phase]={'positive':value,'negative':bad,'expected_negative':'SCHEMA_INVALID'}
 pub['vectors'].append({'operation_id':cid,'runtime':'NOT_RUN','source':'S4 actual673a987 closed final DTO','examples':examples});save('evidence/streams/stream-3/R1_PUBLIC_VECTORS.json',pub)
# Context wrapper is actual sealed server construction, not public JSON.
context=gen(S+'OpInternalContext');context.update(deployment_id='deployment1',principal_id='op-requester1',session_id='op-session1',verified_assertion_id='op-login-assert1',source_receipt_ids=[reqreceipt['id'],decreceipt['id']]);add('actual trusted reader wrapper',RS+'PrivateReadRequest',{'command_id':'CR-10.op.case.diagnostics.read.v1','caller_id':'OP_CASE_DISPATCH','context':context,'request':diagreq})
mutation_source={'context':dict(context,principal_id='op-approver1',session_id='op-session2',verified_assertion_id='op-login-assert2',source_receipt_ids=['op-request-receipt1']),'operator_case':case,'assigned_approver':aprincipal,'admitted_proof':dict(decproof,state='ACTIVE',binding_kind='UNBOUND',mutation_receipt_id=None,bound_at=None),'request_proof':reqproof,'request_receipt':reqreceipt,'approval':approval,'jit_grant':grant,'allocated_jit_grant_id':'grant1','allocated_approval_id':'approval1','mutation_receipt_id':'op-decision-receipt1','reviewer_registry_entry_id':'reviewer-entry1'};add('actual decision owner source','schemas/op-case-source.schema.json#/$defs/OpCaseMutationSource',mutation_source)
for entity,rec in [('jit_grant',active),('approval',approved)]:
 p=byip[entity];req=copy.deepcopy(next(v for v in existing if v['entity']==entity)['cases']['request']['positive']);req.update(target_id=rec['id'],expected_version=1,old_target=grant if entity=='jit_grant'else approval,op_case_source=mutation_source);req['trusted_context'].update(actor_id='op-approver1',scope={'kind':'TENANT','tenant_id':'tenant1'},dispatch_origin='REGISTRY',command_id='CR-14.assurance.jit.decide.v1',contract_version=1,session_id='op-session2');req['source_records']={k:{'source_value':v,'authority_record_id':'op-decision-receipt1','authority_record_version':1,'observed_at':V}for k,v in rec.items()};add('real decision writer '+entity,p['request_schema'],req)
 bad=copy.deepcopy(req);bad.pop('op_case_source');vectors.append({'case_id':'reject missing case source '+entity,'schema':p['request_schema'],'value':bad,'expected_schema_valid':False,'runtime':'NOT_RUN'})
# Closed negative shapes retained separately from semantic source counterexamples.
for field,ref,value in [('unsupported explicit link',SC+'VerifiedTelegramBootstrapReceipt',dict(final,identity_admission='EXISTING_EXPLICIT_LINK')),('missing required nullable operation',RS+'OpCaseDiagnosticsReadRequest',copy.deepcopy(diagreq))]:
 if field.startswith('missing'):value['input'].pop('operation_id')
 vectors.append({'case_id':field,'schema':ref,'value':value,'expected_schema_valid':False,'runtime':'NOT_RUN'})
save('evidence/streams/stream-3/R1_SECURITY_FULL_VECTORS.json',{'source':'S4 actual673a987 + current common source','boundary':'Synthetic complete witnesses only; no actual signature/JWT/FIDO/SQL/product verification','vectors':vectors,'runtime':'NOT_RUN'})
save('evidence/streams/stream-3/resume-01/SECURITY_CROSS_RECORD_FIXTURE.json',{'semantic_source_sha':'673a987ed51926452e4e9a107049bc1e5fb7e191','bootstrap':{'source':source,'final':final,'identity':identity,'binding':binding,'nomination':nomrow,'session':session,'mutation_receipt':receipt,'consume':consume_row,'result':bres},'op_case':{'intent_digest_preimages':intent_preimages,'principal':principal,'approver':aprincipal,'factor':factor,'approver_factor':afactor,'assertions':assertions,'challenges':challenges,'provider_key':providerkey,'reviewer_registry_entry':reviewer,'session':opsession,'approver_session':acsession,'case':case,'pending_grant':grant,'pending_approval':approval,'request_receipt':reqreceipt,'request_proof':reqproof,'decision_receipt':decreceipt,'decision_proof':decproof,'active_grant':active,'approved_approval':approved,'status_request':statusreq,'pending_status':status,'absent_status':absent,'diagnostic_request':diagreq,'diagnostic_result':diag,'read_audit':readAudit},'runtime':'NOT_RUN','crypto':'NOT_RUN','SQL':'NOT_RUN'})
boot['examples']['valid_request'].update(request_id='bootstrap-request1',idempotency_key='bootstrap-key1')
boot['examples']['valid_request']['input'].update(provider_assertion_receipt_id='final1',nomination_receipt_id='nomination1',bootstrap_audience=policy['bootstrap_audience'])
boot['examples']['valid_result']=bres
save('COMMAND_CATALOG.json',cat)
print('explicit full security vectors',len(vectors),'new exact reader public vectors2')

for label,state,version in [('begin','ISSUED',1),('verified','VERIFIED',2),('bound','BOUND',3),('consumed','CONSUMED',4)]:
 value=copy.deepcopy(ctx);value.update(state=state,version=version)
 if state=='ISSUED':value.update(admission_id=None,candidate_receipt_id=None,final_receipt_id=None,consume_receipt_id=None)
 elif state=='VERIFIED':value.update(final_receipt_id=None,consume_receipt_id=None)
 elif state=='CONSUMED':value['consume_receipt_id']='mutation1'
 add('actual context phase '+label,SC+'BootstrapTelegramContext',value)
value=copy.deepcopy(adm);value.update(state='CONSUMED',version=2,consume_receipt_id='mutation1');add('actual consumed admission',SC+'BootstrapTelegramAdmission',value)
assertion_use=gen(SC+'BootstrapAssertionUse');assertion_use.update(deployment_id='deployment1',provider_issuer=policy['provider_issuer'],client_id='9001',nonce_hash=nonce_hash,assertion_mac=adm['assertion_mac'],context_id='context1',admission_id='admission1',identity_id='identity1',consumed_at=V,expires_at='2026-12-06T12:05:00Z');add('actual verifier assertion replay use',SC+'BootstrapAssertionUse',assertion_use)
for kind,body in [('CANDIDATE',candidate),('NOMINATION',nom),('FINAL',final)]:
 value=gen(SC+'BootstrapReceiptRecord');value.update(id=body['receipt_id'],deployment_id='deployment1',context_id='context1',kind=kind,body=body,body_sha256=hashlib.sha256(json.dumps(body,sort_keys=True,separators=(',',':')).encode()).hexdigest(),created_at=V);add('immutable private receipt record '+kind,SC+'BootstrapReceiptRecord',value)
port_values={'BootstrapBeginRequest':{'request_id':'begin1','bootstrap_audience':policy['bootstrap_audience']},'BootstrapBeginResult':dict(request_id='begin1',pre_session_context_ref='context1',client_id='9001',nonce='A'*43,csrf_token='C'*43,expires_at=EXP),'TelegramLoginVerificationRequest':dict(request_id='verify1',pre_session_context_ref='context1',id_token='syntheticheader.syntheticpayload.syntheticsignature'),'TelegramLoginVerificationResult':dict(request_id='verify1',candidate_receipt_id='candidate1',expires_at=EXP),'BootstrapNominationIssueRequest':dict(candidate_receipt_id='candidate1',expected_admission_version=1),'BootstrapNominationIssueResult':dict(nomination_receipt_id='nomination1',expires_at=EXP),'BootstrapBindRequest':dict(request_id='bind1',pre_session_context_ref='context1',candidate_receipt_id='candidate1',nomination_receipt_id='nomination1'),'BootstrapBindResult':dict(request_id='bind1',provider_assertion_receipt_id='final1',nomination_receipt_id='nomination1',bootstrap_audience=policy['bootstrap_audience'],expires_at=EXP)}
for n,v in port_values.items():add('fixed producer port '+n,SC+n,v)
config=gen('schemas/deployment-config.schema.json');config.update(public_origin='http://127.0.0.1:8080',allowed_browser_origins=['http://127.0.0.1:8080'],external_effects_enabled=False,bootstrap_telegram_policy_ref='file:///bootstrap-policy?version=1',bootstrap_telegram_policy_sha256=policy_hash);add('strict deployment policy source','schemas/deployment-config.schema.json',config)
pilot=copy.deepcopy(config);pilot.update(environment='pilot',public_origin=policy['origin'],allowed_browser_origins=[policy['origin']],op_public_origin='https://op.example.invalid',provider_id='provider1',operator_id='operator1',tls_certificate_ref='file:///certificate?version=1',tls_key_ref='file:///private-key-ref?version=1');add('pilot config shape with bootstrap policy origin, no actual keys/provider provisioned','schemas/deployment-config.schema.json',pilot)
restore=gen('schemas/session-restore-result.schema.json#/$defs/SessionRestoreResult');add('restored user invalidation closed result','schemas/session-restore-result.schema.json#/$defs/SessionRestoreResult',restore)
cookie=gen('schemas/session-cookie-private.schema.json#/$defs/PrivateCookieFrame');add('synthetic private frame never public DTO','schemas/session-cookie-private.schema.json#/$defs/PrivateCookieFrame',cookie)
save('evidence/streams/stream-3/R1_SECURITY_FULL_VECTORS.json',{'source':'S4 actual673a987 + current common source','boundary':'Synthetic complete witnesses only; no actual signature/JWT/FIDO/SQL/product verification','vectors':vectors,'runtime':'NOT_RUN'})
print('full phase/store/port security vectors',len(vectors))

# Actual fixed read-audit owner branch has no fabricated product authority scope.
for name,ctx_source,record in [('authorized',context,readAudit),('preauth denied',None,denied['safe_metadata']['op_case_read'])]:
 value={'procedure_id':'IP-audit-event.write.v1','caller_id':'MOD07.op.case.read.audit.v1','op_case_read_source':{'context':ctx_source,'audit':record}}
 add('real fixed read-audit owner request '+name,'schemas/IP-audit-event.write.v1.schema.json#/$defs/request',value)
 if ctx_source is None:
  bad=copy.deepcopy(value);bad['op_case_read_source']['audit']['operator_case_id']='unresolved-client-case';vectors.append({'case_id':'reject preauth raw case selector in read audit','schema':'schemas/IP-audit-event.write.v1.schema.json#/$defs/request','value':bad,'expected_schema_valid':False,'runtime':'NOT_RUN'})
# Own close deliberately needs no fresh factor/proof and creates no Approval/Operation.
close_source=copy.deepcopy(mutation_source);close_source.update(context=context,admitted_proof=None,approval=approved,jit_grant=active,mutation_receipt_id='op-close-receipt1')
add('own close current private session source no new proof','schemas/op-case-source.schema.json#/$defs/OpCaseMutationSource',close_source)
closed=copy.deepcopy(active);closed.update(state='CLOSED',version=3,updated_at='2026-11-29T12:01:05Z');add('own close complete Grant record','schemas/jit_grant.entity.schema.json',closed)
req=copy.deepcopy(next(z['value']for z in vectors if z['case_id']=='real decision writer jit_grant'));req.update(expected_version=2,old_target=active,op_case_source=close_source);req['trusted_context'].update(actor_id='op-requester1',session_id='op-session1',command_id='CR-14.assurance.jit.close.v1');req['source_records']={k:{'source_value':v,'authority_record_id':'op-close-receipt1','authority_record_version':1,'observed_at':V}for k,v in closed.items()};add('actual own close writer request no proof','schemas/IP-jit-grant.write.v1.schema.json#/$defs/request',req)
save('evidence/streams/stream-3/R1_SECURITY_FULL_VECTORS.json',{'source':'S4 actual673a987 + current common source','boundary':'Synthetic complete witnesses only; no actual signature/JWT/FIDO/SQL/product verification','vectors':vectors,'runtime':'NOT_RUN'})
print('final typed security witnesses',len(vectors))
