"""Construct source-pinned documentary X branch controls; no product logic is executed."""
import argparse,copy,csv,datetime,hashlib,json
from pathlib import Path
from synthetic_webauthn_vectors import make as webauthn_make,b64
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--manifest',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--report',type=Path,required=True);a=p.parse_args();root=a.root
ops={o['id']:o for o in json.loads((root/'COMMAND_CATALOG.json').read_text())['operations']};trans=list(csv.DictReader((root/'STATE_TRANSITIONS.csv').open()));bindings={r['machine']:r['entity'] for r in csv.DictReader((root/'STATE_SCHEMA_BINDINGS.csv').open())};full=json.loads((root/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json').read_text());bases={r['entity']:r['fixture']for r in full['entity_cases']if 'fixture'in r};state_rows=[r for r in full['transition_cases']if 'fixture'in r];resources=[]
for path in (root/'schemas').glob('*.json'):
 s=json.loads(path.read_text());r=Resource.from_contents(s,default_specification=DRAFT202012)
 for n in [path.name,'schemas/'+path.name,s.get('$id',path.name)]:resources.append((n,r))
resources.extend((n,Resource.from_contents(json.loads((root/'EVENT_CATALOG.json').read_text()),default_specification=DRAFT202012))for n in ['EVENT_CATALOG.json','../EVENT_CATALOG.json']);registry=Registry().with_resources(resources);checker=FormatChecker();diagnostics=[];counter=0
branch_seeds=json.loads((root/'evidence/streams/stream-3/R1_BRANCH_VECTORS.json').read_text())['vectors']
plans={
'X-01':[('bootstrap',['CR-02.bootstrap.session.establish.v1','CR-01.project.create.v1','CR-14.bootstrap.admit.v1','CR-14.assurance.factor.enrollment.begin.v1','CR-14.assurance.factor.enroll.v1','CR-14.assurance.evaluate.v1','CR-14.assurance.establish.v1','CR-01.binding.activate.v1@FIRST_OWNER','CR-01.project.read.v1']),('guided_BYOB_custody_gap',['GAP:S4 6d2d6ad BYOB_CUSTODY supplies selected adapter/schema/storage protocol, but AD-BYOB-CUSTODY-1 canonical S3 descriptor/Registry/coordinator/three-record registration remains explicitly pending; component receipt prestate is not a closed owner intake route']),('conditional_existing_custody_receipt_component',['CR-01.binding.stage.v1','CR-01.binding.activate.v1','CR-01.binding.read.v1','CR-01.binding.rotate.v1','CR-01.binding.read.v1'])],
'X-02':[('zero_factor_invited_admin',['CR-12.capability.invite.v1','CR-14.bootstrap.admit.v1@INVITED_TEAM','CR-14.assurance.factor.enrollment.begin.v1@INVITED_ENROLL','CR-14.assurance.factor.enroll.v1','CR-14.assurance.evaluate.v1','CR-14.assurance.establish.v1','CR-12.capability.accept.v1']),('zero_factor_owner_transfer_recipient',['CR-12.owner.transfer.v1','CR-14.bootstrap.admit.v1@INVITED_TRANSFER','CR-14.assurance.factor.enrollment.begin.v1@INVITED_ENROLL','CR-14.assurance.factor.enroll.v1','CR-14.assurance.evaluate.v1','CR-14.assurance.establish.v1','CR-12.owner.transfer.accept.v1']),('existing_factor_team_and_owner',['CR-14.assurance.evaluate.v1','CR-14.assurance.establish.v1','CR-12.capability.invite.v1','CR-12.capability.accept.v1','CR-12.owner.transfer.v1','CR-12.owner.transfer.accept.v1'])],
'X-03':[('entry_request',['CR-02.session.establish.v1','CR-03.home.read.v1','CR-04.onboarding.start.v1','CR-04.form.read.v1','CR-05.source.submit.v1','CR-06.access.request.v1','CR-07.request.decide.v1','CR-10.operation.read.v1','CR-03.home.read.v1'])],
'X-04':[('entry_no_access_grant',['CR-02.session.establish.v1','CR-03.home.read.v1','CR-04.onboarding.start.v1','CR-04.form.read.v1','CR-05.source.submit.v1','CR-03.home.read.v1'])],
'X-05':[('grant_create_then_expire',['CR-06.access.request.v1','CR-07.request.decide.v1','CR-08.grant.grant.v1','CR-10.operation.read.v1','CR-08.grant.expire.v1','CR-03.spaces.list.v1']),('expire_independent_granted_snapshot',['CR-08.grant.expire.v1','CR-03.spaces.list.v1']),('revoke_independent_granted_snapshot',['CR-08.grant.revoke.v1','CR-03.spaces.list.v1'])],
'X-06':[('revoke_then_cancel_unsent',['CR-07.request.decide.v1','CR-12.capability.revoke.v1','CR-10.operation.cancel.v1','CR-10.operation.read.v1']),('unknown_remains_unknown_without_readback',['CR-10.operation.reconcile.v1','CR-10.operation.read.v1'])],
'X-07':[('correct_then_delete',['CR-04.form.draft.save.v1','CR-04.form.publish.v1','CR-05.source.submit.v1','CR-13.submission.correct.v1','CR-13.correction.read.v1','CR-13.submission.delete.v1','CR-05.analytics.read.v1'])],
'X-08':[('profile_lifecycle',['CR-15.profile.create.v1','CR-16.handle.availability.v1','CR-16.handle.claim.v1','CR-15.profile.update.v1','CR-15.profile.publish.v1','CR-15.profile.unpublish.v1','CR-16.handle.release.v1','CR-15.profile.delete.v1','CR-10.operation.read.v1'])],
'X-09':[('local_publish_no_match',['CR-09.rule.draft.save.v1','CR-09.rule.preview.v1','CR-14.assurance.evaluate.v1','CR-14.assurance.establish.v1','CR-09.rule.publish.v1','CR-18.rule.evaluate.v1','CR-09.rule.disable.v1','ERROR:CR-18.rule.evaluate.v1:RULE_DISABLED']),('E1_insufficient_compute',['GAP:E1 zero available computation requires STOPPED zero CPU no new reservation; public EvaluationCommit.reservation_id cannot represent no-reservation outcome']),('E1_precharge_assignment',['GAP:IP evaluation-reservation.compute_debited uses measured/min remaining while CE-R1-EVAL-01 requires durable10000 upper hold before interpreter']),('protection_route_gap',['GAP:No canonical public protection start/read/stop route or verified newcomer producer input path'])],
'X-10':[('help_ticket',['CR-11.ticket.create.v1','CR-11.ticket.assign.v1','CR-11.ticket.start_review.v1','CR-11.ticket.reply.v1','CR-11.ticket.resolve.v1','CR-11.ticket.close.v1']),('appeal_independent',['CR-11.ticket.create.v1','CR-11.appeal.review.v1']),('op_independent_jit_approval',['CR-14.assurance.jit.request.v1','CR-14.assurance.jit.decide.v1','CR-10.diagnostics.read.v1','CR-14.assurance.jit.close.v1'])],
'X-11':[('revocation_before_restore',['CR-15.profile.delete.v1','CR-08.grant.revoke.v1','CR-01.binding.rotate.v1','CR-09.rule.disable.v1','GAP:Restore is internal orchestration; current sealed per-store manifest ACK/quorum and journal checks required before reopening']),('correction_barriers',['CR-13.submission.correct.v1','CR-13.correction.read.v1','GAP:SOURCE PROJECTION JOBS CACHE RESTORE barriers must match exact scope/revision/generation; no aggregate-only completion'])],
'X-12':[('migration_activate',['CR-06.migration.plan.v1@PREVIEW','CR-06.migration.plan.v1@COMMIT','CR-06.migration.read.v1@ACTIVATE','CR-06.migration.start.v1@ACTIVATE','CR-06.migration.read.v1','CR-06.migration.pause.v1','CR-06.migration.read.v1@RESUME','CR-06.migration.resume.v1','GAP:Member admission and terminal checkpoint transactions must complete before finish; no early invented cohort completion']),('finish_after_complete_independent_snapshot',['CR-06.migration.finish.v1','CR-06.migration.read.v1']),('migration_cancel_independent',['CR-06.migration.cancel.v1','CR-06.migration.read.v1'])]}
primary={'CR-01.project':'tenant','CR-01.binding':'bot_binding','CR-02':'session','CR-04.form':'form_version','CR-04.onboarding':'onboarding_submission','CR-05.source':'onboarding_submission','CR-06.access':'access_request','CR-07.request':'access_request','CR-08.grant':'access_grant','CR-09.rule':'rule_version','CR-10.operation':'operation','CR-10.diagnostics':'operation','CR-11.ticket':'ticket','CR-11.appeal':'ticket','CR-12.capability':'team_invitation','CR-12.owner':'owner_transfer','CR-13.submission':'onboarding_submission','CR-13.correction':'correction_job','CR-14.assurance.evaluate':'auth_challenge','CR-14.assurance.establish':'step_up_proof','CR-14.assurance.factor.enrollment.begin':'factor_enrollment','CR-14.assurance.factor.enroll':'factor_registration','CR-14.bootstrap':'bootstrap_permit','CR-14.assurance.jit':'jit_grant','CR-15.profile':'profile','CR-16.handle':'handle_reservation','CR-18':'rule_evaluation','CR-06.migration':'migration_plan'}
id_entity={'tenant_id':'tenant','project_id':'tenant','binding_id':'bot_binding','submission_id':'onboarding_submission','form_id':'form_version','form_version_id':'form_version','request_id':'access_request','grant_id':'access_grant','rule_id':'rule_version','operation_id':'operation','ticket_id':'ticket','profile_id':'profile','reservation_id':'handle_reservation','challenge_id':'auth_challenge','challenge_ref':'auth_challenge','enrollment_id':'factor_enrollment','verified_enrollment_id':'factor_enrollment','bootstrap_permit_id':'bootstrap_permit','invited_permit_id':'invited_factor_permit','permit_id':'bootstrap_permit','session_id':'session','factor_id':'factor_registration','campaign_id':'migration_plan','migration_id':'migration_plan','jit_id':'jit_grant','case_id':'operator_case','operator_case_id':'operator_case','intent_id':'intent','transfer_id':'owner_transfer','correction_id':'correction_job','invitation_id':'team_invitation','proof_id':'step_up_proof','evaluation_id':'rule_evaluation'}
def entity_for(op):return next((v for k,v in sorted(primary.items(),key=lambda x:-len(x[0])) if op.startswith(k)),None)
def timestamp(i):return (datetime.datetime(2026,11,28,20,1,tzinfo=datetime.timezone.utc)+datetime.timedelta(seconds=i*3)).isoformat().replace('+00:00','Z')
def validate(label,ref,obj,expected=True):
 global counter
 counter+=1
 try:
  resolved=registry.resolver().lookup(ref);errors=list(Draft202012Validator(resolved.contents,registry=registry,format_checker=checker).iter_errors(obj))
  if bool(errors)==expected:diagnostics.append({'label':label,'schema':ref,'errors':[{'instance':list(e.absolute_path),'schema':list(e.absolute_schema_path),'message':e.message}for e in errors]})
 except Exception as e:diagnostics.append({'label':label,'schema':ref,'resolution_error':str(e)})
def branch_graph(x,b,sequence):
 prefix=x.replace('-','')+'_'+b;ids={e:prefix+'_'+e for e in bases};ids.update(resource=prefix+'_resource',community=prefix+'_community',subject=prefix+'_subject',audience=prefix+'_bot');records={};nodes=[];states={};versions={};proof_records=[];preview_tokens={};ceremony={}
 def sid(entity):return ids.setdefault(entity,prefix+'_'+entity)
 def link(value,key='',entity=None):
  if isinstance(value,dict):return {k:link(v,k,entity)for k,v in value.items()}
  if isinstance(value,list):return [link(v,key,entity)for v in value]
  if isinstance(value,str):
   if key=='id':return sid(entity) if entity else value
   if key in id_entity:return sid(id_entity[key])
   if key in ['subject_id','actor_id','owner_ref','owner_identity_id','operator_identity_id','global_owner_id']:return sid('subject')
   if key in ['tenantId','resourceId','ruleId']:return sid({'tenantId':'tenant','resourceId':'resource','ruleId':'rule_version'}[key])
   if key in ['recipient_selector','target_subject_id']:return sid('recipient_subject')
   if key in ['resource_id','community_id']:return sid(key.removesuffix('_id'))
   if key in ['audience','audience_bot_id','bot_id','bootstrap_audience'] and value not in ['PRIVATE','EXPLICIT_CONTEXT']:return sid('audience')
   if key in ['handle','candidate','normalized_handle']:return 'fixture_handle'
   if key.endswith('_at') or key in ['deadline','deadline_at','expires_at','valid_until']:
    return '2026-11-28T20:15:00Z' if key in ['expires_at','valid_until','deadline','deadline_at'] else timestamp(0)
   if value.startswith(('demo_','fixture_')):return prefix+'_'+key
  return value
 def full_record(entity,state=None):
  selected=next((r['fixture']for r in state_rows if r['entity']==entity and r.get('target_state')==state),bases.get(entity))
  record=link(copy.deepcopy(selected),entity=entity) if selected is not None else None
  if entity=='form_version' and record is not None:
   record['schema']['choices']=[{'choice_id':sid('choice_initial'),'label':'Synthetic source','kind':'KNOWN'},{'choice_id':sid('choice_corrected'),'label':'Synthetic corrected source','kind':'KNOWN'}]
  if entity=='profile' and record is not None:record['fields']={}
  return record
 for i,item in enumerate(sequence,1):
  nid=prefix+'_step'+str(i)
  if item.startswith('GAP:'):
   gap={'node_id':nid,'kind':'GAP','reason':item[4:],'outcome':'NO_DOCUMENTED_SUCCESS_EDGE','runtime':'NOT_RUN'}
   if b=='E1_insufficient_compute':
    root_record=full_record('causal_root','OPEN');root_record.update(max_compute_units=100000,reserved_compute_units=100000,depth_limit=4,intent_limit=8,intents_reserved=0,max_events=32,reserved_events=0)
    evaluation=full_record('rule_evaluation','STOPPED');evaluation.update(id=sid('rule_evaluation'),root_id=root_record['id'],event_id=sid('input_event'),cost_units=0,mode='EXECUTE',reservation_id=None,commit_id=None,plan_id=None,plan=None)
    commit=full_record('evaluation_commit');commit.update(evaluation_id=evaluation['id'],reservation_id=None,status='STOPPED',actual_units=0,committed_intents=0,plan_id=None)
    held=[]
    for held_index in range(10):
     hold=full_record('evaluation_reservation','RESERVED');hold.update(id=prefix+'_old_hold_'+str(held_index),evaluation_id=prefix+'_old_eval_'+str(held_index),root_id=root_record['id'],compute_upper_bound=10000,compute_debited=10000,compute_units=10000,action_units=0,event_units=0);held.append(hold);validate(nid+':existing-hold:'+str(held_index),'schemas/evaluation_reservation.entity.schema.json',hold)
    gap.update(prestate={'causal_root':root_record,'other_active_holds':held},expected={'evaluation':evaluation,'new_reservation':None,'interpreter_units':0,'new_compute_charge':0,'new_plan':None,'new_outbox':[]},required_public_projection_candidate={'evaluation_commit':commit,'schema_expected_valid':False,'blocking_pointer':'schemas/evaluation_commit.entity.schema.json#/properties/reservation_id'},concurrent_replay={'race':'two same-key E1 requests observe no available compute','expected':'one terminal stopped receipt per key/digest; no CPU/new reservation/charge; stale worker cannot commit plan'},source_gap='ST206 can store STOPPED evaluation with reservation_id/commit_id null, but ST040 terminal public mapping requires EvaluationCommit with mandatory nonnull reservation_id. No fake hold/foreign FK inserted.')
    validate(nid+':root','schemas/causal_root.entity.schema.json',root_record);validate(nid+':stopped-evaluation','schemas/rule_evaluation.entity.schema.json',evaluation);validate(nid+':unrepresentable-commit','schemas/evaluation_commit.entity.schema.json',commit,False)
   nodes.append(gap);break
  expected_error=None
  if item.startswith('ERROR:'):_,item,expected_error=item.split(':')
  operation_id,_,variant=item.partition('@')
  if operation_id not in ops:nodes.append({'node_id':nid,'kind':'GAP','reason':'Exact canonical operation absent: '+operation_id});break
  op=ops[operation_id];entity='tenant'if variant=='FIRST_OWNER'else 'invited_factor_permit'if variant in ['INVITED_TEAM','INVITED_TRANSFER']else entity_for(operation_id);q=link(copy.deepcopy(op['examples']['valid_request']),entity=entity);r=link(copy.deepcopy(op['examples']['valid_result']),entity=entity);q['request_id']=nid+'_request';r['request_id']=q['request_id'];r['correlation_id']=nid+'_correlation'
  if variant and operation_id!='CR-06.migration.read.v1':
   seed=next((row for row in branch_seeds if row['operation_id']==operation_id and row.get('branch')==variant and row.get('case')=='complete branch' and row.get('expected_schema_valid')),None)
   if variant in ['INVITED_TEAM','INVITED_TRANSFER']:
    auth_vectors=json.loads((root/'evidence/streams/stream-3/R1_AUTH02_VECTORS.json').read_text())['vectors'];source_kind='TEAM_INVITATION'if variant=='INVITED_TEAM'else 'OWNER_TRANSFER'
    source_row=next(v for v in auth_vectors if v.get('type')=='request'and v['expected_schema_valid']and v.get('value',{}).get('input',{}).get('source',{}).get('kind')==source_kind);seed={'request':source_row['value']}
    result_row=next(v['value']for v in auth_vectors if v.get('type')=='result'and v['expected_schema_valid']and v.get('value',{}).get('result',{}).get('source_kind')==source_kind);r=link(copy.deepcopy(result_row),entity=entity)
   if variant=='INVITED_ENROLL':
    source_request=copy.deepcopy(op['examples']['valid_request']);source_request['input']['admission']={'kind':'INVITED_FIRST_FACTOR','invited_permit_id':sid('invited_factor_permit')};seed={'request':source_request}
   if variant=='FIRST_OWNER':
    lifecycle=json.loads((root/'evidence/streams/stream-3/R1_LIFECYCLE_VECTORS.json').read_text())['vectors']
    good=next(v for v in lifecycle if v.get('type')=='request'and v['expected_schema_valid']and v['value'].get('input',{}).get('intent')=='FIRST_OWNER');seed={'request':good['value']}
    result_value=next(v['value']for v in lifecycle if v.get('type')=='result'and v['expected_schema_valid']and v['value'].get('result',{}).get('intent')=='FIRST_OWNER');r=link(copy.deepcopy(result_value),entity=entity)
   if seed:q=link(copy.deepcopy(seed['request']),entity=entity);q['request_id']=nid+'_request';r['request_id']=q['request_id']
   else:nodes.append({'node_id':nid,'kind':'GAP','reason':'No exact published branch seed '+operation_id+' '+variant});break
  related=[t for t in trans if t['action']==operation_id and bindings.get(t['machine'])==entity]
  transition=related[0]if related else None
  classification=op.get('postcondition',{}).get('version_class','UNKNOWN');create=classification=='CREATE_OR_ISSUE' or q.get('input',{}).get('write_mode')=='CREATE' or (operation_id=='CR-08.grant.grant.v1'and 'Creates a new AccessGrant GRANTED version1'in op['semantics']);mutates='idempotency_key'in q
  if entity not in records and entity in bases and not create:
   required_states=transition['from_state'].split('|')if transition else []
   initial_state=next((s for s in required_states if s not in ['ABSENT','ABSENT_RECORD','CURRENT','NONE']),None)
   if b=='unknown_remains_unknown_without_readback' and entity=='operation':initial_state='UNKNOWN'
   records[entity]=full_record(entity,initial_state);versions[entity]=records[entity].get('version',1);states[entity]=records[entity].get('state')
  if b=='finish_after_complete_independent_snapshot' and entity=='migration_plan'and entity in records:
   records[entity].update(notice_at='2026-11-14T20:00:00Z',grace_until='2026-11-28T20:00:00Z',created_at='2026-11-14T19:50:00Z',known_count=1)
  before=copy.deepcopy(records.get(entity));version=versions.get(entity,1)
  if 'expected_version'in q:q['expected_version']=version
  if 'idempotency_key'in q:q['idempotency_key']=nid+'_idem'
  actor=sid('subject')
  invited_branch=b in ['zero_factor_invited_admin','zero_factor_owner_transfer_recipient']
  if invited_branch and i>1:actor=sid('recipient_subject')

  if operation_id=='CR-14.assurance.jit.decide.v1':actor=sid('independent_jit_reviewer')
  if operation_id in ['CR-12.capability.accept.v1','CR-12.owner.transfer.accept.v1']:actor=sid('recipient_subject')
  protected=op['assurance'] in ['STEP_UP','STEP_UP_AND_APPLICABLE_APPROVAL'] or (operation_id=='CR-06.migration.plan.v1'and variant=='COMMIT')
  if protected:q.setdefault('security_references',{})
  if invited_branch and operation_id in ['CR-12.capability.accept.v1','CR-12.owner.transfer.accept.v1']:q.setdefault('security_references',{})
  if 'security_references'in q:
   q['security_references']['proof_id']=nid+'_proof';proof=full_record('step_up_proof','ACTIVE');proof.update(id=nid+'_proof',subject_id=actor,actor_id=actor,session_id=sid('session')if actor==sid('subject')else prefix+'_recipient_session'if actor==sid('recipient_subject')else prefix+'_reviewer_session',target_command=operation_id,target_version=version,issued_at=timestamp(i),expires_at='2026-11-28T20:15:00Z',intent_id=nid+'_intent',intent_digest=hashlib.sha256(json.dumps(q,sort_keys=True,separators=(',',':')).encode()).hexdigest());proof['scope']={**q['scope'],'action_id':op['capability']};proof['target_scope']={**q['scope'],**({'owner_subject_id':actor}if q['scope']['kind']=='GLOBAL_OWNER'else {})};proof['scope'].update({'owner_subject_id':actor}if q['scope']['kind']=='GLOBAL_OWNER'else {});proof['binding_epoch']=records.get('bot_binding',{}).get('credential_epoch',1)
   if 'proof_id'in q.get('input',{}):q['input']['proof_id']=proof['id']
   proof_records=[proof]
   if op['assurance']=='STEP_UP_AND_APPLICABLE_APPROVAL':
    approval=full_record('approval','APPROVED');approval.update(id=nid+'_approval',intent_id=nid+'_intent',approver_subject_id=sid('independent_approver'),expires_at='2026-11-28T20:16:00Z');proof_records.append(approval);q['security_references']['approval_ids']=[approval['id']]
    if 'approval_id'in q.get('input',{}):q['input']['approval_id']=approval['id']
  else:proof_records=[]
  if operation_id=='CR-10.diagnostics.read.v1':
   q.setdefault('security_references',{})['jit_id']=sid('jit_grant')
   if 'jit_grant'in records:proof_records.append(copy.deepcopy(records['jit_grant']))

  # Exact established challenge is the reference returned by evaluate; no fresh unrelated selector.
  if variant in ['INVITED_TEAM','INVITED_TRANSFER']:
   parent_entity='team_invitation'if variant=='INVITED_TEAM'else 'owner_transfer';q['input']['source'].update(parent_id=sid(parent_entity),parent_version=versions[parent_entity],issuer_epoch=1)
  if operation_id=='CR-14.assurance.factor.enrollment.begin.v1':
   creation_challenge=b64(hashlib.sha256((prefix+':registration').encode()).digest());ceremony['creation_challenge']=creation_challenge
   options=r['result']['public_key_creation_options'];options.update(challenge=creation_challenge);options['rp'].update(id='fixture.invalid',name='Synthetic fixture RP');options['user'].update(id=b64(actor.encode()),name='fixture_subject',displayName='Synthetic fixture owner')
   r['result']['challenge_ref']=nid+'_registration_challenge'
  if operation_id=='CR-14.assurance.factor.enroll.v1':
   raw,ceremony_context=webauthn_make(prefix,ceremony['creation_challenge']);q['input']={'enrollment_id':sid('factor_enrollment'),'authenticator_response':raw};r['result']['reference_id']=sid('factor_registration');ceremony['registration_context']=ceremony_context
  if operation_id=='CR-14.assurance.evaluate.v1':
   ids['auth_challenge']=nid+'_assertion_challenge';r['result']['reference_id']=sid('auth_challenge');assertion_challenge=b64(hashlib.sha256((prefix+':assertion').encode()).digest());ceremony['assertion_challenge']=assertion_challenge;r['result']['public_key_request_options'].update(challenge=assertion_challenge,rpId='fixture.invalid')

  if operation_id=='CR-14.assurance.establish.v1':
   raw,ceremony_context=webauthn_make(prefix,ceremony['assertion_challenge'],assertion=True);q['input']={'challenge_id':sid('auth_challenge'),'authenticator_response':raw};r['result']['reference_id']=prefix+'_step'+str(i+1)+'_proof';ids['step_up_proof']=r['result']['reference_id'];ceremony['assertion_context']=ceremony_context

  if operation_id.startswith('CR-14.assurance.jit.') and 'reference_id'in r['result']:r['result']['reference_id']=sid('jit_grant')
  if operation_id=='CR-12.capability.invite.v1':q['input']['capability']='ticket.assign'
  if operation_id=='CR-11.ticket.create.v1' and b=='appeal_independent':q['input'].update(kind='APPEAL',restriction_id=sid('restriction'))
  if operation_id=='CR-18.rule.evaluate.v1':q['input'].update(rule_id=sid('rule_version'),rule_version=versions.get('rule_version',3),event_id=sid('input_event'),causal_root_id=sid('causal_root'));r['result'].update(state='NO_MATCH',planned_action_count=0)
  if operation_id in ['CR-05.source.submit.v1','CR-13.submission.correct.v1']:
   q['input']['answer']['choice_id']=sid('choice_corrected'if 'correct'in operation_id else 'choice_initial')
   if 'form_version'in q['input']:q['input']['form_version']=versions.get('form_version',1)
  if operation_id=='CR-04.form.read.v1':r['result']['choices']=[{'choice_id':sid('choice_initial'),'label':'Synthetic source','kind':'KNOWN'},{'choice_id':sid('choice_corrected'),'label':'Synthetic corrected source','kind':'KNOWN'}]
  if operation_id=='CR-05.analytics.read.v1':q['input'].update(from_utc='2026-11-27T20:00:00Z',to_utc='2026-11-28T20:00:00Z') if 'from_utc'in q['input'] else q['input'].update(from_at='2026-11-27T20:00:00Z',to_at='2026-11-28T20:00:00Z') if 'from_at'in q['input'] else None
  if operation_id=='CR-09.rule.preview.v1':q['input']['rule_version']=version;r['result']['version']=version
  if operation_id=='CR-09.rule.draft.save.v1':q['input']['rule']['limitsVersion']=2
  if operation_id=='CR-06.migration.plan.v1' and variant=='PREVIEW':q['input'].update(notice_at='2026-11-28T20:02:00Z',deadline_at='2026-12-12T20:02:00Z');r['result']['valid_until']='2026-11-28T20:06:00Z'
  if variant=='COMMIT':
   q['input']['preview_token']=sid('preview_token')
   for key in ['notice_at','deadline_at']:
    if key in q['input']:q['input'][key]='2026-11-28T20:02:00Z'if key=='notice_at'else '2026-12-12T20:02:00Z'
   r['result']={'intent':'COMMIT','migration_id':sid('migration_plan'),'version':1,'state':'DRAFT','cohort_snapshot_id':sid('cohort_snapshot'),'known_count':1,'unknown_count':None}
  if operation_id=='CR-06.migration.plan.v1' and variant=='PREVIEW':r['result']['preview_token']=sid('preview_token')
  data=r.get('result',{});target_state=None
  if 'expires_at'in data:
   seconds=120 if operation_id=='CR-14.assurance.establish.v1'else 1800 if 'jit.'in operation_id else 900 if operation_id.startswith('CR-02.')else 300
   data['expires_at']=(datetime.datetime.fromisoformat(timestamp(i).replace('Z','+00:00'))+datetime.timedelta(seconds=seconds)).isoformat().replace('+00:00','Z')
  if proof_records and 'target_command'in proof_records[0]:proof_records[0]['expires_at']=(datetime.datetime.fromisoformat(timestamp(i).replace('Z','+00:00'))+datetime.timedelta(seconds=120)).isoformat().replace('+00:00','Z')
  if not mutates and entity in records:
   if 'version'in data:data['version']=version
   if 'state'in data and states.get(entity) and entity!='correction_job':data['state']=states[entity]
  if operation_id=='CR-14.assurance.factor.enrollment.begin.v1':
   permit=records.get('invited_factor_permit'if invited_branch else 'bootstrap_permit')
   if permit:data['expires_at']=min(data['expires_at'],permit['expires_at'])
   remaining=int((datetime.datetime.fromisoformat(data['expires_at'].replace('Z','+00:00'))-datetime.datetime.fromisoformat(timestamp(i).replace('Z','+00:00'))).total_seconds()*1000);data['public_key_creation_options']['timeout']=300000 # Browser hint; server expiry independently caps admission
  if operation_id=='CR-14.assurance.factor.enroll.v1'and 'factor_enrollment'in records:data['expires_at']=min(data['expires_at'],records['factor_enrollment']['expires_at'])
  if 'operation_id'in data and data['operation_id'] is not None and mutates:data['operation_id']=nid+'_operation'
  if operation_id=='CR-06.migration.read.v1' and variant:
   q['input']['preview_for']=variant
   token=nid+'_preview';preview_tokens[variant]=token
   data['preview']={'intent':variant,'preview_token':token,'valid_until':'2026-11-28T20:06:00Z','plan_version':version,'eligibility_watermark':'a'*64}
  if operation_id in ['CR-06.migration.start.v1','CR-06.migration.resume.v1']:q['input']['preview_token']=preview_tokens.get(variant or 'RESUME','UNPRODUCED_PREVIEW_GAP')


  if transition:
   target_state=states.get(entity) if transition['to_state']=='SAME' else transition['to_state'].split('|')[0]
  if mutates and entity and not expected_error:
   new_version=1 if create and entity not in records else version+1
   if 'version'in data:data['version']=new_version
   after=full_record(entity,target_state)
   if after is not None:
    after['version']=new_version;after['updated_at']=timestamp(i)
    if create and before is None:after['created_at']=timestamp(i)
    if entity=='tenant':
     after['owner_subject_id']=actor
     if 'name'in q.get('input',{}):after['name']=q['input']['name']
     elif before:after['name']=before.get('name',after.get('name'))

    if entity=='factor_enrollment' and 'challenge_ref'in data:
     after['challenge_id']=data['challenge_ref'];after['subject_id']=actor
     if invited_branch:after.update(admission_kind='INVITED_FIRST_FACTOR',invited_permit_id=sid('invited_factor_permit'),permit_id=None,recovery_authorization_id=None,authorizing_proof_id=None)
    if entity=='factor_registration':after['subject_id']=actor
    if entity=='factor_enrollment':after['session_id']=sid('session')if actor==sid('subject')else prefix+'_recipient_session'
    if entity=='team_invitation' and operation_id=='CR-12.capability.invite.v1':after.update(target_subject_id=sid('recipient_subject'),issuer_grant_id=nid+'_delegation_grant',capabilities=[q['input']['capability']])
    if entity=='owner_transfer':after.update(source_owner_id=sid('subject'),source_ownership_epoch=1,target_subject_id=sid('recipient_subject'),intent_id=nid+'_intent',approval_id=next((p['id']for p in proof_records if 'approver_subject_id'in p),nid+'_approval'))

    if entity=='invited_factor_permit':
     source=q['input']['source'];after.update(subject_id=actor,source_kind=source['kind'],source_version=source['parent_version'],issuer_subject_id=sid('subject'),issuer_epoch=source['issuer_epoch'],team_invitation_id=source['parent_id']if source['kind']=='TEAM_INVITATION'else None,owner_transfer_id=source['parent_id']if source['kind']=='OWNER_TRANSFER'else None,enrollment_id=None,consumed_at=None)


    if entity=='profile':
     after['fields']=copy.deepcopy(q['input'].get('fields',before.get('fields',{})if before else {}))
    if entity=='step_up_proof' and operation_id=='CR-14.assurance.establish.v1':after['id']=data.get('reference_id',after['id'])

    if target_state and 'state'in after:after['state']=target_state
    if transition and transition['to_state']=='SAME' and 'state'in data:data['state']=target_state
    if 'expires_at'in data and 'expires_at'in after:after['expires_at']=data['expires_at']
    if entity=='onboarding_submission' and 'answer'in q.get('input',{}):after.update(answers={'source':q['input']['answer'],'rules_accepted':True},submitted_at=timestamp(i))
    if entity=='form_version':after['schema']['form_version']=new_version
    if entity=='migration_plan':
     after.update(notice_at='2026-11-28T20:02:00Z',grace_until='2026-12-12T20:02:00Z',known_count=1,unknown_count=None)

    records[entity]=after;states[entity]=after.get('state');versions[entity]=new_version
  else:after=copy.deepcopy(before)
  if operation_id=='CR-01.binding.read.v1':data.update(binding_state=states.get('bot_binding','ACTIVE'),binding_epoch=records.get('bot_binding',{}).get('credential_epoch',1))
  if operation_id in ['CR-01.binding.stage.v1','CR-01.binding.activate.v1','CR-01.binding.rotate.v1'] and entity=='bot_binding'and entity in records:
   records[entity]['credential_epoch']=1 if operation_id.endswith('stage.v1')else 2 if operation_id.endswith('rotate.v1')else 1;after=copy.deepcopy(records[entity])
  if operation_id=='CR-03.home.read.v1' and 'onboarding_submission'in records:data['onboarding']={'state':states['onboarding_submission'],'submission_id':sid('onboarding_submission')}
  if 'operation_id'in data and data['operation_id'] is not None and mutates and entity!='operation':
   operation_record=full_record('operation','QUEUED');operation_record['id']=data['operation_id'];records['operation']=operation_record;states['operation']='QUEUED';versions['operation']=1;ids['operation']=data['operation_id']
  if entity=='migration_plan' and operation_id=='CR-06.migration.read.v1':
   data.update(notice_at='2026-11-28T20:02:00Z',grace_until='2026-12-12T20:02:00Z',deadline_at='2026-12-12T20:02:00Z',known_count=1,completed_count=0,pending_count=1,failed_count=0,last_committed_ordinal=0)
  if operation_id=='CR-10.operation.read.v1':data.update(operation_id=sid('operation'),state=states.get('operation','QUEUED'))
  if b=='unknown_remains_unknown_without_readback' and operation_id.startswith('CR-10.operation.'):data['state']='UNKNOWN'
  if operation_id=='CR-12.capability.accept.v1':data.update(id=sid('capability_grant'),version=1,invitation_version=version+1)
  elif 'id'in data and entity:data['id']=sid(entity)
  if operation_id=='CR-14.assurance.factor.enroll.v1' and 'factor_enrollment'in records:
   enrollment=copy.deepcopy(records['factor_enrollment']);enrollment.update(state='VERIFIED',subject_id=actor,id=sid('factor_enrollment'),version=2,factor_id=sid('factor_registration'));records['factor_enrollment']=enrollment;versions['factor_enrollment']=2;states['factor_enrollment']='VERIFIED'
  if variant=='FIRST_OWNER':
   data.update(project_id=sid('tenant'),version=after['version'],owner_capability_grant_id=sid('capability_grant'),owner_capability_version=1,owner_capability_state='ACTIVE',session_id=sid('session'),session_version=versions.get('session',1)+1,session_state='ACTIVE',mutation_receipt_id=nid+'_receipt')

  if 'enrollment_version'in data:data['enrollment_version']=2
  intent_document={'command':operation_id,'scope':q['scope'],'input':{k:v for k,v in q.get('input',{}).items()if k not in ['proof_id','approval_id','jit_id']},'expected_version':q.get('expected_version'),'actor_id':actor,'audience':sid('audience'),'session_epoch':records.get('session',{}).get('session_epoch',1),'binding_epoch':before.get('credential_epoch',1)if entity=='bot_binding'and before else records.get('bot_binding',{}).get('credential_epoch',1)}
  intent_digest=hashlib.sha256(json.dumps(intent_document,sort_keys=True,separators=(',',':')).encode()).hexdigest()
  for record in proof_records:
   if 'target_command'in record:record['intent_digest']=intent_digest
  if expected_error:
   error=copy.deepcopy(op['examples']['valid_error']);error['code']=expected_error;validate(nid+':error',op['error_schema'],error)
  else:validate(nid+':result',op['result_schema'],r);error=None
  validate(nid+':request',op['request_schema'],q)
  for phase,record in [('before',before),('after',after)]:
   if record is not None and entity in bases:validate(nid+':'+phase,'schemas/'+entity+'.entity.schema.json',record)
  for security_record in proof_records:
   security_entity='step_up_proof'if 'target_command'in security_record else 'jit_grant'if 'operator_case_id'in security_record else 'approval'
   validate(nid+':trusted-'+security_entity,'schemas/'+security_entity+'.entity.schema.json',security_record)
  denial=copy.deepcopy(op['examples']['valid_error']);denial['code']='VERSION_CONFLICT'if 'expected_version'in q else 'NOT_FOUND';denial['correlation_id']=nid+'_negative';validate(nid+':negative-error',op['error_schema'],denial)
  changed=copy.deepcopy(q)
  if 'expected_version'in changed:changed['expected_version']=max(1,version-1)
  node={'node_id':nid,'kind':'EXPECTED_ERROR'if expected_error else 'PUBLIC_COMMAND','at':timestamp(i),'operation_id':operation_id,'branch_variant':variant or None,'schemas':{k:op[k+'_schema']for k in ['request','result','error']},'request':q,'expected_response':None if error else r,'expected_error':error,'primary_entity':entity,'before':before,'after':after,'trusted_security_prestate':proof_records,'trusted_intent_snapshot':{'intent_id':nid+'_intent','document':intent_document,'digest':intent_digest,'status':'DOCUMENTARY_EXPECTED_SERVER_CANONICAL_SNAPSHOT; no untyped storage entity invented'},'authority':{'actor_id':actor,'tenant_id':sid('tenant'),'audience':sid('audience'),'session_epoch':records.get('session',{}).get('session_epoch',1),'binding_epoch':before.get('credential_epoch',1)if entity=='bot_binding'and before else records.get('bot_binding',{}).get('credential_epoch',1),'capability_source':'Authenticated server fixture; client selectors confer no authority','independent_approver':'different_actor_fixture'if 'owner.transfer'in operation_id or 'jit.decide'in operation_id else None},'transaction':op.get('transaction',op.get('atomicity','See owning canonical transaction')),'transition_id':transition['transition_id']if transition else None,'events':[t['event_id']for t in related],'failure_branch':{'request':changed,'interleaving':'Concurrent owner CAS commits version '+str(version+1)+' or scoped authorization revokes before resume','expected_error':denial,'new_local_writes':[],'new_external_effects':0},'crash_replay':{'before_commit':'No owner record/audit/receipt/outbox commit; retry reauthorizes','after_commit_before_response':{'same_request':q,'historical_response':r if not expected_error else None,'condition':'Current scope/privacy/authority still allows receipt disclosure; no second mutation/plan/effect'},'restore':'Apply current privacy/revocation/store-generation barriers first; stale authority never reopens effect or read'},'ui_readmodel':'Display current authorized owning projection; historical command receipt does not assert current membership or Telegram effect','runtime':'NOT_RUN'}
  if operation_id=='CR-06.migration.plan.v1' and variant=='PREVIEW':node['after']=node['before'];node['transaction']='NO_WRITES; no campaign/receipt/proof consumption/job'
  if proof_records and 'target_command'in proof_records[0] and mutates and not expected_error:
   bound=copy.deepcopy(proof_records[0]);bound.update(state='BOUND',version=2,bound_at=timestamp(i))
   receipt=full_record('mutation_receipt');receipt.update(id=nid+'_receipt',actor_id=actor,command_id=operation_id,intent_id=nid+'_intent',payload_digest=intent_digest,aggregate_id=after['id']if after else sid(entity),aggregate_version=after['version']if after else data.get('version',1),committed_at=timestamp(i),created_at=timestamp(i),updated_at=timestamp(i),scope_kind=q['scope']['kind'],tenant_id=q['scope'].get('tenant_id'),global_owner_id=actor if q['scope']['kind']=='GLOBAL_OWNER'else None)
   if data.get('operation_id'):
    bound.update(binding_kind='EXTERNAL_OPERATION',operation_id=data['operation_id'],mutation_receipt_id=None)
   else:bound.update(binding_kind='LOCAL_MUTATION',mutation_receipt_id=receipt['id'],operation_id=None)
   node['committed_security_poststate']={'proof':bound,'mutation_receipt':receipt}
   if data.get('operation_id'):
    operation_record=copy.deepcopy(records['operation']);operation_record.update(id=data['operation_id'],intent_id=nid+'_intent',actor_id=actor,command_id=operation_id,decision_version=after['version']if after else data.get('version',1),proof_id=bound['id'],binding_epoch=bound['binding_epoch'],created_at=timestamp(i),updated_at=timestamp(i))
    records['operation']=operation_record;node['committed_security_poststate']['operation']=operation_record
    node['operation_receipt_correlation_gap']='Actual Operation entity has no mutation_receipt_id field despite S4 explicit receipt correlation requirement; intent/proof links shown without inventing extra DTO/storage field.'
    validate(nid+':operation','schemas/operation.entity.schema.json',operation_record)

   validate(nid+':bound-proof','schemas/step_up_proof.entity.schema.json',bound)
   validate(nid+':mutation-receipt','schemas/mutation_receipt.entity.schema.json',receipt)
  if b=='finish_after_complete_independent_snapshot':
   if before is not None:before.update(notice_at='2026-11-14T20:00:00Z',grace_until='2026-11-28T20:00:00Z',created_at='2026-11-14T19:50:00Z')
   if after is not None:after.update(notice_at='2026-11-14T20:00:00Z',grace_until='2026-11-28T20:00:00Z',created_at='2026-11-14T19:50:00Z')
   if operation_id=='CR-06.migration.read.v1':data.update(notice_at='2026-11-14T20:00:00Z',grace_until='2026-11-28T20:00:00Z',deadline_at='2026-11-28T20:00:00Z',completed_count=1,pending_count=0,failed_count=0,last_committed_ordinal=1)
   checkpoint=full_record('migration_checkpoint');checkpoint.update(plan_id=sid('migration_plan'),completed_count=1,pending_count=0,failed_count=0,last_committed_ordinal=1)
   member=full_record('migration_cohort','COMPLETED');member['plan_id']=sid('migration_plan')
   node['trusted_terminal_cohort_prestate']={'checkpoint':checkpoint,'member':member,'sealed_known_count':1,'unknown_count':None,'pending_jobs':0,'note':'Independent pre-existing fourteen-calendar-day cohort; not a success continuation from earlier GAP.'}
   validate(nid+':checkpoint','schemas/migration_checkpoint.entity.schema.json',checkpoint);validate(nid+':member','schemas/migration_cohort.entity.schema.json',member)
  if q['scope']['kind']=='TENANT'and not(invited_branch and i>1):
   capability=full_record('capability_grant','ACTIVE');capability.update(id=nid+'_capability',subject_id=actor,tenant_id=q['scope']['tenant_id'],resource_id=sid('resource'),action=op['capability'],expires_at='2026-11-28T21:00:00Z')
   node['trusted_capability_prestate']=capability
   validate(nid+':capability','schemas/capability_grant.entity.schema.json',capability)
  if operation_id=='CR-06.migration.plan.v1':node['preview_signature_norm_gap']='Signed preview exact TTL/envelope/algorithm/key-version remains source integration gap; returned valid_until is one synthetic server value, not a normative duration.'
  if operation_id=='CR-02.bootstrap.session.establish.v1':node['public_storage_projection']='Exact source TRANSITION_RESULT_TARGETS ST183: public ACTIVE is restricted BOOTSTRAP_RESTRICTED storage; grants no tenant authority.'
  if operation_id=='CR-12.owner.transfer.v1':
   owner_tenant=full_record('tenant','ACTIVE');owner_tenant['owner_subject_id']=actor;node['trusted_owner_tenant_prestate']=owner_tenant;validate(nid+':current-owner','schemas/tenant.entity.schema.json',owner_tenant)
  if operation_id=='CR-12.capability.invite.v1':
   grant=full_record('capability_grant','ACTIVE');grant.update(id=nid+'_delegation_grant',subject_id=actor,action=q['input']['capability'],resource_id=q['input']['resource_id'],expires_at='2026-11-28T20:16:00Z');node['issuer_delegation_grant_prestate']=grant;validate(nid+':delegation-source','schemas/capability_grant.entity.schema.json',grant)
  if operation_id=='CR-14.assurance.factor.enrollment.begin.v1':
   permit_entity='invited_factor_permit'if invited_branch else 'bootstrap_permit'
   if permit_entity in records:
    consumed=copy.deepcopy(records[permit_entity]);consumed.update(state='CONSUMED',version=2)
    if 'enrollment_id'in consumed:consumed['enrollment_id']=sid('factor_enrollment')
    if 'consumed_at'in consumed:consumed['consumed_at']=timestamp(i)
    records[permit_entity]=consumed;versions[permit_entity]=2;states[permit_entity]='CONSUMED';node['admission_side_poststate']={permit_entity:consumed};validate(nid+':consumed-permit','schemas/'+permit_entity+'.entity.schema.json',consumed)
  if invited_branch and i>1:node['authority']['capability_source']='Own verified recipient session plus exact currently addressed parent/issuer authority; no tenant Admin/Owner grant before guarded accept.'
  if operation_id in ['CR-14.assurance.factor.enroll.v1','CR-14.assurance.establish.v1']:
   node['synthetic_webauthn_context']=ceremony.get('registration_context'if operation_id.endswith('factor.enroll.v1')else 'assertion_context');node['raw_ceremony_scope']='Offline public-key test payload only. Expected future trusted adapter checks challenge/RP/origin/signature/UV/ownership/replay. No browser, real credential or product verifier executed.'
  if operation_id in ['CR-14.assurance.evaluate.v1','CR-14.assurance.establish.v1']:
   factor=full_record('factor_registration','ACTIVE');factor.update(id=sid('factor_registration'),subject_id=actor,provider_ref='synthetic_webauthn_fixture_adapter',credential_ref=prefix+'_credential_store_entry',enrolled_at='2026-11-28T20:00:00Z')
   node['trusted_factor_prestate']=factor
   session=full_record('session','ACTIVE');session.update(subject_id=actor,expires_at='2026-11-28T20:16:00Z')
   if invited_branch:session.update(id=prefix+'_recipient_session',scope_kind='GLOBAL_OWNER',tenant_id=None,global_owner_id=actor,purpose='STANDARD')
   node['trusted_session_prestate']=session;validate(nid+':trusted-session','schemas/session.entity.schema.json',session)
   node['credential_store_fixture_mapping']={'credential_ref':factor['credential_ref'],'subject_id':actor,'public_key_source':'PUBLIC_KNOWN_TEST_KEY from synthetic_webauthn_vectors.py; never deploy','credential_id':webauthn_make(prefix,ceremony.get('assertion_challenge','fixture'),True)[1]['credential_id'],'rp_id':'fixture.invalid','origin':'https://fixture.invalid','status':'FIXTURE_ONLY; no real credential or runtime verification'}
   validate(nid+':factor','schemas/factor_registration.entity.schema.json',factor)
  if invited_branch and i>1:
   parent_entity='team_invitation'if b=='zero_factor_invited_admin'else 'owner_transfer';node['invited_source_prestate']={'parent_record':copy.deepcopy(before if entity==parent_entity and before else records[parent_entity]),'issuer_subject_id':sid('subject'),'issuer_epoch':1,'recipient_subject_id':sid('recipient_subject'),'audience':sid('audience'),'approval_expiry':'2026-11-28T20:16:00Z','guard':'Exact current parent state/version/issuer authority/recipient/audience/expiry rechecked; permit grants enrollment only.'}
   recipient_session=full_record('session','ACTIVE');recipient_session.update(id=prefix+'_recipient_session',subject_id=actor,scope_kind='GLOBAL_OWNER',tenant_id=None,global_owner_id=actor,purpose='STANDARD',expires_at='2026-11-28T20:16:00Z');node['invited_source_prestate']['recipient_session']=recipient_session;validate(nid+':recipient-session','schemas/session.entity.schema.json',recipient_session)
   node['invited_negative_concurrent_restart']=[{'mutation':{'parent.state':'REVOKED'},'expected':'DENY no enrollment/factor/role write'},{'mutation':{'parent.expires_at':timestamp(0)},'expected':'DENY expired source'},{'mutation':{'issuer_epoch':2},'expected':'DENY stale issuer authority'},{'mutation':{'recipient_subject_id':'other_subject'},'expected':'NOT_FOUND no foreign scope disclosure'},{'concurrent':'two distinct keys consume same permit','expected':'one enrollment/factor; loser no writes'},{'crash':'after consume commit before reply','expected':'same key returns authorized same enrollment/factor, no new consume'},{'revoke':'after lawful personal factor commit','expected':'factor remains personal ACTIVE; parent accept/tenant role denied'}]
   node['invited_negative_concurrent_restart'].extend([
    {'base_record':recipient_session,'mutation_pointer':'/audience','replacement':'other_audience','expected_error_code':'FORBIDDEN','expected_writes':{'permit':0,'enrollment':0,'factor':0,'role':0}},
    {'base_record':records.get('invited_factor_permit'),'mutation_pointer':'/tenant_id','replacement':'other_tenant','expected_error_code':'NOT_FOUND','expected_writes':{'enrollment':0,'factor':0,'role':0}},
    {'authority_mutation_pointer':'/current_independent_approvals','replacement':[],'expected_error_code':'FORBIDDEN','expected_writes':{'permit':0,'enrollment':0,'factor':0,'role':0}},
    {'phase':'before enrollment begin','base_record':records.get('invited_factor_permit'),'mutation_pointer':'/expires_at','replacement':timestamp(i),'expected':'Expired permit cannot start: no enrollment row/factor/role; stored permit expiry transition separately owned.'},
    {'phase':'after enrollment PENDING v1 before raw factor completion','source_mutation':{'issuer_current_epoch':2},'expected':'Completion denied; enrollment remains PENDING v1 unless explicit revocation writer commits; no factor or role write.'}])
   node['approval_expiry_cap_gap']='Exact source writer expiry min(now+300,parent expiry) omits applicable approval expiry; this positive fixture sets approval later, negative shorter-approval case remains normative guard gap.'
  if variant=='FIRST_OWNER':
   owner_grant=full_record('capability_grant','ACTIVE');owner_grant.update(id=sid('capability_grant'),version=1,subject_id=actor,action='owner',tenant_id=sid('tenant'),created_at=timestamp(i),updated_at=timestamp(i))
   promoted=full_record('session','ACTIVE');promoted.update(id=sid('session'),version=data['session_version'],subject_id=actor,purpose='STANDARD',session_epoch=records.get('session',{}).get('session_epoch',1)+1,created_at=records.get('session',{}).get('created_at',timestamp(i)),updated_at=timestamp(i))
   node['atomic_first_owner_poststate']={'tenant':after,'capability_grant':owner_grant,'session':promoted,'factor_enrollment':copy.deepcopy(records['factor_enrollment'])}
   for e,record in node['atomic_first_owner_poststate'].items():validate(nid+':firstowner-'+e,'schemas/'+e+'.entity.schema.json',record)
   records['session']=promoted;versions['session']=promoted['version'];states['session']='ACTIVE'

  if operation_id=='CR-08.grant.grant.v1':node['metadata_conflict']='Specific semantics and ST019 create new grant version1; generic postcondition.version_class EXISTING_CAS/fresh_commit_rule remains contradictory metadata, not a requirement to fabricate create version2.'
  nodes.append(node)
 # Bind the challenge->issued proof->one protected intent chain using exact returned IDs.
 for position,establish in enumerate(nodes):
  if establish.get('operation_id')!='CR-14.assurance.establish.v1':continue
  following=next((n for n in nodes[position+1:]if n.get('trusted_security_prestate')and 'target_command'in n['trusted_security_prestate'][0]),None)
  evaluate=next((n for n in reversed(nodes[:position])if n.get('operation_id')=='CR-14.assurance.evaluate.v1'),None)
  if not following or not evaluate:continue
  proof=copy.deepcopy(following['trusted_security_prestate'][0]);issued=establish['at'];expires=(datetime.datetime.fromisoformat(issued.replace('Z','+00:00'))+datetime.timedelta(seconds=120)).isoformat().replace('+00:00','Z')
  proof.update(issued_at=issued,created_at=issued,updated_at=issued,expires_at=expires,challenge_id=evaluate['expected_response']['result']['reference_id'])
  following['trusted_security_prestate'][0]=copy.deepcopy(proof)
  establish['after']=copy.deepcopy(proof);establish['expected_response']['result'].update(reference_id=proof['id'],expires_at=expires)
  evaluate['request']['input'].update(action_id=following['operation_id'],target_id=(following.get('before')or following.get('after')or{}).get('id',sid('tenant')),target_version=following['request'].get('expected_version',1),intent_hash=following['trusted_intent_snapshot']['digest'])
  if evaluate.get('after'):
   evaluate['after'].update(intent_id=proof['intent_id'],subject_id=proof['subject_id'],session_id=proof['session_id'],action=following['operation_id'],scope=proof['scope'])
   validate(evaluate['node_id']+':bound-challenge','schemas/auth_challenge.entity.schema.json',evaluate['after'])
  bound=following.get('committed_security_poststate',{}).get('proof')
  if bound:
   saved={k:bound[k]for k in ['binding_kind','operation_id','mutation_receipt_id','bound_at','state','version']};bound.clear();bound.update(proof);bound.update(saved)
  validate(evaluate['node_id']+':intent-request',evaluate['schemas']['request'],evaluate['request'])
  validate(establish['node_id']+':issued-proof','schemas/step_up_proof.entity.schema.json',proof)
  validate(establish['node_id']+':issued-result',establish['schemas']['result'],establish['expected_response'])
 return {'branch_id':prefix,'independent_from_other_branches':True,'initial_precondition':'Synthetic authorized owner records for this independent branch; not a success continuation through another branch GAP','nodes':nodes}
graph={'status':'CURRENT_SOURCE_PINNED_DOCUMENTARY_EXPECTATIONS; schema errors remain visible, no runtime/independent PASS','source_manifest':json.loads(a.manifest.read_text()),'additional_semantic_sources':['chief CE-R1-AUTH-01 88be6df','chief CE-R1-AUTH-02 b3f1d53e58640ae070975534d27e00540d4675e3','S2 custody intake 2a81dbc0646182ad1cc8b0e25cb61e8d1942b041'],'runtime':'NOT_RUN','scenarios':[{'scenario_id':x,'branches':[branch_graph(x,b,s)for b,s in branches]}for x,branches in plans.items()]}
a.output.write_text(json.dumps(graph,ensure_ascii=False,indent=2)+'\n');a.report.write_text(json.dumps({'schema_checks':counter,'schema_diagnostics':diagnostics,'mismatch_count':len(diagnostics),'runtime':'NOT_RUN','graph_sha256':hashlib.sha256(a.output.read_bytes()).hexdigest(),'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'source_manifest_sha256':hashlib.sha256(a.manifest.read_bytes()).hexdigest()},indent=2)+'\n');print(json.dumps({'schema_checks':counter,'mismatches':len(diagnostics)}))

raise SystemExit(1 if diagnostics else 0)
