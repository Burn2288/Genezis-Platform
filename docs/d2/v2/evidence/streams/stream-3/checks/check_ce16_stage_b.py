"""Complete-instance documentary checks; no product handlers or provider calls."""
import json,copy,sys
from pathlib import Path
from datetime import datetime
from urllib.parse import urlparse,unquote
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
# The environment may omit optional RFC3339 dependencies; enforce UTC calendar validity explicitly.
format_checker=FormatChecker()
@format_checker.checks('date-time',raises=(ValueError,TypeError))
def utc_datetime(value):
 if not isinstance(value,str):return True
 if not value.endswith('Z'):return False
 datetime.fromisoformat(value[:-1]+'+00:00');return True
root=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2').resolve();outdir=root/'evidence/streams/stream-3'
def retrieve(uri):
 u=urlparse(uri);p=Path(unquote(u.path)).resolve()
 if u.scheme not in ('','file') or not p.is_relative_to(root):raise ValueError('local schema only')
 return Resource.from_contents(json.loads(p.read_text()),default_specification=DRAFT202012)
registry=Registry(retrieve=retrieve)
for p in (root/'schemas').glob('*.json'):
 s=json.loads(p.read_text());registry=registry.with_resource(p.as_uri(),Resource.from_contents(s,default_specification=DRAFT202012))
base=json.loads((outdir/'FULL_STATE_RECORD_VALIDATION.json').read_text());records={x['entity']:x['fixture'] for x in base['entity_cases']};checks=[]
def check(label,entity,record,expected=True,predicate=None):
 p=root/'schemas'/(entity+'.entity.schema.json');s=json.loads(p.read_text());s['$id']=p.as_uri();errors=[e.message for e in Draft202012Validator(s,registry=registry,format_checker=format_checker).iter_errors(record)];valid=not errors and (predicate(record) if predicate else True)
 checks.append(dict(case=label,entity=entity,fixture=record,expected_valid=expected,actual_valid=valid,errors=errors,check_kind='FULL_RECORD_SCHEMA_AND_DECLARED_PREDICATE' if predicate else 'FULL_RECORD_SCHEMA'))
def sample(ent,**kw):r=copy.deepcopy(records[ent]);r.update(kw);return r
# E1 upper bound is durable before any work; E2 proven completion and R uncertainty settle the original hold.
def accounting(r):
 return r['compute_units']==r['compute_upper_bound'] and r['compute_debited']==r['compute_upper_bound']-r['compute_refunded'] and (r['completion_proven'] and r['actual_compute_units']==r['compute_debited'] or not r['completion_proven'] and r['actual_compute_units'] is None and r['compute_refunded']==0)
e1=sample('evaluation_reservation',state='RESERVED',compute_units=10000,compute_upper_bound=10000,compute_debited=10000,compute_refunded=0,actual_compute_units=None,completion_proven=False,committed_plan_id=None,action_units=0,event_units=0)
check('E1 durable10000 prehold zeroactions','evaluation_reservation',e1,predicate=accounting)
e2=copy.deepcopy(e1);e2.update(state='COMMITTED',actual_compute_units=300,compute_debited=300,compute_refunded=9700,completion_proven=True,committed_plan_id='plan1',action_units=1,event_units=1)
check('E2 proven300 refund9700 wholeplan','evaluation_reservation',e2,predicate=accounting)
r=copy.deepcopy(e1);r['state']='COMMITTED';check('R ambiguous full10000 burn no rerun','evaluation_reservation',r,predicate=accounting)
bad=copy.deepcopy(r);bad.update(compute_debited=0,compute_refunded=10000);check('R leaseexpiry cannot refund','evaluation_reservation',bad,False,accounting)
zero=sample('evaluation_commit',reservation_id=None,status='STOPPED',actual_units=0,committed_intents=0,plan_id=None);check('precompute insufficient capacity no reservation zero charge','evaluation_commit',zero)
bad=copy.deepcopy(zero);bad['committed_intents']=1;check('nullreservation cannot allocate action','evaluation_commit',bad,False)
# Complete terminal/intake/receipt and immutable cryptographic history records.
for state in ['PENDING_VALIDATION','VERIFYING','VERIFIED','REJECTED','RETRYABLE_VALIDATION','EXPIRED','REVOKED']:
 c=next(x['fixture'] for x in base['transition_cases'] if x.get('entity')=='custody_intake' and x.get('target_state')==state);check('custody workflow '+state,'custody_intake',copy.deepcopy(c))
for state in ['ISSUED','CONSUMED','EXPIRED','REVOKED']:
 c=next(x['fixture'] for x in base['transition_cases'] if x.get('entity')=='custody_receipt' and x.get('target_state')==state);check('custody receipt '+state,'custody_receipt',copy.deepcopy(c))
bad=sample('custody_intake',state='VERIFIED',receipt_id=None,credential_id=None,verified_bot_id=None);check('no VERIFIED without published refs','custody_intake',bad,False)
bad=sample('sealed_credential',aead_nonce='short');check('nonce wrong width','sealed_credential',bad,False)
# Quotas are mode/generation-scoped; schema boundaries and admission guard are distinct evidence.
m=sample('protection_mode',id='mode1',state='ACTIVE',generation=1,fact_count=1000,current_minute_fact_count=100,coverage='LIMITED');check('quota boundary durable LIMITED1000and100','protection_mode',m)
for field,n in [('fact_count',1001),('current_minute_fact_count',101)]:
 bad=copy.deepcopy(m);bad[field]=n;check('quota rejects '+field,'protection_mode',bad,False)
def eligible(r,generation,now):return r['state']=='ACTIVE' and r['generation']==generation and now<r['expires_at'] and r['fact_count']<1000 and r['current_minute_fact_count']<100
for label,mode,gen,now,expected in [('stopped generation denied',sample('protection_mode',state='STOPPED'),1,'2026-11-28T20:01:00Z',False),('restart oldgeneration denied',sample('protection_mode',state='ACTIVE',generation=2),1,'2026-11-28T20:01:00Z',False),('restart currentgeneration accepted',sample('protection_mode',state='ACTIVE',generation=2),2,'2026-11-28T20:01:00Z',True),('exclusive expiry denies',sample('protection_mode',state='ACTIVE'),1,'2026-11-28T20:15:00Z',False),('quota1001st nointent',m,1,'2026-11-28T20:01:00Z',False)]:
 check(label,'protection_mode',mode,expected,lambda r,g=gen,n=now:eligible(r,g,n))
# Rolling admission does not reset at midnight; FLOOD and PROTECTION retain independent kind keys.
for kind in ['FLOOD','PROTECTION']:
 notice=sample('notice_suppression',notice_type=kind,last_accepted_at='2026-11-28T23:59:00Z',next_eligible_at='2026-11-29T23:59:00Z',expires_at='2026-12-05T23:59:00Z',utc_date='2026-11-28')
 for when,expected in [('2026-11-29T00:01:00Z',False),('2026-11-29T23:58:59Z',False),('2026-11-29T23:59:00Z',True)]:check(kind+' rolling boundary '+when,'notice_suppression',copy.deepcopy(notice),expected,lambda r,t=when:t>=r['next_eligible_at'])
# Complete status outputs expose workflow and receipt as distinct state/version targets.
ops={o['id']:o for o in json.loads((root/'COMMAND_CATALOG.json').read_text())['operations']};op=ops['CR-01.custody.status.v1'];sp=root/op['result_schema'].split('#')[0];doc=json.loads(sp.read_text());s=doc['$defs']['result'];s=copy.deepcopy(s);s['$id']=sp.as_uri()
for state in ['PENDING_VALIDATION','VERIFYING','VERIFIED','REJECTED','RETRYABLE_VALIDATION','EXPIRED','REVOKED']:
 v=copy.deepcopy(op['examples']['valid_result']);b=v['result'];b.update(state=state,intake_request_id='request1',intake_version=2,custody_receipt_id=None,receipt_version=None,receipt_state=None,bot_identity=None,credential_version=None)
 if state=='VERIFIED':b.update(custody_receipt_id='custody1',receipt_version=1,receipt_state='ISSUED',bot_identity={'bot_id':'bot1','username':None},credential_version=2,receipt_usable=False,readiness='EXTERNAL_CONFIRMATION_PENDING')
 if state in ['REJECTED','EXPIRED','REVOKED']:b.update(receipt_usable=False,readiness='TERMINAL')
 errs=[e.message for e in Draft202012Validator(s,registry=registry,format_checker=format_checker).iter_errors(v)];checks.append(dict(case='safe public status '+state,operation_id=op['id'],fixture=v,expected_valid=True,actual_valid=not errs,errors=errs,check_kind='FULL_PUBLIC_STATUS_SCHEMA'))
for receipt_state in ['ISSUED','CONSUMED','EXPIRED','REVOKED']:
 v=copy.deepcopy(op['examples']['valid_result']);v['result'].update(state='VERIFIED',intake_request_id='request1',intake_version=3,custody_receipt_id='custody1',receipt_version=1 if receipt_state=='ISSUED' else 2,receipt_state=receipt_state,bot_identity={'bot_id':'bot1','username':None},credential_version=2,receipt_usable=False,readiness='EXTERNAL_CONFIRMATION_PENDING' if receipt_state=='ISSUED' else 'TERMINAL')
 errs=[e.message for e in Draft202012Validator(s,registry=registry,format_checker=format_checker).iter_errors(v)];checks.append(dict(case='verified workflow independent receipt '+receipt_state,operation_id=op['id'],fixture=v,expected_valid=True,actual_valid=not errs,errors=errs,check_kind='FULL_PUBLIC_STATUS_SCHEMA'))
result={'scope':'DOCUMENTARY_SCHEMA_AND_EXPLICIT_CONTRACT_PREDICATES_NOT_RUNTIME','resolver':'local Registry + FormatChecker','checks':checks,'summary':{'cases':len(checks),'pass':sum(x['expected_valid']==x['actual_valid'] for x in checks),'fail':sum(x['expected_valid']!=x['actual_valid'] for x in checks)},'limitation':'Guard predicates are finite documentary examples, not execution of database CAS, lease, encryption, getMe or product evaluator.'};(outdir/'CE16_STAGE_B_STATE_VECTORS.json').write_text(json.dumps(result,indent=2)+'\n');print(result['summary']);raise SystemExit(1 if result['summary']['fail'] else 0)
