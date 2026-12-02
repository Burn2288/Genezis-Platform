"""Build and validate complete documentary state records. No product execution.
Usage: python check_full_state_records.py path/to/docs/d2/v2
Only local schema files beneath the supplied root are resolved. Unavailable
external-editor schemas are reported BLOCKED rather than treated as passing.
"""
from pathlib import Path
from urllib.parse import urljoin,urlparse,unquote
import sys,json,csv,copy,re
from datetime import datetime, timezone
from referencing import Registry, Resource
from jsonschema import Draft202012Validator,FormatChecker
from referencing.jsonschema import DRAFT202012
# The environment may omit optional RFC3339 dependencies; enforce UTC calendar validity explicitly.
format_checker=FormatChecker()
@format_checker.checks('date-time',raises=(ValueError,TypeError))
def utc_datetime(value):
 if not isinstance(value,str):return True
 if not value.endswith('Z'):return False
 datetime.fromisoformat(value[:-1]+'+00:00');return True
from jsonschema import Draft202012Validator,FormatChecker
root=Path(sys.argv[1]).resolve();schema_root=root/'schemas';loaded={}
def get(uri):
 clean=uri.split('#',1)[0];u=urlparse(clean)
 if u.scheme not in ('','file'):raise FileNotFoundError('nonlocal schema forbidden: '+uri)
 path=Path(unquote(u.path)) if u.scheme else schema_root/clean
 path=path.resolve()
 if not path.is_relative_to(root):raise FileNotFoundError('schema outside local root: '+uri)
 if not path.is_file():raise FileNotFoundError('external editor schema unavailable: '+str(path.relative_to(root)))
 if path not in loaded:loaded[path]=json.loads(path.read_text())
 return loaded[path],path.as_uri()
def retrieve(uri):return Resource.from_contents(get(uri)[0],default_specification=DRAFT202012)
registry=Registry(retrieve=retrieve)
for path in schema_root.glob('*.json'):
 s=json.loads(path.read_text());resource=Resource.from_contents(s,default_specification=DRAFT202012);registry=registry.with_resource(path.as_uri(),resource)
 if '$id' in s:registry=registry.with_resource(urljoin(path.as_uri(),s['$id']),resource)
def deref(s,base):
 if '$ref' not in s:return s,base
 uri=urljoin(base,s['$ref']);doc,newbase=get(uri);fragment=uri.partition('#')[2]
 for part in fragment.lstrip('/').split('/') if fragment else []:doc=doc[int(part)] if isinstance(doc,list) else doc[part.replace('~1','/').replace('~0','~')]
 return deref(doc,newbase)
def value(s,base,name='',depth=0):
 if depth>16:raise ValueError('bounded fixture generation depth reached')
 s,base=deref(s,base)
 if 'const'in s:return s['const']
 if 'enum'in s:return s['enum'][0]
 if 'oneOf'in s and 'properties' not in s:return value(s['oneOf'][0],base,name,depth+1)
 if 'anyOf'in s:
  branch=next((x for x in s['anyOf'] if x.get('type')=='null'),s['anyOf'][0]);return value(branch,base,name,depth+1)
 t=s.get('type','object' if 'properties'in s else 'string')
 if isinstance(t,list):t='null' if 'null'in t else t[0]
 if t=='null':return None
 if t=='boolean':return False
 if t in ('integer','number'):return max(s.get('minimum',0),1)
 if t=='object':
  record={k:value(s.get('properties',{}).get(k,{}),base,k,depth+1) for k in s.get('required',[])}
  if 'oneOf'in s:
   for k,prop in s['oneOf'][0].get('properties',{}).items():record[k]=value(prop,base,k,depth+1)
  return record
 if t=='array':
  arr=[value(s.get('items',{}),base,name,depth+1) for _ in range(s.get('minItems',0))]
  if s.get('uniqueItems'):
   for i,x in enumerate(arr):
    if isinstance(x,str):arr[i]=x+str(i)
  return arr
 if s.get('format')=='date-time':return '2026-11-28T20:00:00Z'
 pattern=s.get('pattern','')
 if '64' in pattern and ('a-f' in pattern or '0-9a-f' in pattern):return 'a'*64
 if 'digest'in name:return 'a'*64
 if name in ('normalized_key','normalized_handle','handle'):return 'alpha'
 if name=='locale':return 'en'
 if '^[0-9]'in pattern or pattern.startswith('^-?'):return '1'
 return 'x'*max(1,s.get('minLength',1))
def specialize(record,schema,entity,state):
 props=schema.get('properties',{})
 if 'state'in props and state!='CURRENT':record['state']=state
 if entity=='resource' and state=='STAGED':record.update(kind='UNVERIFIED_TELEGRAM',provider_chat_id=None,control_evidence_id=None)
 if entity=='resource_control_attempt':record.update(evidence_id='evidence1' if state=='VERIFIED' else None,reason_code='PENDING' if state=='PENDING' else state)
 if entity=='session':
  record.update(audience_source_kind='BOT_BINDING',audience_binding_id='binding1',binding_epoch=1,authority_class='PRIVILEGED',inactivity_seconds=900,last_activity_at='2026-11-28T20:00:00Z',hard_expires_at='2026-11-29T04:00:00Z',expires_at='2026-11-28T20:15:00Z',access_token_hash='a'*64,refresh_token_hash='b'*64,credential_hash_key_version=1,refresh_generation=1,identity_epoch=1,privacy_epoch=1)
  if state=='BOOTSTRAP':record.update(audience_source_kind='INDEPENDENT_BOOTSTRAP',audience_binding_id=None,binding_epoch=None,authority_class='BOOTSTRAP',scope_kind='GLOBAL_OWNER',tenant_id=None,global_owner_id=record['subject_id'],bootstrap_nomination_id='nomination1',purpose='BOOTSTRAP_RESTRICTED')
 if entity=='session_refresh_use':record.update(generation=1,result_generation=2,token_hash='b'*64,used_at='2026-11-28T20:01:00Z',expires_at='2026-12-06T04:00:00Z')
 if entity=='export_job':
  if state=='READY':record.update(artifact_ref='protected-artifact1',artifact_sha256='c'*64,expires_at='2026-11-29T20:00:00Z',failure_code=None)
  elif state=='FAILED':record.update(artifact_ref=None,artifact_sha256=None,failure_code='BUILD_FAILED')
 if entity=='export_download_receipt':record.update(redeemed_at='2026-11-28T20:01:00Z' if state=='REDEEMED' else None,expires_at='2026-11-28T20:05:00Z',export_job_version=2,artifact_sha256='c'*64)
 if entity=='mutation_receipt':record['committed_at']='2026-11-28T20:00:00Z'
 if 'scope_kind'in props and 'global_owner_id' in props:record.update(scope_kind='TENANT',tenant_id='t1',global_owner_id=None)
 if entity=='automation_window':record.update(scope_kind='RESOURCE',scope_id='resource1',tenant_id='t1',minute_start='2026-11-28T20:00:00Z')
 if entity=='step_up_proof':
  record['binding_kind']='LOCAL_MUTATION' if state=='BOUND' else 'UNBOUND'
  record['mutation_receipt_id']='receipt1' if state=='BOUND' else None;record['operation_id']=None
  if 'bound_at'in props:record['bound_at']='2026-11-28T20:00:00Z' if state=='BOUND' else None
 if entity=='invited_factor_permit':
  record.update(tenant_id='tenant1',subject_id='recipient1',audience='bot1',source_kind='TEAM_INVITATION',team_invitation_id='invitation1',owner_transfer_id=None,source_version=1,issuer_subject_id='issuer1',issuer_epoch=1,created_at='2026-11-28T20:00:00Z',expires_at='2026-11-28T20:04:00Z',enrollment_id='enrollment1' if state=='CONSUMED' else None,consumed_at='2026-11-28T20:01:00Z' if state=='CONSUMED' else None,revoked_at='2026-11-28T20:01:00Z' if state=='REVOKED' else None)
 if entity=='factor_enrollment':
  record.update(admission_kind='FIRST_FACTOR',permit_id='permit1',invited_permit_id=None,recovery_authorization_id=None,authorizing_proof_id=None)
  if state=='VERIFIED':record['factor_id']='factor1'
 if entity=='admission_space_grant':record.update(outcome_code='GRANTED',access_grant_id='grant1',denial_reason=None)
 if entity=='onboarding_submission' and state=='SUBMITTED':
  answer_schema,answer_base=deref(props['answers']['anyOf'][0],(schema_root/'onboarding_submission.entity.schema.json').as_uri())
  record['answers']=value(answer_schema,answer_base,'answers')
  if isinstance(record['answers'],dict):record['answers']['rules_accepted']=True
 if entity=='consumer_application':
  record.update(consumer_id='runner_v1',event_id='event1',event_digest='a'*64)
  if state=='APPLIED':record.update(domain_commit_id='commit1',applied_at='2026-11-28T20:00:00Z')
  else:record.update(domain_commit_id=None,applied_at=None)
 if entity=='moderation_window':
  record.update(count=128 if state=='OVERFLOW' else 6,threshold_active=state!='OVERFLOW',episode_version=1,episode_id='episode1',last_ingress_sequence=128,watermark_at='2026-11-28T20:00:00Z',paused_until='2026-11-28T20:00:10Z' if state=='OVERFLOW' else None)
 if entity=='detector_policy':record.update(window_ms=10000,threshold=5,clock='OBSERVED_RECEIVE_TIME',max_items=128,active_key_limit=10000,notice_type='FLOOD',limits_version=2)
 if entity=='onboarding_reminder':
  record.update(next_due_at='2026-11-28T21:00:00Z',deadline='2026-11-29T20:00:00Z',last_admitted_at='2026-11-28T20:00:00Z' if state=='ADMITTED' else None,operation_id='op1' if state=='ADMITTED' else None)
 if entity=='protection_mode':
  record.update(starts_at='2026-11-28T20:00:00Z',activated_at='2026-11-28T20:00:00Z',expires_at='2026-11-28T20:15:00Z',stopped_at='2026-11-28T20:01:00Z' if state=='STOPPED' else None,coverage='OBSERVED_ONLY',reason_code='MANUAL_RAID',generation=1,fact_count=1,current_minute_start='2026-11-28T20:00:00Z',current_minute_fact_count=1,activation_mutation_receipt_id='protection-admission1')
 if entity=='profile':
  if 'visibility'in props:record['visibility']={'audience':'PRIVATE','context_ids':[]}
  if state=='PUBLISHED':record['visibility']={'audience':'EXPLICIT_CONTEXT','context_ids':['ctx1']}
 if entity=='moderation_restriction':record.update(dimensions={'send_messages':False},reason_class='SPAM',expires_at='2026-11-28T20:05:00Z')
 if entity=='idempotency_record':record.update(scope_kind='TENANT',tenant_id='tenant1',global_owner_id=None,actor_id='actor1',command_id='CR-15.profile.create.v1',contract_version=1,target_key=None,client_key='create-profile-key1',payload_digest='a'*64,result=copy.deepcopy(ops['CR-15.profile.create.v1']['examples']['valid_result']),expires_at='2026-12-05T20:00:00Z')
 if entity=='evaluation_commit':record.update(evaluation_id='evaluation1',reservation_id='reservation1',status='MATCH',actual_units=300,committed_intents=1,plan_id='plan1',completed_event_id='evaluation-event1',audit_event_id='audit1',committed_at='2026-11-28T20:00:01Z')
 if entity=='newcomer_observation':record.update(membership_episode_id='episode1',verified_join_event_id='join1',provider_join_event_key='join-key1',observed_join_at='2026-11-28T20:00:00Z',first_received_at='2026-11-28T20:00:01Z',newcomer_until='2026-11-29T20:00:00Z')
 if entity=='protection_fact':record.update(mode_id='mode1',membership_episode_id='episode1',generation=1,mode_revision=2,kind='NEWCOMER_PROTECTION_REVIEW',coverage='OBSERVED_ONLY',observed_at='2026-11-28T20:00:02Z',expires_at='2026-11-28T20:15:00Z',source_join_event_id='join1',causal_root_id='root1',notification_eligible=True)
 if entity=='protection_mode_item':record.update(mode_id='mode1',generation=1,membership_episode_id='episode1',fact_id='protectionfact1',review_kind='NEWCOMER_REVIEW')
 if entity=='custody_intake':
  record.update(id='intake1',original_request_id='request1',actor_id='actor1',tenant_id='tenant1',resource_id='resource1',audience='bot-audience',intent_id='intent1',idempotency_key='key1',proof_id='proof1',mutation_receipt_id='admission1',proof_reservation_state='TERMINATED' if state in ('REJECTED','EXPIRED','REVOKED') else 'COMMITTED',credential_id='credential1',receipt_id='custody1' if state=='VERIFIED' else None,verified_bot_id='bot1' if state=='VERIFIED' else None,created_at='2026-11-28T20:00:00Z',expires_at='2026-11-28T20:05:00Z',lease_owner='validator1' if state=='VERIFYING' else None,lease_until='2026-11-28T20:00:30Z' if state=='VERIFYING' else None,fencing_token=1,validation_attempts=1 if state!='PENDING_VALIDATION' else 0)
 if entity=='custody_intake' and 'prepare_ref' in props:
  record.update(prepare_ref='prepare1',verification_attestation=None,verified_phase_ref=None)
  if state=='VERIFIED':
   att=copy.deepcopy(json.loads((root/'evidence/streams/stream-3/CUSTODY_CONTINUATION_INPUTS.json').read_text())['attestation'])
   att.update(attestation_ref='attestation1',prepare_ref='prepare1',credential_id='credential1',credential_version=1,payload_id='credential1-v1',external_reservation_ref='ledger1',local_mutation_receipt_id='admission1',verified_bot_id='bot1')
   att['context'].update(tenant_id='tenant1',actor_id='actor1',audience='bot-audience')
   att.update(issued_at='2026-11-28T20:00:05Z',expires_at='2026-11-28T20:01:05Z');att['signature'].update(signed_at='2026-11-28T20:00:05Z',valid_until='2026-11-28T20:01:05Z');record['updated_at']='2026-11-28T20:00:10Z'
   record.update(verification_attestation=att,verified_phase_ref='phase1')
 if entity=='sealed_credential':
  record.update(id='credential1',intake_id='intake1',tenant_id='tenant1',binding_id='binding1' if state=='ACTIVE' else None,bot_id=None if state=='PENDING_VALIDATION' else 'bot1',encrypted_blob='A'*32,aead_nonce='A'*16,issued_at='2026-11-28T20:00:00Z',expires_at=None if state=='ACTIVE' else '2026-11-28T20:05:00Z',revoked_at='2026-11-28T20:01:00Z' if state=='REVOKED' else None,external_reservation_id='ledger1',payload_id='credential1-v1' if state=='PENDING_VALIDATION' else 'credential1-v2',product_key_id='product-key1',key_generation=1,store_generation=1,material_version=1 if state=='PENDING_VALIDATION' else 2,allocation_sequence=1 if state=='PENDING_VALIDATION' else 2,credential_version=1 if state=='PENDING_VALIDATION' else 2)
 if entity=='custody_receipt':
  record.update(id='custody1',intake_id='intake1',credential_id='credential1',actor_id='actor1',tenant_id='tenant1',resource_id='resource1',audience='bot-audience',bot_id='bot1',intent_id='intent1',expires_at='2026-11-28T20:05:00Z',consumed_at='2026-11-28T20:01:00Z' if state=='CONSUMED' else None,revoked_at='2026-11-28T20:01:00Z' if state=='REVOKED' else None)
 if entity=='custody_nonce_counter':record.update(nonce_prefix='a'*8,next_counter=2)
 if entity=='evaluation_reservation':
  record.update(compute_upper_bound=10000,compute_refunded=0,completion_proven=False,actual_compute_units=None)
  if state=='RESERVED':record.update(compute_units=10000,compute_debited=10000,committed_plan_id=None,action_units=0,event_units=0)
  elif state=='COMMITTED':record.update(actual_compute_units=4000,completion_proven=True,compute_refunded=6000,compute_debited=4000,committed_plan_id='plan1',action_units=1,event_units=1)
  elif state in ('STOPPED','NO_MATCH','CLOSED'):record.update(compute_debited=10000,committed_plan_id=None,action_units=0,event_units=0)
 return {k:v for k,v in record.items() if k in props}
all_transition_rows=list(csv.DictReader((root/'STATE_TRANSITIONS.csv').open()));transitions=[t for t in all_transition_rows if t.get('transition_kind','ACTIVE')!='ALIAS'];alias_rows=[t for t in all_transition_rows if t.get('transition_kind')=='ALIAS'];assert all(a['alias_of_transition'] in {t['transition_id'] for t in transitions} and not a['event_id'] for a in alias_rows);inventory=list(csv.DictReader((root/'AUTOMATA_INVENTORY.csv').open()));machine_entities={}
for row in inventory:
 if row['kind']=='ENTITY' and row['machine']!='NO_SEPARATE_MACHINE':machine_entities.setdefault(row['machine'],[]).append(row['record_or_operation'])
machine_entities['FormDraft']=['form_version']
machine_entities['TenantSettings']=['tenant']
vectors_path=root/'evidence/streams/stream-3/R1_PUBLIC_VECTORS.json'
lifecycle_path=root/'evidence/streams/stream-3/R1_LIFECYCLE_VECTORS.json'
auth02_vectors_path=root/'evidence/streams/stream-3/R1_AUTH02_VECTORS.json'
auth02_vectors=json.loads(auth02_vectors_path.read_text()) if auth02_vectors_path.exists() else None
version_vectors_path=root/'evidence/streams/stream-3/R1_VERSION_CLASS_VECTORS.json'
version_vectors=json.loads(version_vectors_path.read_text())['vectors'] if version_vectors_path.exists() else []
lifecycle_vectors=json.loads(lifecycle_path.read_text()) if lifecycle_path.exists() else None
public_vectors={v['operation_id']:v for v in json.loads(vectors_path.read_text())['vectors']} if vectors_path.exists() else {}
ops={o['id']:o for o in json.loads((root/'COMMAND_CATALOG.json').read_text())['operations']};events={e['event_id']:e for e in json.loads((root/'EVENT_CATALOG.json').read_text())['events']}
cases=[]
for t in transitions:
 entities=machine_entities.get(t['machine'],[])
 if not entities:
  cases.append({'transition_id':t['transition_id'],'status':'BLOCKED','reason':'no exact stored record binding','machine':t['machine']});continue
 targets=t['from_state'].split('|') if t['to_state']=='SAME' else t['to_state'].split('|')
 for entity in entities:
  for target in targets:
   try:
    path=schema_root/(entity+'.entity.schema.json');schema,base=get(path.as_uri());schema=copy.deepcopy(schema);schema['$id']=path.as_uri();fixture=value(schema,base)
    fixture=specialize(fixture,schema,entity,target)
    if t['transition_id'] in ['ST-277','ST-278']:
     source=json.loads((root/'evidence/streams/stream-3/resume-01/SECURITY_CROSS_RECORD_FIXTURE.json').read_text())['op_case'];fixture=copy.deepcopy(source['pending_approval'] if t['transition_id']=='ST-277' else source['approved_approval']);fixture['state']=target
    if entity=='session' and t['transition_id']=='ST-220':fixture.update(audience_source_kind='INDEPENDENT_BOOTSTRAP',audience_binding_id=None,binding_epoch=None,bootstrap_nomination_id='nomination1',purpose='STANDARD',session_epoch=2)
    if entity=='session' and t['action'] in ['CR-02.session.refresh.v1','internal.session.refresh.reuse.revoke.v1']:fixture.update(refresh_generation=2,access_token_hash='c'*64,refresh_token_hash='d'*64)
    checkpoint_source=None
    if t['transition_id'] in ['ST-249','ST-250']:
     source=copy.deepcopy(fixture);source.update(state='VERIFYING',verification_attestation=None,verified_phase_ref=None,verified_bot_id=None,version=2,updated_at='2026-11-28T20:00:00Z')
     completed=specialize(copy.deepcopy(fixture),schema,entity,'VERIFIED')
     att=copy.deepcopy(completed['verification_attestation'])
     if t['transition_id']=='ST-250':source.update(verification_attestation=att,verified_bot_id='bot1',version=3,updated_at='2026-11-28T20:00:06Z')
     fixture=copy.deepcopy(source);fixture.update(verification_attestation=att,verified_bot_id='bot1',verified_phase_ref='phase1' if t['transition_id']=='ST-250' else None,updated_at='2026-11-28T20:00:07Z' if t['transition_id']=='ST-250' else '2026-11-28T20:00:06Z')
     checkpoint_source=source
    if t['transition_id']=='ST-203':fixture.update(fact_count=0,current_minute_fact_count=0,coverage='OBSERVED_ONLY')
    if t['transition_id']=='ST-248':fixture.update(fact_count=1000,current_minute_fact_count=100,coverage='LIMITED')
    if 'version' in fixture:fixture['version']=1 if t['from_state'].split('|')[0] in ['ABSENT','ABSENT_RECORD'] else 2
    if t['transition_id'] in ['ST-249','ST-250','ST-231']:fixture['version']={'ST-249':3,'ST-250':4,'ST-231':5}[t['transition_id']]
    errors=[{'path':list(e.path),'message':e.message} for e in Draft202012Validator(schema,registry=registry,format_checker=format_checker).iter_errors(fixture)]
    case={'transition_id':t['transition_id'],'entity':entity,'target_state':target,'status':'FAIL' if errors else 'PASS','schema':str(path.relative_to(root)),'fixture':fixture,'errors':errors,'guard_review':t['guard'],'atomic_review':t['atomic_changes'],'event_schema':'EVENT_CATALOG.json '+t['event_id'],'event_defined':t['event_id'] in events}
    if checkpoint_source is not None:
     source_errors=[e.message for e in Draft202012Validator(schema,registry=registry,format_checker=format_checker).iter_errors(checkpoint_source)]
     changed=sorted(k for k in fixture if fixture[k]!=checkpoint_source[k]);expected=sorted(['verification_attestation','verified_bot_id','updated_at','version'] if t['transition_id']=='ST-249' else ['verified_phase_ref','updated_at','version']);delta_ok=changed==expected and fixture['version']==checkpoint_source['version']+1
     case['checkpoint_source_fixture']=checkpoint_source;case['checkpoint_delta_check']={'changed_fields':changed,'expected_fields':expected,'version_increment_exact':fixture['version']==checkpoint_source['version']+1,'source_schema_errors':source_errors,'valid':delta_ok and not source_errors}
     if not delta_ok or source_errors:case['status']='FAIL'
    if t['event_id'] in events:
     es=copy.deepcopy(events[t['event_id']]['schema']);event_fixture=value(es,(root/'EVENT_CATALOG.json').as_uri())
     event_fixture.update(aggregate_id=fixture.get('id','aggregate1'),aggregate_version=fixture.get('version',1),tenant_id='tenant1',resource_id='resource1',scope={'kind':'TENANT','tenant_id':'tenant1'})
     payload=event_fixture.get('payload',{})
     if 'aggregate_id' in payload:payload['aggregate_id']=event_fixture['aggregate_id']
     if 'state' in payload and target!='CURRENT':payload['state']=target
     if 'previous_state' in payload:payload['previous_state']=t['from_state'].split('|')[0]
     if 'prepare_ref' in payload:payload['prepare_ref']=fixture['prepare_ref']
     if 'attestation_ref' in payload:payload['attestation_ref']=fixture['verification_attestation']['attestation_ref']
     if 'phase_ref' in payload:payload['phase_ref']=fixture['verified_phase_ref']
     ev_errors=[e.message for e in Draft202012Validator(es,registry=registry,format_checker=format_checker).iter_errors(event_fixture)]
     case['full_event_check']={'fixture':event_fixture,'errors':ev_errors,'status':'FAIL' if ev_errors else 'PASS'}
     if ev_errors:case['status']='FAIL'
    op=ops.get(t['action']);case['operation_link']=({'operation_id':op['id'],'request_schema':op['request_schema'],'result_schema':op['result_schema'],'error_schema':op['error_schema']} if op else {'internal_procedure':t['action'],'typed_owner_protocol':'INTERNAL_PROTOCOLS.json; transition exact guards/atomic set'})
    if op:
     case['linked_public_schema_checks']={}
     for phase in ['request','result','error']:
      phase_ref=op[phase+'_schema'];uri=(root/phase_ref.split('#')[0]).as_uri()+('#'+phase_ref.split('#',1)[1] if '#' in phase_ref else '')
      doc,phase_base=get(uri);frag=uri.partition('#')[2]
      for part in frag.lstrip('/').split('/') if frag else []:doc=doc[int(part)] if isinstance(doc,list) else doc[part.replace('~1','/').replace('~0','~')]
      inst=copy.deepcopy(op.get('examples',{}).get('valid_'+phase,public_vectors.get(op['id'],{}).get('examples',{}).get(phase,{}).get('positive')))
      if t.get('result_fixture_branch')=='FIRST_OWNER' and phase in ['request','result']:
       seq=lifecycle_vectors['vectors'] if isinstance(lifecycle_vectors,dict) else lifecycle_vectors
       chosen=seq[0 if phase=='request' else 3]
       inst=copy.deepcopy(chosen.get('instance',chosen.get('value',chosen.get('fixture',chosen))))
      if t.get('result_fixture_branch') in ['CREATE','UPDATE'] and phase in ['request','result']:
       selected=next(v for v in version_vectors if v['operation_id']==op['id'] and v['type']==phase and v['case']==t['result_fixture_branch']+' '+phase)
       inst=copy.deepcopy(selected['value'])
      if t.get('result_fixture_branch')=='INVITED_FIRST_FACTOR' and phase in ['request','result']:
       seq=auth02_vectors['vectors'] if isinstance(auth02_vectors,dict) else auth02_vectors
       selected=next(v for v in seq if (v.get('operation_id')==op['id'] or v.get('schema')=='schemas/'+op['id']+'.schema.json') and v.get('type')==phase and v.get('expected_schema_valid') and ('TEAM_INVITATION' in v.get('case','') or 'INVITED_FIRST_FACTOR' in v.get('case','')))
       inst=copy.deepcopy(selected['value'])
      if inst is not None and phase=='result':
       case['exact_result_target']={k:t.get(k,'') for k in ['result_target_entity','result_target_role','result_state_pointer','result_projection','result_version_pointer','result_timing']}
       body=inst.get('result',{});sid=t['transition_id'];expected_state=target
       if sid in ['ST-038','ST-116']:expected_state='PUBLISHED'
       elif sid in ['ST-194']:expected_state='PENDING'
       elif sid=='ST-012':expected_state='CORRECTED'
       elif sid=='ST-026':expected_state='CHALLENGE'
       elif sid=='ST-027':expected_state='ACTIVE';body['version']=1;body['challenge_version']=fixture['version']
       elif sid=='ST-078':expected_state='ACTIVE';body['version']=1;body['enrollment_version']=fixture['version']
       elif sid=='ST-110':expected_state='STAGED';body['version']=1;body['source_version']=fixture['version']
       elif sid=='ST-129':expected_state='CONFIRMED_ADAPTER_RESPONSE';body['handoff_state']='CONSUMED';body['handoff_version']=fixture['version']
       elif sid=='ST-183':expected_state='ACTIVE';body['purpose']='BOOTSTRAP_RESTRICTED'
       elif sid=='ST-195':expected_state='ACTIVE';body['version']=1;body['invitation_version']=fixture['version']
       elif sid=='ST-024':body['version']=1;body['invitation_version']=2
       elif sid in ['ST-238','ST-239','ST-240','ST-245']:expected_state='ACTIVE'
       elif sid=='ST-244':expected_state='STAGED'
       elif t['result_target_role']=='CREATED_PERMIT':expected_state='ISSUED';body['version']=1
       elif t['result_target_role']=='TERMINAL_EVALUATION_OUTCOME':expected_state='MATCH';body['planned_action_count']=1;body['reason']='OK'
       if t.get('result_fixture_branch')=='FIRST_OWNER':
        expected_state='ACTIVE';body['state']='ACTIVE';body['version']=2;body['owner_capability_version']=1;body['session_state']='ACTIVE';body['session_version']=2
       if 'state' in body and target!='CURRENT':body['state']=expected_state
       elif 'state' not in body:case['exact_result_target']['state_exposure']='NOT_EXPOSED_IN_THIS_RESULT; stored record/event and owning read are authoritative'
       if 'version' in body and sid not in ['ST-078','ST-110','ST-195','ST-024','ST-027'] and t['result_target_role'] not in ['CREATED_PERMIT','FIRST_OWNER_ACTIVATION_RECEIPT']:body['version']=fixture.get('version',body['version'])
       if t.get('result_fixture_branch') in ['PROTECTION_START','PROTECTION_STOP']:
        branch=next(b for b in doc['properties']['result']['oneOf'] if b['properties']['intent'].get('const')==t['result_fixture_branch'])
        body=value(branch,phase_base);body['mode']['state']=target;body['mode']['version']=fixture['version'];body['mode']['generation']=fixture.get('generation',1);inst['result']=body
       if sid=='ST-229':body['state']='PENDING_VALIDATION';body['intake_version']=fixture['version']
       if sid=='ST-196':body['target_kind']='INVITATION'
       if sid=='ST-025':body['target_kind']='CAPABILITY'
       resolved={}
       for label,column in [('state','result_state_pointer'),('version','result_version_pointer')]:
        ptr=t.get(column,'')
        if ptr.startswith('/'):
         node=inst
         try:
          for part in ptr.lstrip('/').split('/'):node=node[part]
          resolved[label]={'pointer':ptr,'value':node}
         except (KeyError,TypeError):resolved[label]={'pointer':ptr,'not_exposed':True}
       if t.get('result_fixture_branch') in ['PROTECTION_START','PROTECTION_STOP']:
        resolved['same_record_match']=resolved.get('state',{}).get('value')==fixture.get('state') and resolved.get('version',{}).get('value')==fixture.get('version')
        if not resolved['same_record_match']:case['status']='FAIL'
       if sid=='ST-229':
        resolved['same_record_match']=resolved.get('state',{}).get('value')==fixture.get('state') and resolved.get('version',{}).get('value')==fixture.get('version')
        if not resolved['same_record_match']:case['status']='FAIL'
       case['resolved_result_target']=resolved
      if inst is not None and phase=='request':
       sid=t['transition_id'];inp=inst.get('input',{})
       if sid=='ST-196':inst['input']={'target_kind':'INVITATION','invitation_id':'inv1','reason':'issuer_revocation'}
       if sid=='ST-025':inst['input']={'target_kind':'CAPABILITY','capability_grant_id':'grant1','reason':'scope_revocation'}
       if t.get('result_fixture_branch') in ['PROTECTION_START','PROTECTION_STOP']:
        branch=next(b for b in doc['properties']['input']['oneOf'] if b['properties']['intent'].get('const')==t['result_fixture_branch'])
        inst['input']=value(branch,phase_base)
       if 'expected_version' in inst:inst['expected_version']=1
      if inst is None:case['linked_public_schema_checks'][phase]={'status':'BLOCKED','reason':'no exact public fixture'}
      else:
       errs=[err.message for err in Draft202012Validator(doc,registry=registry,format_checker=format_checker).iter_errors(inst)]
       case['linked_public_schema_checks'][phase]={'status':'FAIL' if errs else 'PASS','schema':phase_ref,'fixture':inst,'errors':errs}
     if any(z['status']=='FAIL' for z in case['linked_public_schema_checks'].values()):case['status']='FAIL'
     elif any(z['status']=='BLOCKED' for z in case['linked_public_schema_checks'].values()):case['status']='BLOCKED'
     case['result_state_mapping']=t.get('result_projection','')
    cases.append(case)
   except Exception as exc:cases.append({'transition_id':t['transition_id'],'entity':entity,'target_state':target,'status':'BLOCKED','reason':str(exc)})
# Full terminal proofs retain the exact historical binding arm after expiry/revoke.
terminal_history=[]
for case in list(cases):
 if case.get('entity')!='step_up_proof' or case.get('target_state') not in ['EXPIRED','REVOKED']:continue
 for kind in ['LOCAL_MUTATION','EXTERNAL_OPERATION']:
  variant=copy.deepcopy(case);record=variant['fixture'];record.update(binding_kind=kind,mutation_receipt_id='receipt_bound1' if kind=='LOCAL_MUTATION' else None,operation_id='op_bound1' if kind=='EXTERNAL_OPERATION' else None,bound_at='2026-11-28T19:59:00Z')
  schema_path=schema_root/'step_up_proof.entity.schema.json';proof_schema,base=get(schema_path.as_uri());proof_schema=copy.deepcopy(proof_schema);proof_schema['$id']=schema_path.as_uri()
  errs=[e.message for e in Draft202012Validator(proof_schema,registry=registry,format_checker=format_checker).iter_errors(record)]
  variant['binding_history_variant']=kind;variant['status']='FAIL' if errs else variant['status'];variant['terminal_history_errors']=errs;cases.append(variant)
  mixed=copy.deepcopy(record);mixed['operation_id']='op_wrong';mixed['mutation_receipt_id']='receipt_wrong'
  terminal_history.append({'transition_id':case['transition_id'],'state':case['target_state'],'binding_kind':kind,'bound_at_retained':record['bound_at'],'single_arm_valid':not errs,'mixed_arms_rejected':not Draft202012Validator(proof_schema,registry=registry,format_checker=format_checker).is_valid(mixed),'erasure_after_bound':'SEMANTIC_DENY prior binding_kind/id/bound_at immutable even if an UNBOUND standalone row shape exists'})

# Invited-first-factor enrollment is a distinct admission arm, not a bootstrap alias.
for original in list(cases):
 if original.get('entity')!='factor_enrollment':continue
 variant=copy.deepcopy(original);record=variant['fixture'];record.update(permit_id=None,recovery_authorization_id=None,authorizing_proof_id=None,invited_permit_id='invited_permit1',admission_kind='INVITED_FIRST_FACTOR');schema_path=schema_root/'factor_enrollment.entity.schema.json';es,base=get(schema_path.as_uri());es=copy.deepcopy(es);es['$id']=schema_path.as_uri()
 errs=[e.message for e in Draft202012Validator(es,registry=registry,format_checker=format_checker).iter_errors(record)];variant['admission_variant']='INVITED_FIRST_FACTOR';variant['status']='FAIL' if errs else variant['status'];variant['errors']=errs
 if variant['transition_id']=='ST-077':
  src=next(v for v in auth02_vectors['vectors'] if v['case']=='invited enrollment branch');inst=copy.deepcopy(src['value']);op=ops['CR-14.assurance.factor.enrollment.begin.v1'];doc,base=get((root/op['request_schema'].split('#')[0]).as_uri());schema=doc['$defs']['request'];errs=[e.message for e in Draft202012Validator(schema,registry=registry,format_checker=format_checker).iter_errors(inst)];variant['linked_public_schema_checks']['request']={'status':'FAIL' if errs else 'PASS','schema':op['request_schema'],'fixture':inst,'errors':errs}
  if errs:variant['status']='FAIL'
 cases.append(variant)

# Independent entity baseline coverage even for immutable/non-machine records.
entity_cases=[]
for path in sorted(schema_root.glob('*.entity.schema.json')):
 entity=path.name.removesuffix('.entity.schema.json')
 try:
  schema,base=get(path.as_uri());schema=copy.deepcopy(schema);schema['$id']=path.as_uri();sample=value(schema,base);state=sample.get('state','CURRENT');sample=specialize(sample,schema,entity,state);errors=[e.message for e in Draft202012Validator(schema,registry=registry,format_checker=format_checker).iter_errors(sample)];entity_cases.append({'entity':entity,'status':'FAIL' if errors else 'PASS','fixture':sample,'errors':errors})
 except Exception as exc:entity_cases.append({'entity':entity,'status':'BLOCKED','reason':str(exc)})
automation_scope_checks=[]
auto_case=next(c for c in entity_cases if c['entity']=='automation_window');auto_schema_path=schema_root/'automation_window.entity.schema.json';auto_schema,base=get(auto_schema_path.as_uri());auto_schema=copy.deepcopy(auto_schema);auto_schema['$id']=auto_schema_path.as_uri()
for kind,expected in [('RESOURCE',True),('TENANT',True),('GLOBAL_OWNER',False)]:
 record=copy.deepcopy(auto_case['fixture']);record['scope_kind']=kind;record['scope_id']=record['tenant_id'] if kind=='TENANT' else 'resource1';actual=Draft202012Validator(auto_schema,registry=registry,format_checker=format_checker).is_valid(record);automation_scope_checks.append({'scope_kind':kind,'fixture':record,'expected_valid':expected,'actual_valid':actual})

entity_negative_checks=[]
for case in entity_cases:
 if 'fixture' not in case:continue
 path=schema_root/(case['entity']+'.entity.schema.json');schema,base=get(path.as_uri());schema=copy.deepcopy(schema);schema['$id']=path.as_uri();validator=Draft202012Validator(schema,registry=registry,format_checker=format_checker)
 bad=copy.deepcopy(case['fixture']);bad['undeclared_field']='denied';entity_negative_checks.append({'entity':case['entity'],'case':'closed full record rejects undeclared field','rejected':not validator.is_valid(bad)})
 if 'created_at' in case['fixture']:
  bad=copy.deepcopy(case['fixture']);bad['created_at']='2026-02-30T20:00:00Z';entity_negative_checks.append({'entity':case['entity'],'case':'full record rejects impossible UTC date','rejected':not validator.is_valid(bad)})
custody_event_negative_checks=[]
for case in cases:
 if case.get('entity') not in ['custody_intake','sealed_credential','custody_receipt'] or 'full_event_check' not in case:continue
 event=events[next(t['event_id'] for t in transitions if t['transition_id']==case['transition_id'])];bad=copy.deepcopy(case['full_event_check']['fixture']);bad['payload']['token']='forbidden synthetic field';custody_event_negative_checks.append({'transition_id':case['transition_id'],'case':'closed custody event rejects secret field','rejected':not Draft202012Validator(event['schema'],registry=registry,format_checker=format_checker).is_valid(bad)})

output={'checked_at_utc':datetime.now(timezone.utc).isoformat().replace('+00:00','Z'),'scope':'COMPLETE_DOCUMENT_SCHEMA_RECORDS_NOT_RUNTIME','resolver':'local referencing.Registry; network forbidden','format_checker':'jsonschema.FormatChecker','transition_count':len(transitions),'alias_count':len(alias_rows),'aliases':alias_rows,'transition_cases':cases,'entity_cases':entity_cases,'terminal_binding_history_checks':terminal_history,'entity_negative_checks':entity_negative_checks,'custody_event_negative_checks':custody_event_negative_checks,'automation_scope_checks':automation_scope_checks,'summary':{'transition_PASS':sum(x['status']=='PASS' for x in cases),'transition_FAIL':sum(x['status']=='FAIL' for x in cases),'transition_BLOCKED':sum(x['status']=='BLOCKED' for x in cases),'entity_PASS':sum(x['status']=='PASS' for x in entity_cases),'entity_FAIL':sum(x['status']=='FAIL' for x in entity_cases),'entity_BLOCKED':sum(x['status']=='BLOCKED' for x in entity_cases)}}
(root/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json').write_text(json.dumps(output,indent=2)+'\n');print(output['summary'])
raise SystemExit(1 if any(not x['rejected'] for x in entity_negative_checks+custody_event_negative_checks) or any(x['status']!='PASS' for x in cases+entity_cases) or any(x['expected_valid']!=x['actual_valid'] for x in automation_scope_checks) else 0)
