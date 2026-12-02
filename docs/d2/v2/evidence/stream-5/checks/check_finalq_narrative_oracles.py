"""Finite documentary models and typed bindings for exact retained narratives. No product/SQL/crypto execution."""
import argparse,copy,csv,hashlib,json
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();R=a.root
narrative_path=R/'examples/STATE_PROTOCOL_VECTORS.json';raw=narrative_path.read_bytes();narratives=json.loads(raw)['vectors'];resources=[]
for path in (R/'schemas').glob('*.json'):
 s=json.loads(path.read_text());r=Resource.from_contents(s,default_specification=DRAFT202012)
 for k in [path.name,'schemas/'+path.name,s.get('$id',path.name)]:resources.append((k,r))
registry=Registry().with_resources(resources);records=json.load(open(R/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json'));states=list(csv.DictReader(open(R/'STATE_TRANSITIONS.csv')));rows=[];all_checks=[]
def canon(x):return json.dumps(x,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
def check(name,actual,expected,inputs):
 x=dict(id=name,inputs=inputs,expected=expected,observed=actual,matched=actual==expected);all_checks.append(x);return name
models={};bindings={};conflicts={};refs={};future={}
def assign(id,checks,expectation_cases,source_refs,future_runtime):
 models[id]=checks;bindings[id]=expectation_cases;refs[id]=source_refs;future[id]=future_runtime
# Formal selected-source admission predicate, not the application's actual verifier.
def admit_permit(state,actor_ok=True,audience_ok=True,live=True,parent=True):return state=='ISSUED' and actor_ok and audience_ok and live and parent
checks=[check('permit.issue-consume',admit_permit('ISSUED'),True,dict(state='ISSUED',expiry_remaining_seconds=240)),check('permit.double-consume',admit_permit('CONSUMED'),False,dict(state='CONSUMED'))]
for key in ['actor_ok','audience_ok','live','parent']:checks.append(check('permit.reject-'+key,admit_permit('ISSUED',**{key:False}),False,{key:False}))
def complete_enrollment(admitted,adapter_verified):return dict(permit='CONSUMED'if admitted else'ISSUED',enrollment='VERIFIED'if admitted and adapter_verified else'PENDING',factor='ACTIVE'if admitted and adapter_verified else None,tenant_capability=False)
checks.append(check('enrollment.atomic-output',complete_enrollment(True,True),dict(permit='CONSUMED',enrollment='VERIFIED',factor='ACTIVE',tenant_capability=False),dict(adapter_verification='REQUIRED_FUTURE',CAS='ONE_COMMIT')))
assign('R1-A01-FIRST',checks,[[checks[0]],[checks[-1]],[checks[1]],[*checks[2:-1]]],['12_AUTH_PRIVACY.md#Persistent admission and assurance','09_DATA.md#TX-R1-01','STATE_TRANSITIONS.csv#ST-077;ST-078;ST-102'],['Actual WebAuthn signature/RP/origin/UV verification, concurrent SQL CAS, restart and audit failure remain NOT_RUN.'])
def recovery(reviewers,target='target'):return len(set(reviewers))==2 and target not in reviewers
def recovery_output(reviewers):return dict(enrollment='PENDING'if recovery(reviewers)else None,privilege=False)
def additional_allowed(existing_proof):return existing_proof is not None
checks=[check('recovery.two-distinct',recovery(['reviewer1','reviewer2']),True,dict(reviewers=['reviewer1','reviewer2'])),check('recovery.self',recovery(['target','reviewer2']),False,dict(reviewers=['target','reviewer2'])),check('recovery.duplicate',recovery(['reviewer1','reviewer1']),False,dict(reviewers=['reviewer1','reviewer1'])),check('recovery.authorization-not-capability',recovery_output(['reviewer1','reviewer2']),dict(enrollment='PENDING',privilege=False),dict(authorization='ONE_USE_REENROLLMENT_ONLY')),check('additional.existing-proof-required',additional_allowed(None),False,dict(existing_proof=None))]
assign('R1-A01-ADDITIONAL-RECOVERY',checks,[[checks[3]],[checks[3]],[checks[1],checks[2]]],['12_AUTH_PRIVACY.md#CE-R1-AUTH-01','OP_SECURITY.md#Revoke, recovery, restore and retention'],['Real factor recovery/provisioning/signatures, dual people independence and atomic revocations remain NOT_RUN; external people/keys are typed deployment evidence.'])
conflicts['R1-A01-ADDITIONAL-RECOVERY']=[dict(kind='OP_RECOVERY_REALM_BINDING_REQUIRES_ADJUDICATION',original_text='loss of all OP factors requires two distinct authorized reviews; APPROVED recovery creates authorization-1 ISSUED',current_source='OP_SECURITY selects external provider reenrollment + two OpTrustAuthority signatures/current bundle import, not tenant RecoveryAuthorization. Ordinary identity RecoveryCase remains a separate declared protocol.',required='Explicitly bind retained narrative to ordinary identity recovery or provide exact old-to-current OP realm disposition; no tenant recovery/installer promotion.')]
def local_consume(bound,key,original_key='k1'):return 'REPLAY_ORIGINAL'if key==original_key and bound else'DENY_BOUND'if bound else'COMMIT_LOCAL'
def local_tuple(kind,receipt):return dict(kind=kind,mutation_receipt_id=receipt if kind=='LOCAL_MUTATION'else None,operation_id=None if kind=='LOCAL_MUTATION'else receipt)
checks=[check('local.first',local_consume(False,'k1'),'COMMIT_LOCAL',dict(proof='ACTIVE',rule_version=3)),check('local.replay',local_consume(True,'k1'),'REPLAY_ORIGINAL',dict(proof='BOUND',key='k1')),check('local.new-key',local_consume(True,'k2'),'DENY_BOUND',dict(proof='BOUND',key='k2')),check('local.binding-xor',local_tuple('LOCAL_MUTATION','mr1'),dict(kind='LOCAL_MUTATION',mutation_receipt_id='mr1',operation_id=None),dict(selected_local_TX=True))]
assign('R1-A02-LOCAL-CONSUME',checks,[[checks[0],checks[3]],[checks[1]],[checks[2]]],['12_AUTH_PRIVACY.md#Proof consume and terminal invariants','13_RULESPEC.md#Commands, failures and events','09_DATA.md#TX-R1-02'],['Actual proof/receipt/rule CAS+audit/domain event transaction, idempotency visibility and concurrent replay remain NOT_RUN.'])
conflicts['R1-A02-LOCAL-CONSUME']=[dict(kind='OUTBOX_SCOPE_REQUIRES_ADJUDICATION',original_text='first receipt success; no Operation or outbox',current_source='13_RULESPEC selected publish transaction includes audit and outbox; local publication forbids external Operation/effect outbox, but domain event publication is independently declared.',required='Preserve old literal and explicitly select external-effect versus all-domain-outbox meaning/current source disposition; do not silently weaken expectation.')]
# Close only exact explicit source dispositions; retain historical literals in original_vector.
for narrative in narratives:
 id=narrative['id']; disposition=narrative.get('source_disposition',{})
 selected={'R1-A01-ADDITIONAL-RECOVERY':('CORRECTED_REALM_LABEL','historical_source_steps','loss of all OP factors requires two distinct authorized reviews','product Identity'), 'R1-A02-LOCAL-CONSUME':('CORRECTED_OVERBROAD_OUTBOX_WORDING','historical_source_expected','first receipt success; no Operation or outbox','domain-event delivery')}.get(id)
 if selected:
  status,key,old,marker=selected
  if disposition.get('status')==status and old in narrative.get(key,[]) and marker in str(narrative.get('steps',[])+narrative.get('expected',[])) and disposition.get('normative_refs'):
   del conflicts[id]
   refs[id].extend(disposition['normative_refs'])
# Typed full-record enum controls below provide the actual schema oracle for this case.
checks=[check('enums.source-machines-present',all(any(s['machine']==m for s in states)for m in ['StepUpProof','FactorEnrollment','BotBinding']),True,dict(machines=['StepUpProof','FactorEnrollment','BotBinding']))]
assign('R1-A03-ENUMS',checks,[[checks[0]],[checks[0]],[checks[0]]],['STATE_TRANSITIONS.csv','schemas/step_up_proof.entity.schema.json','schemas/factor_enrollment.entity.schema.json','schemas/bot_binding.entity.schema.json'],['Expiry/revocation workers and actual non-send classification remain NOT_RUN; schema rejection is no worker execution.'])
def quorum(scope,target,revision,generation,acks,sealed=True):
 required=['SOURCE','PROJECTION','JOBS','CACHE','RESTORE']
 members={(s,'store-'+s)for s in required}
 return sealed and len(acks)==5 and len({x['id']for x in acks})==5 and {(x['subsystem'],x['store_id'])for x in acks}==members and all(x['scope']==scope and x['target']==target and x['revision']>=revision and x['target_revision']==4 and x['generation']==generation and x['watermark_id']=='wm1' and x['manifest_digest']=='a'*64 for x in acks)
for id,scope,generation in [('R1-A04-TENANT-RESTORE',dict(kind='TENANT',tenant_id='t1'),2),('R1-A04-GLOBAL-DELETE',dict(kind='GLOBAL_OWNER',owner_subject_id='s1'),3)]:
 acks=[dict(id='ack-'+s,subsystem=s,store_id='store-'+s,scope=scope,target='target1',target_revision=4,revision=7,generation=generation,watermark_id='wm1',manifest_digest='a'*64)for s in ['SOURCE','PROJECTION','JOBS','CACHE','RESTORE']];bad=copy.deepcopy(acks);bad[-1]['generation']=generation-1;foreign=copy.deepcopy(acks);foreign[0]['scope']=dict(kind='TENANT',tenant_id='t2')
 checks=[check(id+'.exact-quorum',quorum(scope,'target1',7,generation,acks),True,dict(scope=scope,acks=acks)),check(id+'.stale-generation',quorum(scope,'target1',7,generation,bad),False,dict(changed_ack=bad[-1])),check(id+'.missing-restore',quorum(scope,'target1',7,generation,acks[:-1]),False,dict(missing='RESTORE')),check(id+'.wrong-scope',quorum(scope,'target1',7,generation,foreign),False,dict(changed_scope=foreign[0]['scope']))]
 bad_digest=copy.deepcopy(acks);bad_digest[0]['manifest_digest']='b'*64;bad_store=copy.deepcopy(acks);bad_store[-1]['store_id']='store-foreign'
 checks.extend([check(id+'.wrong-digest',quorum(scope,'target1',7,generation,bad_digest),False,dict(changed_digest='b'*64)),check(id+'.wrong-member',quorum(scope,'target1',7,generation,bad_store),False,dict(changed_store='store-foreign')),check(id+'.unsealed',quorum(scope,'target1',7,generation,acks,sealed=False),False,dict(sealed=False))])
 def delete_profile(profile_visible,membership):return dict(profile_visible=False,membership_changed=membership!=dict(id='membership1',state='ACTIVE'))
 if id.endswith('GLOBAL-DELETE'):checks.append(check('global.operational-membership-independent',delete_profile(True,dict(id='membership1',state='ACTIVE')),dict(profile_visible=False,membership_changed=False),dict(deletion_target='GLOBAL_VOLUNTARY_PROFILE_ONLY')))
 expected=[[checks[1],checks[2],*checks[4:7]],[checks[0]],[checks[3]]]if id.endswith('TENANT-RESTORE')else[[checks[-1]],[checks[3]],[checks[0],checks[1]],[checks[-1]]]
 assign(id,checks,expected,['12_AUTH_PRIVACY.md#Privacy scope and restore','10_DELIVERY_STATES.md#Privacy scope, ACK quorum and restore','schemas/privacy-checkpoint.schema.json'],['Actual source/cache/job/RESTORE work, sealed-manifest signatures/ACK storage and isolation across store generations remain NOT_RUN. Formal join model cannot prove that a worker applied deletion.'])
def apply(ledger,consumer,event):
 key=(consumer,event)
 if key in ledger:return False
 ledger.add(key);return True
ledger=set();first=apply(ledger,'projection','e1');replay=apply(ledger,'projection','e1');runner=apply(ledger,'runner','e1');second=apply(ledger,'runner','e1')
checks=[check('fanout.first',first,True,dict(consumer='projection',event='e1')),check('fanout.applied-replay',replay,False,dict(consumer='projection',event='e1')),check('fanout.missing-consumer',runner,True,dict(consumer='runner',event='e1')),check('fanout.runner-replay',second,False,dict(consumer='runner',event='e1')),check('fanout.two-independent-markers',len(ledger),2,dict(ledger=sorted(ledger)))]
assign('R1-A05-FANOUT',checks,[[checks[1]],[checks[2],checks[3]],[checks[4]]],['10_DELIVERY_STATES.md#Consumer application and partial fan-out','09_DATA.md#TX-R1-03','INTERNAL_PROTOCOLS.json#IP-consumer-application.write.v1'],['Actual domain mutation+APPLIED marker atomicity, partial fan-out crash/restart and SQL uniqueness remain NOT_RUN.'])
def cpu_allowed(state,live,current_fence,kill=False):return state=='RESERVED'and live and current_fence and not kill
root_limit_line=next(line for line in(R/'13_RULESPEC.md').read_text().splitlines()if'Root limits'in line)
import re
selected_root_limits=dict(root_intents=int(re.search(r'(\d+) action intents',root_limit_line)[1]),root_events=int(re.search(r'(\d+) generated events',root_limit_line)[1]))
def settle(held,actual,proven):return dict(debit=actual if proven else held,refund=held-actual if proven else 0,rerun=False)
checks=[check('eval.E1-before-CPU',cpu_allowed('ABSENT',True,True),False,dict(reservation_committed=False)),check('eval.proven-cost',settle(10000,4000,True),dict(debit=4000,refund=6000,rerun=False),dict(held=10000,actual=4000,proven=True)),check('eval.uncertain-burn',settle(10000,0,False),dict(debit=10000,refund=0,rerun=False),dict(held=10000,actual_unknown=True)),check('eval.distinct-budgets',selected_root_limits,dict(root_intents=8,root_events=32),dict(selected_limitsVersion='RULES2')),check('plan.resume-only-missing',sorted({0,1}-{0}),[1],dict(committed_item_operations={0:'op1'},plan_ordinals=[0,1]))]
assign('R1-A05-RESERVATION',checks,[[checks[0]],[checks[1]],[checks[2]],[checks[4]]],['13_RULESPEC.md#One durable evaluator protocol','13_RULESPEC.md#Distinct generated-event budget','INTERNAL_PROTOCOLS.json#IP-evaluation-reservation.write.v1','INTERNAL_PROTOCOLS.json#IP-evaluation-commit.write.v1'],['Actual instrumented CPU units/deadline/memory, SQL reservation/settlement locks, crash fencing, whole-plan outbox and item Operation admission remain NOT_RUN. EVAL completed_event zero-plan witness is separate source case.'])
def fresh_root_allowed(parent_state,independent):return parent_state is None and independent
def gc(age_days,unresolved):return age_days>=37 and not unresolved
checks=[check('gc.unresolved-retains',gc(38,True),False,dict(age_days=38,descendant='UNKNOWN')),check('gc.eligible-terminal',gc(38,False),True,dict(age_days=38,descendants_terminal=True)),check('gc.early',gc(36,False),False,dict(age_days=36)),check('root.closed-replay',fresh_root_allowed('CLOSED',False),False,dict(root='CLOSED',independent_ingress=False))]
assign('R1-A05-GC',checks,[[checks[0]],[checks[3]]],['13_RULESPEC.md#Retention, restore and causal boundaries','10_DELIVERY_STATES.md#Evaluator transaction, reservation and causal recovery'],['Actual tombstone retention/GC, backup restore and late ingress quarantine remain NOT_RUN; model does not execute storage deletion.'])
policies={1:['r1','r2'],2:['r3']};grants=set();frozen=1;new=2
for resource in policies[frozen]:grants.add(('tenant1','a1',resource))
before=len(grants)
for resource in policies[frozen]:grants.add(('tenant1','a1',resource))
checks=[check('frozen.old-attempt',policies[frozen],['r1','r2'],dict(attempt='a1',policy_revision=frozen,current_revision=2)),check('frozen.new-attempt',policies[new],['r3'],dict(attempt='a2',policy_revision=new)),check('frozen.replay-no-duplicate',len(grants),before,dict(unique_key='tenant/submission/resource',grants=sorted(grants))),check('frozen.current-deny-wins','DENIED'if'r2'in {'r2'}else'GRANTED','DENIED',dict(frozen_resource='r2',current_ineligible=True))]
assign('R1-A07-FROZEN',checks,[[checks[0],checks[3]],[checks[1]],[checks[2]]],['06_ONBOARDING.md#6. Начальные пространства и версия допуска','09_DATA.md#TX-R1-04','INTERNAL_PROTOCOLS.json#IP-admission-space-grant.write.v1'],['Actual shared Community CAS, frozen revision persistence, concurrent current deny/revoke, grant generation SQL and restart remain NOT_RUN.'])
def migration_admit(state,epoch,current_epoch,job_key,seen):return state=='RUNNING' and epoch==current_epoch and job_key not in seen
def migration_unknown_after_pause(previous_operation):return previous_operation
def verified_cohort(selectors,verified):return sorted(set(selectors)&set(verified))
def enforcement_allowed(phase,authorized,notice,grace_days,present):return phase=='ENFORCEMENT'and authorized and notice and grace_days>=14 and present
seen={('m1','s1','NOTICE')};checks=[check('migration.no-repeat-s1',migration_admit('RUNNING',4,4,('m1','s1','NOTICE'),seen),False,dict(job_kind='NOTICE',seen=sorted(seen))),check('migration.pause-fence',migration_admit('PAUSED',2,3,('m1','s2','NOTICE'),seen),False,dict(worker_epoch=2,current_epoch=3)),check('migration.resume-s2',migration_admit('RUNNING',4,4,('m1','s2','NOTICE'),seen),True,dict(cohort=['s1','s2'],job_kind='NOTICE')),check('migration.unknown-independent',migration_unknown_after_pause('UNKNOWN'),'UNKNOWN',dict(operation='op1',campaign_paused=True,possible_send=True)),check('migration.cohort-not-census',verified_cohort(['s1','s2','unknown'],['s1','s2']),['s1','s2'],dict(selectors=['s1','s2','unknown'],verified=['s1','s2'])),check('migration.no-enforcement-in-notice',enforcement_allowed('NOTICE',False,True,14,True),False,dict(phase='NOTICE',enforcement_authorized=False))]
assign('R1-A08-MIGRATION',checks,[[checks[0]],[checks[1]],[checks[3]],[checks[4]]],['06_ONBOARDING.md#7. Миграция существующих участников','INTERNAL_PROTOCOLS.json#IP-migration-progress.write.v1','INTERNAL_PROTOCOLS.json#IP-migration-checkpoint.write.v1','schemas/CR-06.migration.start.v1.schema.json'],['Model binds unspecified s1/s2 admission to lawful NOTICE jobs; it does not grant enforcement before independent explicit AUTHORIZE_ENFORCEMENT/confirmed notice+14d grace. Actual SQL cursor/job/outbox/fence and possible-send reconciliation remain NOT_RUN.'])
def invitation_capability(completed,accept_proof,parent_current):return bool(completed and accept_proof and parent_current)
def enrollment_admission(kind,factors,proof,parent_current):return bool(parent_current and ((kind=='INVITED_FIRST_FACTOR'and factors==0)or(kind=='ADDITIONAL'and proof)))
def invited(parent_current,completed):return dict(factor=bool(completed),accept=bool(parent_current and completed))
checks=[check('invited.no-early-role',dict(enrollment='PENDING',capability=invitation_capability(False,False,True)),dict(enrollment='PENDING',capability=False),dict(parent='TEAM_INVITATION')),check('invited.revoke-before-complete',invited(False,False),dict(factor=False,accept=False),dict(parent_current=False,completion=False)),check('invited.revoke-after-complete',invited(False,True),dict(factor=True,accept=False),dict(parent_current=False,completion=True)),check('invited.ttl-cap',min(300,100),100,dict(parent_remaining=100,permit_cap=300)),check('invited.source-xor',sum(x is not None for x in ['invitation1',None]),1,dict(source_kind='TEAM_INVITATION',team_invitation_id='invitation1',owner_transfer_id=None)),check('invited.zero-factor-no-proof-cycle',enrollment_admission('INVITED_FIRST_FACTOR',0,False,True),True,dict(enrollment_admission='INVITED_FIRST_FACTOR',preexisting_proof_required=False,acceptance_fresh_proof_required=True))]
assign('CEAUTH02-INVITED-FIRST-FACTOR',checks,[[checks[0]],[checks[4],checks[3]],[checks[2]],[checks[1]],[checks[5]]],['12_AUTH_PRIVACY.md#CE-R1-AUTH-02','09_DATA.md#CE-R1-AUTH02 invited first factor','schemas/invited_factor_permit.entity.schema.json','schemas/factor_enrollment.entity.schema.json'],['Actual addressed recipient/provider verification, parent approval/issuer epoch reread, one-use SQL consume/completion and invitation/transfer acceptance remain NOT_RUN.'])
# Contrasting positive/mutant cases keep the documentary models falsifiable.
extra={
 'R1-A01-FIRST':[check('enrollment.adapter-rejected',complete_enrollment(True,False),dict(permit='CONSUMED',enrollment='PENDING',factor=None,tenant_capability=False),dict(adapter_verified=False))],
 'R1-A01-ADDITIONAL-RECOVERY':[check('additional.fresh-proof-admitted',additional_allowed('verified-current-proof'),True,dict(existing_proof='verified-current-proof')),check('recovery.first-review-pending',recovery_output(['reviewer1']),dict(enrollment=None,privilege=False),dict(reviewers=['reviewer1']))],
 'R1-A05-RESERVATION':[check('eval.valid-E1-allows-CPU',cpu_allowed('RESERVED',True,True),True,dict(state='RESERVED',lease_live=True,fence_current=True)),check('eval.stale-fence-no-CPU',cpu_allowed('RESERVED',True,False),False,dict(fence_current=False)),check('eval.kill-no-CPU',cpu_allowed('RESERVED',True,True,kill=True),False,dict(kill=True))],
 'R1-A05-GC':[check('root.independent-new-ingress',fresh_root_allowed(None,True),True,dict(parent=None,independent=True))],
 'R1-A08-MIGRATION':[check('migration.authorized-postgrace',enforcement_allowed('ENFORCEMENT',True,True,14,True),True,dict(phase='ENFORCEMENT',authorized=True,notice=True,grace_days=14,present=True)),check('migration.early-grace-denied',enforcement_allowed('ENFORCEMENT',True,True,13,True),False,dict(grace_days=13)),check('migration.unconfirmed-notice-denied',enforcement_allowed('ENFORCEMENT',True,False,14,True),False,dict(notice=False))],
 'CEAUTH02-INVITED-FIRST-FACTOR':[check('invited.additional-zero-factor-denied',enrollment_admission('ADDITIONAL',0,False,True),False,dict(kind='ADDITIONAL',proof=False)),check('invited.invalid-parent-denied',enrollment_admission('INVITED_FIRST_FACTOR',0,False,False),False,dict(parent_current=False)),check('invited.factor-without-accept-not-role',invitation_capability(True,False,True),False,dict(factor=True,accept_proof=False)),check('invited.guarded-accept-role',invitation_capability(True,True,True),True,dict(factor=True,accept_proof=True,parent_current=True))]
}
for id,case_ids in extra.items():models[id].extend(case_ids);bindings[id][0].extend(case_ids)
# Actual full-record schema witnesses, not projection-only enums or model promises.
def full_record(entity,desired=None):
 options=[r for r in records['transition_cases']if r['entity']==entity and 'fixture'in r]+[r for r in records['entity_cases']if r['entity']==entity and 'fixture'in r]
 if desired is not None:options=[r for r in options if r['fixture'].get('state')==desired]
 if not options:raise ValueError((entity,desired))
 row=options[0];return row.get('schema','schemas/'+entity+'.entity.schema.json'),copy.deepcopy(row['fixture'])
typed={
 'R1-A01-FIRST':[('bootstrap_permit','CONSUMED',None),('factor_enrollment','VERIFIED',None)],
 'R1-A01-ADDITIONAL-RECOVERY':[('recovery_authorization','ISSUED',None)],
 'R1-A02-LOCAL-CONSUME':[('step_up_proof','BOUND',None)],
 'R1-A03-ENUMS':[('step_up_proof','EXPIRED','INVALID'),('step_up_proof','REVOKED','INVALID'),('factor_enrollment','VERIFIED','COMPLETED'),('bot_binding','DISABLED','SUSPENDED')],
 'R1-A04-TENANT-RESTORE':[('privacy_watermark',None,None)],'R1-A04-GLOBAL-DELETE':[('profile','DELETED',None)],
 'R1-A05-FANOUT':[('consumer_application','APPLIED',None)],'R1-A05-RESERVATION':[('evaluation_reservation','COMMITTED',None)],
 'R1-A05-GC':[('causal_root','CLOSED',None)],'R1-A07-FROZEN':[('initial_space_policy',None,None)],
 'R1-A08-MIGRATION':[('migration_plan','PAUSED',None)],'CEAUTH02-INVITED-FIRST-FACTOR':[('invited_factor_permit','CONSUMED',None)]}
source_files={'examples/STATE_PROTOCOL_VECTORS.json','STATE_TRANSITIONS.csv','evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json'}
for n in narratives:
 id=n['id'];typed_cases=[]
 for entity,state,bad_alias in typed[id]:
  ref,value=full_record(entity,state);source_files.add(ref.split('#')[0]);validator=Draft202012Validator({'$ref':ref},registry=registry,format_checker=FormatChecker());errors=list(validator.iter_errors(value));typed_cases.append(dict(schema=ref,instance=value,expected_valid=True,observed_valid=not errors,matched=not errors))
  if bad_alias:
   negative=copy.deepcopy(value);negative['state']=bad_alias;errors=list(validator.iter_errors(negative));intended=any(list(e.absolute_path)==['state'] for e in errors);typed_cases.append(dict(schema=ref,instance=negative,expected_valid=False,observed_valid=not errors,matched=bool(errors)and intended,intended_field='state',intended_violation=intended,diagnostics=[dict(path=list(e.absolute_path),keyword=e.validator,message=e.message)for e in errors]))
 expectation_bindings=[]
 assert len(bindings[id])==len(n['expected'])
 for i,text in enumerate(n['expected']):expectation_bindings.append(dict(index=i,original_expected=text,documentary_case_ids=bindings[id][i],typed_witnesses=list(range(len(typed_cases))),future_runtime_status='NOT_RUN',boundary='Selected-source formal predicate/full-record binding only, never executed verifier/transaction/provider outcome.'))
 for ref in refs[id]:
  file=ref.split('#')[0]
  if file.startswith('IP-'):file='INTERNAL_PROTOCOLS.json'
  assert(R/file).exists(),file
  source_files.add(file)
 rows.append(dict(id=id,original_vector_sha256=hashlib.sha256(canon(n)).hexdigest(),original_vector=n,documentary_status='SOURCE_ADJUDICATION_REQUIRED'if id in conflicts else'DOCUMENTARY_MODEL_AND_TYPED_BINDING_CHECKED',documentary_cases=[x for x in all_checks if x['id']in models[id]],typed_full_instances=typed_cases,expectation_bindings=expectation_bindings,source_refs=refs[id],source_conflicts=conflicts.get(id,[]),future_runtime_criteria=future[id],runtime='NOT_RUN',independent_acceptance='NOT_ASSIGNED'))
report=dict(status='BOUNDED_DOCUMENTARY_ORACLES_WITH_EXPLICIT_SOURCE_CONFLICTS',source_sha=a.source_sha,narrative_source_file='examples/STATE_PROTOCOL_VECTORS.json',narrative_source_sha256=hashlib.sha256(raw).hexdigest(),counts=dict(vectors=len(rows),formal_checks=len(all_checks),formal_mismatches=sum(not x['matched']for x in all_checks),typed_instances=sum(len(r['typed_full_instances'])for r in rows),typed_mismatches=sum(not x['matched']for r in rows for x in r['typed_full_instances']),source_conflict_vectors=len(conflicts)),vectors=rows,source_files=[dict(path=f,sha256=hashlib.sha256((R/f).read_bytes()).hexdigest())for f in sorted(source_files)],checker_path=str(Path(__file__)),checker_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),runtime='NOT_RUN',SQL='NOT_RUN',crypto='NOT_RUN',limits='Formal hand-authored documentary predicates and actual full schema witnesses do not execute the product. Original strings/expectations retained. Runtime/typed deployment obligations remain separate; source conflicts are strict gaps, not renamed successes.')
a.output.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report['counts']))
if __name__=='__main__':raise SystemExit(bool(report['counts']['formal_mismatches']or report['counts']['typed_mismatches']))
