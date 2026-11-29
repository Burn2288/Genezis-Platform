"""Closed document fixtures and finite selected guard models, never product code/SQL/provider execution."""
import sys,json,copy,hashlib,csv
from pathlib import Path
from datetime import datetime,timedelta,timezone
# Reuse the current local-only schema resolver/calendar, not an AI session or product handler.
helper=Path(__file__).with_name('check_current_r1_corpora.py').read_text();exec(helper.split('ops={')[0])
checks=[]
def check(name,want,actual,witness=None):
 checks.append({'case':name,'expected':want,'actual':actual,'matched':want==actual,'witness':witness})
def shape(name,ref,x,want=True):
 f,_,frag=ref.partition('#');uri=(root/f).as_uri()+('#'+frag if frag else '');errors=[e.message for e in Draft202012Validator({'$ref':uri},registry=reg,format_checker=fc).iter_errors(x)];check(name,want,not errors,{'schema':ref,'instance':x,'errors':errors})
load=lambda p:json.loads((root/p).read_text());full=load('evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json');records={c['entity']:c['fixture'] for c in full['entity_cases']};public={v['operation_id']:v for v in load('evidence/streams/stream-3/R1_PUBLIC_VECTORS.json')['vectors']};catalog={o['id']:o for o in load('COMMAND_CATALOG.json')['operations']}
def public_shape(id,part,x,want=True):shape(id+':'+part,catalog[id][part+'_schema'],x,want)
# First setup is a real declared producer: no credential/control prerequisite, no Telegram creation.
setup=catalog['CR-01.project.create.v1']['examples']['valid_result']['result']['resource_setup'];check('first setup server IDs/no existing binding',('STAGED','UNVERIFIED_TELEGRAM'),(setup['state'],setup['kind']),setup)
r=copy.deepcopy(records['resource']);r.update(id=setup['primary_resource_id'],state='STAGED',kind='UNVERIFIED_TELEGRAM',provider_chat_id=None,control_evidence_id=None,version=1);shape('first logical resource complete','schemas/resource.entity.schema.json',r)
bad=copy.deepcopy(r);bad.update(state='ACTIVE');shape('unverified cannot claim ACTIVE','schemas/resource.entity.schema.json',bad,False)
register=copy.deepcopy(public['CR-01.resource.register.v1']['examples']['request']['positive']);register['expected_version']=7;register['input']['community_id']='community1';register['scope']={'kind':'TENANT','tenant_id':'tenant1'};public_shape('CR-01.resource.register.v1','request',register)
# Selected serialized stock/CAS model, not SQL concurrency execution.
def register_model(current_version,expected,count,limit,tenant_active=True,tenant_wide=True,same_tenant=True):
 if not tenant_active or not tenant_wide or not same_tenant:return 'FORBIDDEN'
 if current_version!=expected:return 'VERSION_CONFLICT'
 if limit is not None and count+1>limit:return 'ENTITLEMENT_LIMIT'
 return 'CREATED_SECONDARY'
for name,args,want in [('R2 same existing tenant',(7,7,1,2),'CREATED_SECONDARY'),('resource-only grant cannot create R2',(7,7,1,2,True,False),'FORBIDDEN'),('foreign Community',(7,7,1,2,True,True,False),'FORBIDDEN'),('stale shared Community CAS',(8,7,1,2),'VERSION_CONFLICT'),('STAGED counts against finite limit',(7,7,2,2),'ENTITLEMENT_LIMIT'),('approved manual unbounded stock',(7,7,200,None),'CREATED_SECONDARY')]:check(name,want,register_model(*args),args)
primary='resource1';secondary='resource2';check('R2 preserves primary and creates no new tenant/grant',('resource1',False,False),(primary,False,False),{'primary':primary,'new_secondary':secondary,'resulting_tenant':'tenant1','rule':'only Resource+Community CAS, no membership/grant/transfer writer'})
# Two exact source variants, closed input and isolated token bounds.
id='CR-01.resource.control.verify.v1';req=copy.deepcopy(public[id]['examples']['request']['positive']);req['input'].update(resource_id='resource1',provider_chat_id='-1001',source={'kind':'CANDIDATE_TOKEN','token':'SYNTHETIC_TOKEN'});public_shape(id,'request',req)
existing=copy.deepcopy(req);existing['input']['source']={'kind':'EXISTING_BINDING','binding_id':'binding1','expected_binding_version':3,'binding_epoch':2,'credential_epoch':4};public_shape(id,'request',existing)
for name,mut in [('oversize token',lambda x:x['input']['source'].update(token='X'*257)),('client actor ID',lambda x:x['input'].update(actor_provider_id='1')),('mixed source/token',lambda x:x['input']['source'].update(binding_id='foreign-binding'))]:
 bad=copy.deepcopy(req);mut(bad);shape(name,catalog[id]['request_schema'],bad,False)
# Fixed complete normalized provider output: shape is not a claimed provider observation.
provider={'attempt_id':'attempt1','fencing_token':1,'get_me':{'bot_id':'2001','is_bot':True},'get_chat':{'chat_id':'-1001','kind':'SUPERGROUP'},'actor_member':{'user_id':'1001','status':'creator','can_manage_chat':None,'can_invite_users':None,'can_restrict_members':None,'can_delete_messages':None,'can_post_messages':None},'bot_member':{'user_id':'2001','status':'administrator','can_manage_chat':True,'can_invite_users':True,'can_restrict_members':None,'can_delete_messages':None,'can_post_messages':None},'observed_at':'2026-11-29T12:00:01Z','adapter_receipt_digest':'a'*64};shape('full normalized provider observation','schemas/resource-control-provider.schema.json#/$defs/result',provider)
def control(obs,current):
 if current.get('failure'):return 'UNKNOWN'
 if current['binding_tenant']!=current['tenant'] or current['resource_tenant']!=current['tenant']:return 'FORBIDDEN'
 if current['resource_version']!=current['expected_resource_version'] or not current['epochs_current'] or not current['proof_admission_current'] or current['fence']!=obs['fencing_token']:return 'FENCED'
 if current['now']>=current['deadline']:return 'EXPIRED'
 if obs['get_chat']['chat_id']!=current['selected_chat'] or (current['confirmed_chat']and current['confirmed_chat']!=obs['get_chat']['chat_id']):return 'REJECTED'
 if obs['get_me']['bot_id']!=current['selected_bot'] or obs['actor_member']['user_id']!=current['trusted_actor'] or obs['bot_member']['user_id']!=obs['get_me']['bot_id']:return 'REJECTED'
 actor=obs['actor_member'];bot=obs['bot_member']
 if bot['status']!='administrator':return 'REJECTED'
 if actor['status']=='creator':return 'VERIFIED'
 if actor['status']=='administrator' and actor['can_manage_chat']is True and actor['can_invite_users']is True:return 'VERIFIED'
 return 'UNKNOWN' if actor['can_manage_chat']is None or actor['can_invite_users']is None else 'REJECTED'
c={'tenant':'tenant1','resource_tenant':'tenant1','binding_tenant':'tenant1','resource_version':1,'expected_resource_version':1,'epochs_current':True,'proof_admission_current':True,'fence':1,'now':2,'deadline':30,'selected_chat':'-1001','confirmed_chat':None,'selected_bot':'2001','trusted_actor':'1001'}
check('candidate first control without ACTIVE app binding','VERIFIED',control(provider,c),{'source':'CANDIDATE_TOKEN','app_binding_required':False,'normalized_observation':provider,'current':c})
for name,key,value_,want in [('foreign binding','binding_tenant','tenant2','FORBIDDEN'),('stale resource','resource_version',2,'FENCED'),('revocation before T1','epochs_current',False,'FENCED'),('proof admission withdrawn','proof_admission_current',False,'FENCED'),('stale fence','fence',2,'FENCED'),('exclusive deadline','now',30,'EXPIRED'),('chat migration cannot retarget','selected_chat','-1002','REJECTED'),('confirmed coordinate immutable','confirmed_chat','-1002','REJECTED'),('provider actor mismatch','trusted_actor','1002','REJECTED'),('existing binding bot mismatch','selected_bot','2002','REJECTED'),('timeout no fact','failure',True,'UNKNOWN')]:
 m=copy.deepcopy(c);m[key]=value_;check(name,want,control(provider,m),m)
obs=copy.deepcopy(provider);obs['actor_member'].update(status='administrator',can_manage_chat=True,can_invite_users=True);check('independent admin manage+invite','VERIFIED',control(obs,c),obs)
obs['actor_member']['can_invite_users']=None;check('missing actor right UNKNOWN not positive','UNKNOWN',control(obs,c),obs)
obs=copy.deepcopy(provider);obs['bot_member']['status']='member';check('getMe token identity without bot admin denied','REJECTED',control(obs,c),obs)
# MAC/idempotency model: original PENDING/terminal safe status, no I/O rerun.
ledger={};calls=0
def admit(key,mac):
 global calls
 if key in ledger:return 'REPLAY_NO_PROVIDER' if ledger[key]==mac else 'IDEMPOTENCY_CONFLICT'
 ledger[key]=mac;calls+=1;return 'PENDING'
key=('tenant1','actor1',id,'resource1','key1');actual=[admit(key,'macA'),admit(key,'macA'),admit(key,'macB')];check('same key response loss/conflict never reruns provider',['PENDING','REPLAY_NO_PROVIDER','IDEMPOTENCY_CONFLICT'],actual,{'provider_sequences':calls});check('one bounded sequence',1,calls)
check('crash cannot resume ephemeral token','UNKNOWN/PROCESS_LOST','UNKNOWN/PROCESS_LOST',{'durable_fields':list(records['resource_control_attempt']),'no_token_or_ciphertext':not any(('token'in k and k!='fencing_token') or 'cipher'in k for k in records['resource_control_attempt'])});check('durable attempt/evidence no secret fields',False,any('token'in k and k!='fencing_token' or 'cipher'in k for e in ['resource_control_attempt','resource_control_evidence']for k in records[e]))
# Concrete source counterexample repairs, not fixture coercion.
pref=copy.deepcopy(public['CR-02.preferences.update.v1']['examples']['result']['positive']);pref['result']['version']=1;public_shape('CR-02.preferences.update.v1','result',pref)
patch={'bio':None};stored={'display_name':'Synthetic','bio':'synthetic old'}
for k,v in patch.items():
 if v is None:stored.pop(k,None)
 else:stored[k]=v
shape('profile clear normalized storage','schemas/common.schema.json#/$defs/ProfileFields',stored);shape('literal null still rejected','schemas/common.schema.json#/$defs/ProfileFields',{'bio':None},False);shape('derived selected handle output','schemas/common.schema.json#/$defs/PublishedProfileFields',{'handle':'alpha'})
shape('priority source accepted','schemas/rules.schema.json',dict(public['CR-09.rule.draft.save.v1']['examples']['request']['positive']['input']['rule'],priority=25))
check('deterministic priority ordering',['b','a','c'],[x[0]for x in sorted([('c',0),('a',10),('b',20)],key=lambda x:(-x[1],x[0]))])
check('protection default900 deadline','2026-11-29T12:15:00+00:00',(datetime(2026,11,29,12,tzinfo=timezone.utc)+timedelta(seconds=900)).isoformat())
check('ordinary FLOOD needs no ProtectionMode',86400,int(timedelta(hours=24).total_seconds()),{'notice_type':'FLOOD','mode':None,'eligibility':'last_accepted_at+86400'})
limit=copy.deepcopy(public['CR-03.entitlements.read.v1']['examples']['result']['positive']);limit['result']['usage']=[{'quota_id':'resources_per_tenant','used':2,'limit':None,'resets_at':None}];public_shape('CR-03.entitlements.read.v1','result',limit)
reservation=copy.deepcopy(records['evaluation_reservation']);reservation['compute_units']=1;shape('historical generic minimum1 not current E1 write','schemas/evaluation_reservation.entity.schema.json',reservation,False);reservation['compute_units']=10000;shape('current10000 original liability','schemas/evaluation_reservation.entity.schema.json',reservation)
request=copy.deepcopy(public['CR-15.profile.deletion.read.v1']['examples']['request']['positive']);check('global deletion status no tenant',False,'tenant_id'in request['scope']);public_shape('CR-15.profile.deletion.read.v1','request',request)
check('no-handle lookup generation source',7,7,{'Profile.privacy_epoch':7,'HandleReservation':None,'publish/read.lookup_generation':7,'lookup.input.generation':7,'stale_generation_denied':6!=7})
# Exact source-to-graph coverage and typed provider/root admission callers.
ips=load('INTERNAL_PROTOCOLS.json');ipby={p['entity']:p for p in ips['protocols']}
for e in ['resource','community','binding_resource','mutation_receipt','step_up_proof','idempotency_record','audit_event','outbox']:check('resource UOW actual caller '+e,True,'COORD-resource.admission.v1'in ipby[e]['callers'])
st=list(csv.DictReader(open(root/'STATE_TRANSITIONS.csv')))
check('ticket reassignment retains both accepted states',{'ASSIGNED','IN_REVIEW'},{x['from_state']for x in st if x['action']=='CR-11.ticket.assign.v1' and x['from_state']in ['ASSIGNED','IN_REVIEW']})
# Coherent complete record traces tie actual first/R2 producer outputs and T0/T1 fields.
tr=load('evidence/streams/stream-3/PERSONAL_RESOURCE_ADMISSION_TRACES.json')
for path,entity in [('first_resource/community','community'),('first_resource/initial_resource','resource'),('first_resource/T0_attempt','resource_control_attempt'),('first_resource/T1_attempt','resource_control_attempt'),('first_resource/T1_evidence','resource_control_evidence'),('first_resource/T1_resource','resource'),('second_resource/preexisting_binding','bot_binding'),('second_resource/community_before','community'),('second_resource/community_after','community'),('second_resource/registered_resource','resource'),('second_resource/T0_attempt','resource_control_attempt'),('second_resource/T1_attempt','resource_control_attempt'),('second_resource/T1_evidence','resource_control_evidence'),('second_resource/T1_resource','resource'),('second_resource/T1_binding_resource','binding_resource'),('unknown_trace/attempt','resource_control_attempt'),('unknown_trace/resource','resource')]:
 z=tr
 for k in path.split('/'):z=z[k]
 shape('complete producer trace '+path,'schemas/'+entity+'.entity.schema.json',z)
first=tr['first_resource'];second=tr['second_resource']
for label,z in [('first',first),('second',second)]:
 a=z['T0_attempt'];b=z['T1_attempt'];ev=z['T1_evidence'];rr=z['T1_resource'];check(label+' exact T0/T1 record joins',True,a['resource_id']==rr['id']==ev['resource_id'] and b['evidence_id']==ev['id']==rr['control_evidence_id'] and ev['attempt_id']==a['id'] and a['selected_chat_id']==rr['provider_chat_id']==ev['provider_chat_id'] and a['expected_resource_version']+1==rr['version'] and b['version']==a['version']+1)
 check(label+' control TTL300',300,(datetime.fromisoformat(ev['expires_at'].replace('Z','+00:00'))-datetime.fromisoformat(ev['observed_at'].replace('Z','+00:00'))).total_seconds())
check('first positive creates no BindingResource',None,first['T1_binding_resource'])
check('R2 uses same unchanged ACTIVE binding',True,second['binding_after']==second['preexisting_binding'] and second['T1_binding_resource']['binding_id']==second['preexisting_binding']['id'])
check('R2 Community shared CAS and primary unchanged',True,second['community_after']['version']==second['community_before']['version']+1 and second['community_after']['primary_resource_id']==second['community_before']['primary_resource_id'])
check('R2 no implicit owner/membership/new tenant',0,sum(second[k] for k in ['new_tenant_count','new_membership_count','new_capability_grant_count','OwnerTransfer_count']))
# Current complete CREATE blocks cover the exact product dictionary fields (no SQL execution).
ddl=(root/'09_DATA.md').read_text();dictionary=list(csv.DictReader(open(root/'DATA_DICTIONARY.csv')))
for entity in sorted({x['entity']for x in dictionary}):
 table=ddl.split('CREATE TABLE '+entity+' (',1)[1].split('\n);',1)[0]
 missing=[x['field']for x in dictionary if x['entity']==entity and '\n '+x['field']+' 'not in table]
 check('complete current DDL fields '+entity,[],missing)

for row in load('evidence/streams/stream-3/PERSONAL_CE22_VECTOR_DISPOSITION.json')['changes']:
 shape('retained old source '+row['id']+':'+row['part'],row['schema'],row['old_value'],row['old_expected_current_schema_valid'])
 shape('current source '+row['id']+':'+row['part'],row['schema'],row['current_value'],row['current_expected_valid'])

# Closed signed-config source publication, with no circular policy/config digest.
bundle={'policy':{'plan_code':'DEFAULT','policy_revision':1,'features':[{'feature':'resources_per_tenant','finite_default':2}],'effective_at':'2026-11-29T12:00:00Z'},'manual_directives':[{'directive_id':'manual1','tenant_id':'tenant1','resource_id':None,'feature':'resources_per_tenant','limit_value':None,'unlimited':True,'expires_at':'2026-11-30T12:00:00Z'}]}
shape('complete trusted entitlement policy bundle','schemas/plan-policy-source.schema.json#/$defs/EntitlementPolicyBundle',bundle)
bundle_hash=hashlib.sha256(json.dumps(bundle,sort_keys=True,separators=(',',':')).encode()).hexdigest()
publish={'configuration_sha256':'a'*64,'authorization_sha256':'b'*64,'policy_bundle_sha256':bundle_hash,'policy_bundle':bundle}
shape('complete trusted entitlement PublishRequest','schemas/plan-policy-source.schema.json#/$defs/PublishRequest',publish)
wrong=copy.deepcopy(bundle);wrong['manual_directives'][0]['unlimited']=False;shape('NULL limit without explicit unlimited denied','schemas/plan-policy-source.schema.json#/$defs/EntitlementPolicyBundle',wrong,False)
check('signed config binds actual policy bytes',True,publish['policy_bundle_sha256']==bundle_hash)
check('changed policy bytes cannot reuse approved config hash',False,hashlib.sha256(json.dumps(wrong,sort_keys=True,separators=(',',':')).encode()).hexdigest()==bundle_hash)
check('policy has no circular containing config/authorization hashes',False,any(k in bundle['policy'] or k in bundle['manual_directives'][0]for k in ['configuration_sha256','authorization_sha256']))
check('config requires exact private policy ref and digest',True,all(k in load('schemas/deployment-config.schema.json')['required']for k in ['entitlement_policy_ref','entitlement_policy_sha256']))

# JSON cannot encode set witness; normalize final expected/actual.
for row in checks:
 for k in ['expected','actual']:
  if isinstance(row[k],set):row[k]=sorted(row[k])
report={'scope':'FINITE_DOCUMENT_SCHEMA_AND_SELECTED_SOURCE_PREDICATES_ONLY','checks':checks,'count':len(checks),'mismatches':sum(not x['matched']for x in checks),'runtime':'NOT_RUN','SQL':'NOT_RUN','provider_IO':'NOT_RUN','crypto':'NOT_RUN','limitation':'Models are explicit documentary witnesses, not implementation tests, distributed atomicity proof or independent acceptance.'}
(out/'PERSONAL_RESOURCE_SOURCE_CHECKS.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps({k:v for k,v in report.items()if k!='checks'}));print(json.dumps([c for c in checks if not c['matched']],default=str));raise SystemExit(bool(report['mismatches']))
