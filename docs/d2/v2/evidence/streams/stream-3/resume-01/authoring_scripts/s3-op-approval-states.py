from pathlib import Path
import json,csv,copy
R=Path('docs/d2/v2')
def load(n):return json.loads((R/n).read_text())
def save(n,x):(R/n).write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n')
def rows(n):return list(csv.DictReader((R/n).open()))
def out(n,aa):
 with (R/n).open('w',newline='')as f:w=csv.DictWriter(f,list(aa[0]),lineterminator='\n');w.writeheader();w.writerows(aa)
st=[t for t in rows('STATE_TRANSITIONS.csv')if t['transition_id']not in ['ST-277','ST-278']];base=next(t for t in st if t['transition_id']=='ST-070');new=[]
for tid,action,source,target,eid in [('ST-277','internal.op_case.approval.create.v1','ABSENT','PENDING','OpCaseApprovalRequested.v1'),('ST-278','internal.op_case.approval.decide.v1','PENDING','APPROVED|DECLINED','OpCaseApprovalDecided.v1')]:
 assert not any(t['transition_id']==tid for t in st);t=copy.deepcopy(base);t.update(transition_id=tid,from_state=source,to_state=target,action=action,event_id=eid,guard='Actual authenticated OP_CASE request/decision coordinator only; real preassigned independent scoped OpPrincipal Approval.intent_id=allocated JitGrant.id; exact private receipt/proof/session/actor/source/current epochs. Create requires absent row and registry-qualified distinct assignee, no prior active JIT. Decision requires current PENDING Approval exact assignee/current strong OpProof, not case requester predicate.',atomic_changes='Same primary JIT request/decision UOW: actual Approval PENDING create v1 or exact PENDING->APPROVED/DECLINED CAS+1, registered private control event, actual request/decision OpMutationReceipt+OpProof bind/audit/idempotency; root Grant write/event in same transaction. Rollback all. No query-created rows, public approval alias, Operation/outbox effect or authority renewal.',authorization='Fixed COORD-op.tenant-case.v1 owner call from actual CR-14.assurance.jit.request/decide.v1; ordinary tenant/GLOBAL_OWNER approval API cannot mutate JIT-linked Approval even on matching opaque IDs. Shared DOC-P04 readiness/current private source; no client verified flags.',result_target_entity='Approval',result_target_role='INTERNAL_RECORD',result_state_pointer='',result_version_pointer='',result_projection='INTERNAL_ONLY',result_timing='SAME_COMMIT',result_fixture_branch='DEFAULT',external_effect='none',concurrency='Create: single allocated Grant/Approval IDs and private proof consume uniqueness under case lock; update Approval current version+1. Same root semantic replay returns original currently visible parent result, no second child create.',retry_recovery='Current private/source/privacy/revocation barriers; preserve request/decision lineage, no future active-state replay or TTL extension.');new.append(t)
st.extend(new);out('STATE_TRANSITIONS.csv',st)
targets=rows('TRANSITION_RESULT_TARGETS.csv');targets.extend({k:t[k]for k in targets[0]}for t in new);out('TRANSITION_RESULT_TARGETS.csv',targets)
x=load('EVENT_CATALOG.json');x['events']=[e for e in x['events']if e['event_id']not in ['OpCaseApprovalRequested.v1','OpCaseApprovalDecided.v1']];template=next(e for e in x['events']if e['event_id']=='ApprovalDecided.v1')
for t in new:
 e=copy.deepcopy(template);e.update(event_id=t['event_id'],transition_id=t['transition_id'],authority='Actual OP_CASE fixed owner after committed same-primary parent JIT/Approval/OpProof/OpMutationReceipt UOW; private control consumers only',consumers=['op_case_private_read_models','redacted_security_audit']);e['payload'].update(previous_state=t['from_state'],state=t['to_state']);e['schema']['$id']='urn:genezis:d2:v2:event:'+e['event_id'];e['schema']['properties']['event_type']={'const':e['event_id']};payload=e['schema']['properties']['payload']['properties'];payload['previous_state']={'enum':t['from_state'].split('|')};payload['state']={'enum':t['to_state'].split('|')};e['sensitive_payload']='Only scoped control aggregate/state/safe code; not ordinary tenant event/rule/export/log input, no OP principal/session/proof/provider identifiers or user content';x['events'].append(e)
save('EVENT_CATALOG.json',x)
s=load('schemas/event_record.entity.schema.json')
for index,e in enumerate(x['events']):
 if e['event_id']not in [t['event_id']for t in new]:continue
 arm={'$ref':'../EVENT_CATALOG.json#/events/'+str(index)+'/schema/properties/payload'}
 if arm not in s['properties']['payload']['anyOf']:s['properties']['payload']['anyOf'].append(arm)
save('schemas/event_record.entity.schema.json',s)
for fn in ['STATE_SCHEMA_BINDINGS.csv','IP_TRANSITION_BINDINGS.csv','AUTOMATA_INVENTORY.csv']:
 aa=rows(fn)
 for v in aa:
  if v.get('entity',v.get('record_or_operation'))!='approval':continue
  key='transitions'if fn.startswith('AUTOMATA')else'transition_ids';v[key]=';'.join(dict.fromkeys(v[key].split(';')+['ST-277','ST-278']))
  if 'writer_actions'in v:v['writer_actions']+=';'+new[0]['action']+';'+new[1]['action'];v['exact_reason']='Existing ordinary Approval lifecycle plus explicit actual OP_CASE same-UOW PENDING allocation and independent decision; no public API namespace conversion'
 out(fn,aa)
x=load('INTERNAL_PROTOCOLS.json');a=next(p for p in x['protocols']if p['entity']=='approval');a['state_transitions']+=['ST-277','ST-278'];a['coordinator']['allowed_actions']+=[t['action']for t in new];a['guard']+=' Realm fence: actual JitGrant.approval_id + Approval.intent_id=that Grant.id and private request receipt/proof relation identifies TENANT_CASE; ordinary CR-14.assurance.approve/approval.revoke cannot mutate that row even on colliding actor IDs. Only fixed OP_CASE request/decision uses ST-277/278, close/revoke reads/preserves Approval.';x['op_case_mutation_source']['approval_transitions']={'create':'ST-277/internal.op_case.approval.create.v1 in actual request UOW','decide':'ST-278/internal.op_case.approval.decide.v1 in actual independent decision UOW','ordinary_api':'DENY for actual JIT-linked Approval; no actor opaque-ID namespace conversion','private_events':['OpCaseApprovalRequested.v1','OpCaseApprovalDecided.v1'],'effect':'Private control read model/audit only, never ordinary tenant rule/export/log or new Operation'};save('INTERNAL_PROTOCOLS.json',x)
print('closed actual OP_CASE Approval create/decision lifecycle + private control event/result/IP bindings')
