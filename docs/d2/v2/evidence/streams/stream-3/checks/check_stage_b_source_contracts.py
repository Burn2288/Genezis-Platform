"""Focused current writer-source checks, not product/runtime execution."""
import json,re,hashlib,sys
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
root=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2');ev=root/'evidence/streams/stream-3'
ipfile=root/'INTERNAL_PROTOCOLS.json';ips={p['protocol_id']:p for p in json.loads(ipfile.read_text())['protocols']};errors=[];cases=[]
original={
 'IP-factor-enrollment.write.v1':['ISSUED'],
 'IP-consumer-application.write.v1':['PENDING','APPLYING'],
 'IP-evaluation-plan.write.v1':['COMMITTED'],
 'IP-migration-progress.write.v1':['WAITING_EXTERNAL'],
 'IP-bootstrap-nomination.write.v1':['NOMINATED','PROJECT_STAGED']}
for pid,bad in original.items():
 p=ips[pid];w=next(w for w in p['writes'] if w['field']=='state');f,ptr=w['schema_pointer'].split('#');s=json.loads((root/f).read_text())
 for k in ptr.lstrip('/').split('/'):s=s[k]
 assigned=sorted(set(re.findall(r'\b[A-Z][A-Z_]+\b(?!-\d)',w['assignment'])));v=Draft202012Validator(s);invalid=[x for x in assigned if list(v.iter_errors(x))]
 rejected=[x for x in bad if list(v.iter_errors(x))]
 if invalid or len(rejected)!=len(bad):errors.append({'writer':pid,'invalid_current':invalid,'old_rejected':rejected})
 cases.append({'writer':pid,'actual_assignment':w['assignment'],'declared_values':assigned,'field_schema':w['schema_pointer'],'current_values_all_valid':not invalid,'original_invalid_values':bad,'original_values_still_rejected':rejected})
p=ips['IP-evaluation-reservation.write.v1'];phase=p['phase_assignments'];e1=phase['E1'];e2=phase['E2_PROVEN'];amb=phase['AMBIGUOUS_R']
expected={'compute_units':'compute_upper_bound','compute_debited':'compute_upper_bound','actual_compute_units':None,'compute_refunded':0,'completion_proven':False,'action_units':0,'event_units':0,'state':'RESERVED'}
for k,v in expected.items():
 if e1.get(k)!=v:errors.append(['E1',k,e1.get(k),v])
for k,v in {'compute_debited':'compute_upper_bound','actual_compute_units':None,'compute_refunded':0,'completion_proven':False,'action_units':0,'event_units':0,'state':'COMMITTED'}.items():
 if amb.get(k)!=v:errors.append(['AMBIGUOUS_R',k,amb.get(k),v])
if e2.get('compute_debited')!='actual_compute_units' or e2.get('compute_refunded')!='compute_upper_bound-actual_compute_units':errors.append(['E2_PROVEN','wrong settlement'])
rs=json.loads((root/'schemas/evaluation_reservation.entity.schema.json').read_text());common={}
def sample(prop,name):
 if 'const' in prop:return prop['const']
 if 'enum' in prop:return prop['enum'][0]
 if 'anyOf' in prop:return next((None for q in prop['anyOf'] if q.get('type')=='null'),sample(prop['anyOf'][0],name))
 t=prop.get('type','string')
 if t=='integer':return max(1,prop.get('minimum',0))
 if t=='boolean':return False
 if t=='null':return None
 if prop.get('format')=='date-time':return '2026-11-28T12:00:00Z'
 return 'synthetic_'+name
for k in rs['required']:common[k]=sample(rs['properties'][k],k)
full=[]
for name,state,actual,refund,proven in [('E1_10000','RESERVED',None,0,False),('E2_300','COMMITTED',300,9700,True),('R_10000','COMMITTED',None,0,False)]:
 r=dict(common,compute_units=10000,compute_upper_bound=10000,compute_debited=10000-refund,actual_compute_units=actual,compute_refunded=refund,completion_proven=proven,action_units=0,event_units=0,state=state,committed_plan_id=None)
 es=[e.message for e in Draft202012Validator(rs,format_checker=FormatChecker()).iter_errors(r)]
 if es:errors.append([name,es])
 full.append({'case':name,'record':r,'schema_errors':es})
bad_e1=dict(full[0]['record'],action_units=1)
e1_action_rejected=bool(list(Draft202012Validator(rs).iter_errors(bad_e1)))
if not e1_action_rejected:errors.append(['E1','action allocation accepted before interpreter'])
cs=json.loads((root/'schemas/evaluation_commit.entity.schema.json').read_text());zero={k:sample(cs['properties'][k],k) for k in cs['required']};zero.update(status='STOPPED',reservation_id=None,actual_units=0,committed_intents=0,plan_id=None)
es=[e.message for e in Draft202012Validator(cs,format_checker=FormatChecker()).iter_errors(zero)]
if es:errors.append(['zero_budget',es])
zero_negative=dict(zero,status='MATCH');neg_rejected=bool(list(Draft202012Validator(cs).iter_errors(zero_negative)))
if not neg_rejected:errors.append(['zero_budget','NULL reservation MATCH accepted'])
ns=ips['IP-notice-suppression.write.v1'];nf={w['field']:w['assignment'] for w in ns['writes']}
for f in ['last_accepted_at','next_eligible_at']:
 if f not in nf:errors.append(['notice','missing rolling field',f])
# Both finite boundary cases exercise the selected rolling predicate; they are
# arithmetic protocol vectors, not execution of a scheduler implementation.
from datetime import datetime,timedelta,timezone
accepted=datetime(2026,11,28,23,59,tzinfo=timezone.utc);eligible=accepted+timedelta(seconds=86400);midnight=accepted+timedelta(minutes=2)
rolling={'accepted':accepted.isoformat(),'next_eligible':eligible.isoformat(),'next_day_0001_denied':midnight<eligible,'at_24h_accepted':eligible>=eligible,'writer_transaction':ns['transaction']}
if not rolling['next_day_0001_denied']:errors.append(['rolling','midnight reopened'])
report={'scope':'SOURCE_WRITER_AND_FINITE_FULL_SCHEMA_REPLAY_DOCUMENTARY_ONLY','s5_source':'72a3b22c875ca9cb9267df55b41933c11cbd9eb6','s4_source':'6d2d6ad60631ff7bc96a93e3e0f53b43e4bebbae','s4_reconciliation_source':'2bf8cbb9a533a0acb091c08fec9721b115ad2231','current_writer_source_sha256':hashlib.sha256(ipfile.read_bytes()).hexdigest(),'state_writer_cases':cases,'phase_assignments':phase,'full_reservation_cases':full,'E1_nonzero_action_schema_rejected':e1_action_rejected,'zero_budget_commit':zero,'zero_budget_schema_errors':es,'null_reservation_MATCH_rejected':neg_rejected,'rolling_notice':rolling,'errors':errors,'runtime':'NOT_RUN'}
(ev/'STAGE_B_SOURCE_COUNTEREXAMPLE_REPLAY.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps({'writer_cases':len(cases),'original_invalid_states':sum(map(len,original.values())),'full_reservation_cases':len(full),'zero_budget_schema_valid':not es,'errors':errors},ensure_ascii=False));raise SystemExit(bool(errors))
