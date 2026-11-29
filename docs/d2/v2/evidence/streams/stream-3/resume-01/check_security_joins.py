"""Finite documentary cross-record guard models; no provider/crypto/SQL/handlers."""
from pathlib import Path
import json,copy,hashlib,subprocess,sys,importlib.metadata
from datetime import datetime
R=Path('docs/d2/v2');O=R/'evidence/streams/stream-3/resume-01';fixture=json.loads((O/'SECURITY_CROSS_RECORD_FIXTURE.json').read_text());checks=[]
def check(name,actual,expected=True):checks.append({'case':name,'expected':expected,'actual':actual,'matches':actual==expected})
def bootstrap(x):
 s=x['source'];c=s['context'];a=s['admission'];n=s['nomination'];p=s['policy'];f=x['final'];b=x['binding'];i=x['identity'];nom=x['nomination'];session=x['session'];m=x['mutation_receipt'];consume=x['consume']
 return all([
  c['state']=='BOUND',a['state']=='BOUND',s['consume_source']['context_handle_id']!='',s['consume_source']['caller_id']=='CR-02.bootstrap.session.establish.v1',
  c['id']==a['context_id']==n['context_id']==f['context_id']==s['consume_source']['context_id']==consume['context_id'],
  a['id']==f['admission_id']==consume['admission_id'],c['admission_id']==a['id'],c['final_receipt_id']==f['receipt_id']==consume['final_receipt_id']==s['consume_source']['final_receipt_id'],
  f['identity_admission']in ['CREATE_RESERVED','EXISTING_EXACT_BINDING'],a['identity_admission']==f['identity_admission'],f['identity_link_receipt_id']is None,a['identity_link_receipt_id']is None,
  p['bootstrap_audience']==c['bootstrap_audience']==a['audience']==f['audience']==b['audience']==n['bootstrap_audience'],
  a['provider_subject']==f['provider_subject']==b['provider_subject'],b['provider']=='TELEGRAM',a['provider']==f['provider']=='TELEGRAM',
  i['id']==a['identity_id']==f['identity_id']==n['subject_id']==nom['subject_id']==b['identity_id']==session['subject_id']==session['global_owner_id']==consume['identity_id'],
  i['state']=='ESTABLISHED',i['identity_epoch']==a['identity_epoch']==f['identity_epoch'],
  n['receipt_id']==f['nomination_receipt_id']==nom['id']==session['bootstrap_nomination_id']==consume['nomination_receipt_id']==consume['bootstrap_nomination_id'],
  n['nomination_digest']==f['nomination_digest']==a['nomination_digest']==nom['nomination_digest'],
  n['reviewer_id']==f['reviewer_id']==nom['reviewer_id'],n['reviewer_identity_ref']!=i['id'],nom['state']=='ISSUED',
  c['auth_generation']==a['auth_generation']==f['auth_generation'],c['nonce_hash']==a['nonce_hash']==f['nonce_hash'],c['policy_sha256']==a['policy_sha256']==f['policy_sha256'],
  session['tenant_id']is None,session['scope_kind']=='GLOBAL_OWNER',session['state']=='BOOTSTRAP',session['purpose']=='BOOTSTRAP_RESTRICTED',session['audience_source_kind']=='INDEPENDENT_BOOTSTRAP',session['audience_binding_id']is None,session['binding_epoch']is None,
  consume['provider_binding_id']==b['id'],consume['session_id']==session['id']==m['aggregate_id'],consume['mutation_receipt_id']==m['id'],m['aggregate_version']==session['version']==1,m['tenant_id']is None,m['actor_id']==i['id'],m['intent_id']==f['receipt_id']])
b=fixture['bootstrap'];check('complete actual bootstrap source chain, no application binding',bootstrap(b))
for label,path,value in [('wrong context',['source','consume_source','context_id'],'other'),('missing middleware handle',['source','consume_source','context_handle_id'],''),('implicit link',['final','identity_admission'],'EXISTING_EXPLICIT_LINK'),('wrong verified provider subject',['binding','provider_subject'],'other'),('generic provider receipt',['binding','provider'],'GENERIC'),('identity mismatch',['identity','id'],'other'),('completed review invented',['nomination','state'],'REVIEWED'),('assigned reviewer self',['source','nomination','reviewer_identity_ref'],'identity1'),('nomination digest mismatch',['source','nomination','nomination_digest'],'0'*64),('stale auth generation',['source','context','auth_generation'],2),('wrong session target receipt',['mutation_receipt','aggregate_id'],'other'),('synthetic tenant',['session','tenant_id'],'fake-tenant')]:
 x=copy.deepcopy(b);z=x
 for k in path[:-1]:z=z[k]
 z[path[-1]]=value;check('bootstrap denies '+label,bootstrap(x),False)
x=copy.deepcopy(b)
for v in [x['source']['admission'],x['final']]:v['identity_admission']='EXISTING_EXACT_BINDING'
x['source']['existing_identity']=copy.deepcopy(x['identity']);x['source']['existing_provider_binding']=copy.deepcopy(x['binding']);check('exact existing tuple reuses actual identity/binding not merge',bootstrap(x))
# One UOW either publishes the complete record tuple or none; this is a formal model, not SQL verification.
before={'context':'BOUND','admission':'BOUND','session':None,'consume':None}
for audit_ok,source_ok in [(True,True),(False,True),(True,False)]:
 after={'context':'CONSUMED','admission':'CONSUMED','session':b['session']['id'],'consume':b['consume']['mutation_receipt_id']}if audit_ok and source_ok else copy.deepcopy(before)
 check('atomic bootstrap source/audit '+str((audit_ok,source_ok)),after!=before,audit_ok and source_ok)
check('bootstrap replay keeps exact session/receipt/expiry',(b['consume']['session_id'],b['consume']['mutation_receipt_id'],b['session']['expires_at']),('session1','mutation1','2026-11-29T12:15:10Z'))
NOW='2026-11-29T12:01:00Z'
def status_allowed(o):return o['principal']['state']=='ACTIVE'and o['session']['state']=='ACTIVE'and o['session']['expires_at']>NOW and o['session']['principal_id']==o['principal']['id']==o['case']['operator_identity_id']and o['status_request']['scope']['tenant_id']==o['case']['tenant_id']==o['case']['scope']['scope']['tenant_id']and o['status_request']['input']['operator_case_id']==o['case']['id']and (o['status_request']['input']['jit_grant_id']is None or (o['status_request']['input']['jit_grant_id']==o['pending_grant']['id']and o['pending_grant']['operator_case_id']==o['case']['id']and o['pending_grant']['operator_identity_id']==o['principal']['id']))
def chain(o):
 p=o['principal'];a=o['approver'];s=o['session'];aps=o['approver_session'];g=o['active_grant'];ap=o['approved_approval'];case=o['case'];rp=o['request_proof'];rr=o['request_receipt'];dp=o['decision_proof'];dr=o['decision_receipt'];fac=o['factor'];afac=o['approver_factor'];registry=o['reviewer_registry_entry'];key=o['provider_key']
 if not status_allowed(o):return False
 required=['operator.jit.decide','tenant-sha256:'+hashlib.sha256(case['tenant_id'].encode()).hexdigest()]+['resource-sha256:'+hashlib.sha256(x.encode()).hexdigest()for x in g['scope']['resource_ids']]
 assertions={x['assertion_id']:x for x in o['assertions']}
 source_ok=True
 for proof,session,principal,factor in [(rp,s,p,fac),(dp,aps,a,afac)]:
  assertion=assertions.get(proof['source_assertion_id']);login=assertions.get(session['source_assertion_id'])
  source_ok &= bool(assertion and login and assertion['issuer_id']==principal['issuer_id']==login['issuer_id']and assertion['subject']==principal['subject']==login['subject']and assertion['fingerprint']==factor['fingerprint']==login['fingerprint']and factor['state']=='ACTIVE'and factor['principal_id']==principal['id']and session['factor_id']==factor['id']and proof['provider_key_id']==session['provider_key_id']==key['key_id']and proof['identity_epoch']==session['identity_epoch']==principal['identity_epoch']and session['role_epoch']==principal['role_epoch']and session['principal_id']==principal['id']and session['state']=='ACTIVE'and session['expires_at']>NOW)
 return all([source_ok,not key['revoked'],key['expires_at']>NOW,p['id']!=a['id'],(p['issuer_id'],p['subject'])!=(a['issuer_id'],a['subject']),fac['fingerprint']!=afac['fingerprint'],g['state']=='ACTIVE',ap['state']=='APPROVED',g['expires_at']>NOW,ap['expires_at']>NOW,case['state']=='OPEN',case['expires_at']>NOW,g['operator_identity_id']==p['id'],g['operator_case_id']==case['id'],g['approval_id']==ap['id'],ap['intent_id']==g['id'],ap['tenant_id']==case['tenant_id'],ap['approver_subject_id']==a['id'],registry['identity_ref']==a['id'],'Approver'in registry['roles'],not registry['revoked'],registry['not_before']<=NOW<registry['expires_at'],all(x in registry['scopes']for x in required),rr['command_id']=='CR-14.assurance.jit.request.v1',rr['actor_id']==p['id'],rr['target_id']==case['id'],rr['result_ref']==g['id'],rp['mutation_receipt_id']==rr['id'],rp['binding_kind']=='LOCAL_MUTATION',rp['action_binding']['action']=='OpJitRequest',rp['action_binding']['phase']=='JIT_REQUEST',rp['action_binding']['case_id']==case['id'],rp['action_binding']['target_id']==case['id'],rp['action_binding']['intent_digest']==rr['intent_digest'],rp['session_id']==s['id'],dr['command_id']=='CR-14.assurance.jit.decide.v1',dr['actor_id']==a['id'],dr['target_id']==dr['result_ref']==g['id'],dp['mutation_receipt_id']==dr['id'],dp['binding_kind']=='LOCAL_MUTATION',dp['principal_id']==a['id'],dp['session_id']==aps['id'],dp['action_binding']['action']=='OpJitDecide',dp['action_binding']['phase']=='JIT_DECIDE',dp['action_binding']['target_id']==g['id'],dp['action_binding']['intent_digest']==dr['intent_digest'],dp['action_binding']['target_version']+1==g['version']])
def diagnostics(o):
 if not chain(o):return False
 g=o['active_grant'];case=o['case'];req=o['diagnostic_request'];result=o['diagnostic_result']
 if req['input']['operator_case_id']!=case['id']or req['input']['jit_grant_id']!=g['id']:return False
 if req['scope']['tenant_id']!=case['tenant_id']or g['scope']['scope']['tenant_id']!=case['tenant_id']:return False
 if any('diagnostics.read'not in scope['actions']for scope in [g['scope'],case['scope']]):return False
 if result['result']['operation_id']!=req['input']['operation_id']:return False
 for row in result['result']['rows']:
  if row['resource_id']is None:
   if not all(sc['scope']['kind']=='TENANT'for sc in [g['scope'],case['scope']])or 'tenant-diagnostics'not in o['reviewer_registry_entry']['scopes']:return False
  elif any(row['resource_id']not in sc['resource_ids']for sc in [g['scope'],case['scope']]):return False
  if row['operation_id']is None:
   if row['operation_state']is not None or row['attempt_state']is not None:return False
  elif req['input']['operation_id']is not None and row['operation_id']!=req['input']['operation_id']:return False
 return True
o=fixture['op_case'];check('own PENDING status reachable without ACTIVE grant/approved approval',status_allowed(o));check('complete current approved grant/Approval/private source chains',chain(o));check('resource diagnostics with NULL filter/Operation is reachable',diagnostics(o))
for label,path,value in [('foreign case',['case','operator_identity_id'],'other'),('tenant mismatch',['diagnostic_request','scope','tenant_id'],'other'),('revoked grant',['active_grant','state'],'REVOKED'),('pending grant',['active_grant','state'],'PENDING'),('missing independent approval',['approved_approval','state'],'PENDING'),('wrong Approval intent',['approved_approval','intent_id'],'other'),('self assigned approver',['approved_approval','approver_subject_id'],'op-requester1'),('wrong request receipt target',['request_receipt','target_id'],'grant1'),('wrong decision result',['decision_receipt','result_ref'],'other'),('wrong decision admitted version',['decision_proof','action_binding','target_version'],2),('new login cannot revive session-bound grant',['session','id'],'new-login1'),('revoked provider key',['provider_key','revoked'],True),('shared credential',['approver_factor','fingerprint'],'1'*64),('shared provider subject',['approver','subject'],'requester-subject1'),('unscoped reviewer',['reviewer_registry_entry','scopes'],['operator.jit.decide']),('empty grant resources',['active_grant','scope','resource_ids'],[])]:
 x=copy.deepcopy(o);z=x
 for k in path[:-1]:z=z[k]
 z[path[-1]]=value;check('diagnostics denies '+label,diagnostics(x),False)
x=copy.deepcopy(o);x['case']['state']='CLOSED';check('own closed case still safe status',status_allowed(x));check('closed case no diagnostics',diagnostics(x),False)
x=copy.deepcopy(o);x['session']['id']='new-login1';check('new authenticated session can see own safe status',status_allowed(x))
x=copy.deepcopy(o);x['diagnostic_result']['result']['rows'][0]['resource_id']=None;check('tenant metadata needs explicit tenant-diagnostics scope',diagnostics(x),False);x['reviewer_registry_entry']['scopes'].append('tenant-diagnostics');check('explicit scoped tenant metadata reachable',diagnostics(x))
x=copy.deepcopy(o);x['status_request']['input']['operator_case_id']='foreign-case';check('status neutral deny mismatched case selector',status_allowed(x),False)
x=copy.deepcopy(o);x['status_request']['input']['jit_grant_id']='foreign-grant';check('status neutral deny explicit foreign grant',status_allowed(x),False)
# With NULL selection and no grant row, source snapshot produces ABSENT without a prerequisite grant/approval.
check('ABSENT status projection has no fabricated grant/approval',o['absent_status']['result']['effective_state']=='ABSENT'and o['absent_status']['result']['jit_grant_id']is None and not o['absent_status']['result']['diagnostics_ready'])
# Read audit fail closes response; no query-created grant/Operation in either outcome.
for audit in [True,False]:check('required read audit gates body '+str(audit),bool(diagnostics(o)and audit),audit)
for row in o['diagnostic_result']['result']['rows']:check('safe diagnostic row no user payload',not any(k in row for k in ['details','message','token','uid','provider_subject','body']))
# Finite exact genesis/post-cold guard; external facts are model inputs, never client flags.
def ready(c):
 if not(c['roots']and c['common_gates']and c['state']=='NORMAL'and c['head_generation']==c['generation']and c['fence']>=c['minimum_fence']):return False
 if c['fence']==0:return c['case']is None and c['lease']is None
 return c['fence']>=1 and c['case']=='COMPLETED'and c['lease']is None and all(c[k]for k in ['ack_current','target_exact','final_receipt','privacy','consumers','keys','unknown','op_invalidated','bootstrap_invalidated'])
genesis={'roots':True,'common_gates':True,'state':'NORMAL','head_generation':1,'generation':1,'fence':0,'minimum_fence':0,'case':None,'lease':None,'ack_current':False,'target_exact':False,'final_receipt':False,'privacy':True,'consumers':True,'keys':True,'unknown':True,'op_invalidated':True,'bootstrap_invalidated':True}
check('genesis requires no nonexistent restore ACK',ready(genesis));post=dict(genesis,fence=1,minimum_fence=1,case='COMPLETED',ack_current=True,target_exact=True,final_receipt=True);check('exact post-cold current ACK',ready(post))
for key,value in [('roots',False),('common_gates',False),('state','REOPEN_PENDING'),('head_generation',2),('ack_current',False),('target_exact',False),('final_receipt',False),('privacy',False),('consumers',False),('keys',False),('unknown',False),('op_invalidated',False),('bootstrap_invalidated',False),('fence',0)]:check('post-cold denies '+key,ready(dict(post,**{key:value})),False)
check('contradictory genesis case denies',ready(dict(genesis,case='COMPLETED')),False)
# Exact actual intent preimages are modeled for this ASCII/safe-integer set (not signature verification).
for label,receipt,proof in [('request',o['request_receipt'],o['request_proof']),('decision',o['decision_receipt'],o['decision_proof'])]:
 digest=hashlib.sha256(json.dumps(o['intent_digest_preimages'][label],sort_keys=True,separators=(',',':')).encode()).hexdigest();check('actual TENANT_CASE digest join '+label,digest==receipt['intent_digest']==proof['action_binding']['intent_digest'])
# Real first-control joins the verified bootstrap tuple after accepted independent FIRST_OWNER gates.
bridge=json.loads((O/'FIRST_CONTROL_BOOTSTRAP_BRIDGE.json').read_text());binding=bridge['bootstrap_binding'];session=bridge['after_accepted_first_owner']['session'];first=bridge['first_resource']
for name in ['T0_attempt','T1_attempt','T1_evidence']:
 row=first[name];linked=first['T1_attempt']if name=='T1_evidence'else row;check('first-control actual source '+name,row['provider_binding_id']==binding['id']and row['actor_provider_id']==binding['provider_subject']and linked['actor_id']==binding['identity_id']and linked['session_id']==session['id']and linked['session_epoch']==session['session_epoch']and (name!='T1_evidence'or row['attempt_id']==linked['id']))
check('first-control no customer BotBinding prerequisite',first['T0_attempt']['source_kind']=='CANDIDATE_TOKEN'and first['T0_attempt']['binding_id']is None and session['audience_source_kind']=='INDEPENDENT_BOOTSTRAP'and session['audience_binding_id']is None)
check('provider bot is not actor identity',bridge['provider_observation']['provider_bot_id']!=binding['provider_subject']==bridge['provider_observation']['actor_member_user_id'])
check('candidate proof creates no BindingResource',first['T1_binding_resource']is None)
# Frame/enum boundaries are the actual canonical product fields, not a new ACTIVE/REJECTED vocabulary.
check('canonical initial Identity state preserved',b['identity']['state']=='ESTABLISHED')
cat=json.loads((R/'COMMAND_CATALOG.json').read_text());ops={v['id']:v for v in cat['operations']};bp=ops['CR-02.bootstrap.session.establish.v1'];private_codes=json.loads((R/'schemas/bootstrap-telegram-identity-source.schema.json').read_text())['$defs']['error']['properties']['code']['enum'];public_codes=json.loads((R/'schemas/common.schema.json').read_text())['$defs']['Error']['properties']['code']['enum']
check('every private bootstrap error has closed public mapping',set(bp['dispatch_binding']['private_to_public_error_codes'])==set(private_codes)and all(v in public_codes for v in bp['dispatch_binding']['private_to_public_error_codes'].values()))
check('bootstrap transport does not require an existing Session',bp['transport'].get('authentication_profile')=='BOOTSTRAP_CONTEXT_COOKIE_AND_VERIFIED_SOURCE')
check('own close no fresh-proof requirement',ops['CR-14.assurance.jit.close.v1']['assurance']=='CURRENT_OP_SESSION_OWN_GRANT_DENIAL_ONLY')
from jsonschema import Draft202012Validator
read_doc=json.loads((R/'schemas/op-case-reader.schema.json').read_text());reader_body=Draft202012Validator(dict(read_doc['$defs']['OpCaseJitReadRequest'],**{'$defs':read_doc['$defs']}))
check('actual closed public reader baseline shape',reader_body.is_valid(o['status_request']))
for field,value in [('tenant_session_id','same-shaped-id'),('installation_role','admin'),('verified_context',{'principal_id':'op-requester1'})]:
 bad=copy.deepcopy(o['status_request']);bad[field]=value;check('public reader body cannot supply authority field '+field,reader_body.is_valid(bad),False)
ip=json.loads((R/'INTERNAL_PROTOCOLS.json').read_text());check('no ordinary projection of OP audit even actor-ID collision',ip['audit_read_projection_policy']['event_type']=='OP_CASE_READ'and 'opaque actor_id equality'in ip['audit_read_projection_policy']['identity_boundary'])
events=json.loads((R/'EVENT_CATALOG.json').read_text())['events']
for eid in ['OpCaseApprovalRequested.v1','OpCaseApprovalDecided.v1']:
 event=next(v for v in events if v['event_id']==eid);check('private control consumers only '+eid,event['consumers']==['op_case_private_read_models','redacted_security_audit'])
# Addressed actual S4 readback: source clocks and causal order, not only shapes.
def epoch(t):return datetime.fromisoformat(t.replace('Z','+00:00')).timestamp()
check('stored nomination issuer is actual signed issuer',b['nomination']['issuer_id']==b['source']['nomination']['signature']['issuer_id'])
bs=b['session'];check('restricted session current access clock',epoch(bs['expires_at'])==min(epoch(bs['created_at'])+900,epoch(bs['hard_expires_at']),epoch(bs['last_activity_at'])+bs['inactivity_seconds']))
check('session authentication may outlive nomination without renewed bootstrap authority',bs['expires_at']>b['nomination']['expires_at'])
for a in o['assertions']:check('provider assertion at most60 seconds '+a['assertion_id'],0<epoch(a['expires_at'])-epoch(a['issued_at'])<=60)
for c in o['challenges']:
 if c['purpose']=='LOGIN':check('LOGIN challenge has no established principal '+c['id'],c['principal_id'] is None and c['session_id'] is None)
after=bridge['after_accepted_first_owner'];check('factor enrollment follows identity establish and precedes FIRST_OWNER grant',epoch(b['identity']['created_at'])<epoch(after['factor_registration']['enrolled_at'])<=epoch(after['capability_grant']['created_at']))
check('promoted session follows actual first-owner grant',epoch(after['capability_grant']['created_at'])<=epoch(after['session']['updated_at']))

# Every fresh CREATE_RESERVED child belongs to its actual coordinator stage.
for name in ['identity','binding','nomination','session','mutation_receipt']:
 record=b[name];check('bootstrap fresh child causal clock '+name,record['created_at']==b['identity']['created_at'] and record['updated_at']>=record['created_at'])
for name,record in after.items():check('postidentity fresh child '+name,record['created_at']>=b['identity']['created_at'] and record['updated_at']>=record['created_at'])
check('project preparation precedes verified factor',after['tenant']['created_at']<=after['factor_registration']['enrolled_at'])
check('first owner Session and tenant commit share actual grant time',after['session']['updated_at']==after['tenant']['updated_at']==after['capability_grant']['created_at'])
check('Session promotion retains original bootstrap creation',after['session']['created_at']==b['session']['created_at'])
for name in ['community','initial_resource']:check('project prepared child '+name,first[name]['created_at']==after['tenant']['created_at'])
check('control attempt after FIRST_OWNER',first['T0_attempt']['created_at']>=after['session']['updated_at'])
check('T1 attempt retains original creation',first['T1_attempt']['created_at']==first['T0_attempt']['created_at'])
check('observation before evidence commit',first['T1_attempt']['created_at']<=first['T1_evidence']['observed_at']<=first['T1_evidence']['created_at']==first['T1_attempt']['updated_at'])
check('resource control retains project preparation creation',first['T1_resource']['created_at']==first['initial_resource']['created_at'])
check('resource control update follows evidence',first['T1_resource']['updated_at']==first['T1_evidence']['created_at'])

# Current source and source-pinned reports distinguish producer proof from shape/model evidence.
paths=[Path(__file__).resolve().relative_to(Path.cwd()),O/'SECURITY_CROSS_RECORD_FIXTURE.json',R/'COMMAND_CATALOG.json',R/'INTERNAL_PROTOCOLS.json',R/'DATA_DICTIONARY.csv',R/'08_CONTRACTS.md',R/'09_DATA.md',R/'10_DELIVERY_STATES.md',R/'RESOURCE_ADMISSION.md',O/'S4_DEPENDENCIES.json',O/'FIRST_CONTROL_BOOTSTRAP_BRIDGE.json',R/'EVENT_CATALOG.json']
paths+=sorted((R/'schemas').glob('*.json'));paths+=sorted((R/'evidence/streams/stream-3').glob('R1_*VECTORS.json'))
sha=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip();inputs=[];exact=True
for p in paths:
 data=p.read_bytes();inputs.append({'path':str(p),'sha256':hashlib.sha256(data).hexdigest()});old=subprocess.run(['git','show',sha+':'+str(p)],capture_output=True)
 if old.returncode or old.stdout!=data:exact=False
report={'scope':'FINITE_DOCUMENTARY_SECURITY_CROSS_RECORD_GUARDS_NOT_CRYPTO_SQL_OR_PRODUCT','semantic_source_sha':fixture['semantic_source_sha'],'source_sha':sha if exact else None,'source_parent_sha':sha,'all_inputs_identical_to_source_commit':exact,'inputs':inputs,'dependencies':{'python':sys.version,'jsonschema':importlib.metadata.version('jsonschema'),'referencing':importlib.metadata.version('referencing')},'summary':{'cases':len(checks),'mismatches':sum(not x['matches']for x in checks)},'checks':checks,'runtime':'NOT_RUN','SQL':'NOT_RUN','crypto':'NOT_RUN','achieved_level':'NONE'}
(O/'SECURITY_JOIN_CHECK.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(report['summary']);print([x for x in checks if not x['matches']]);sys.exit(bool(report['summary']['mismatches']))
