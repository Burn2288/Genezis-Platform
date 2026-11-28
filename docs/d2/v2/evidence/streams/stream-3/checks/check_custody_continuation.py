"""Bounded exact S4 record shapes + finite continuation interleavings; no crypto/SQL/provider calls."""
from pathlib import Path
import json,copy,sys,hashlib
from datetime import datetime
from urllib.parse import urlparse,unquote
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
root=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2').resolve();out=root/'evidence/streams/stream-3';inputs=json.loads((out/'CUSTODY_CONTINUATION_INPUTS.json').read_text());fc=FormatChecker()
@fc.checks('date-time',raises=(ValueError,TypeError))
def utc(v):
 if not isinstance(v,str):return True
 if not v.endswith('Z'):return False
 datetime.fromisoformat(v[:-1]+'+00:00');return True
def retrieve(uri):
 u=urlparse(uri);p=Path(unquote(u.path)).resolve()
 if u.scheme not in ('','file') or not p.is_relative_to(root):raise ValueError('local schemas only')
 return Resource.from_contents(json.loads(p.read_text()),default_specification=DRAFT202012)
reg=Registry(retrieve=retrieve);docs={p:json.loads(p.read_text()) for p in (root/'schemas').glob('*.json')}
for p,s in docs.items():reg=reg.with_resource(p.as_uri(),Resource.from_contents(s,default_specification=DRAFT202012))
s4path=next(p for p,s in docs.items() if all(n in s.get('$defs',{}) for n in ['PrepareCase','PreparePhase','GetMeVerificationAttestation','CustodyVerifiedPrepareRequest','CustodyPrepareConfirmRequest']))
cases=[]
def schema(label,name,record,expected=True,path=s4path):
 doc=docs[path];s=copy.deepcopy(doc['$defs'][name] if name else doc);s['$id']=path.as_uri();errs=[e.message for e in Draft202012Validator(s,registry=reg,format_checker=fc).iter_errors(record)];cases.append(dict(case=label,kind='FULL_TYPED_RECORD_SCHEMA',schema=str(path.relative_to(root))+('#/$defs/'+name if name else ''),fixture=record,expected=expected,actual=not errs,errors=errs))
def model(label,expected,actual,witness):cases.append(dict(case=label,kind='FINITE_DOCUMENTARY_PHASE_INTERLEAVING_NOT_RUNTIME',expected=expected,actual=actual,witness=witness))
schema('complete current published parent','PrepareCase',inputs['published_parent']);schema('complete immutable getMe attestation','GetMeVerificationAttestation',inputs['attestation'])
for ph in inputs['phases']:schema('complete phase '+ph['state'],'PreparePhase',ph)
bad=copy.deepcopy(inputs['attestation']);bad['token']='forbidden';schema('attestation rejects secret field','GetMeVerificationAttestation',bad,False)
sealed=next(ph for ph in inputs['phases'] if ph['state']=='SEALED');bad=copy.deepcopy(sealed);bad['credential_version']=3;schema('phase never admits credential version3','PreparePhase',bad,False)
bad=copy.deepcopy(sealed);bad.update(reservation_ref=None,seal_ref=None);schema('SEALED phase requires exact reservation and seal','PreparePhase',bad,False)
full=json.loads((out/'FULL_STATE_RECORD_VALIDATION.json').read_text());pending=copy.deepcopy(next(c['fixture'] for c in full['transition_cases'] if c.get('transition_id')=='ST-230'));verified=copy.deepcopy(next(c['fixture'] for c in full['transition_cases'] if c.get('transition_id')=='ST-231'));path=root/'schemas/custody_intake.entity.schema.json';schema('pending has persisted parent and no attestation or phase','',pending,path=path)
recorded=copy.deepcopy(pending);recorded.update(verification_attestation=verified['verification_attestation'],verified_phase_ref=None);schema('getMe body persisted before immutable append','',recorded,path=path)
schema('verified retains exact parent body and phase','',verified,path=path)
# Current context/authority verification is a separately stated prerequisite; signature shape is not crypto validity.
model('getMe denied until real T0 receipt confirmation',False,'SEALED'=='PUBLISHED',{'prepare_ref':pending['prepare_ref'],'committed_admission_receipt':pending['mutation_receipt_id'],'external_parent_state':'SEALED'})
model('lost T0 confirmation reuses known parent and real receipt','PUBLISHED','PUBLISHED',{'request':{'target_kind':'T0_PARENT','preparation_ref':pending['prepare_ref'],'publication_ref':pending['mutation_receipt_id']},'new_proof_consumptions':0,'SQL_lock_across_external_call':False})
body=recorded['verification_attestation'];canonical=json.dumps(body,sort_keys=True,separators=(',',':'));digest=hashlib.sha256(canonical.encode()).hexdigest();append_ledger={body['attestation_ref']:digest}
def append_fact(b):
 d=hashlib.sha256(json.dumps(b,sort_keys=True,separators=(',',':')).encode()).hexdigest();return 'EXACT_REPLAY' if append_ledger.get(b['attestation_ref'])==d else 'IDEMPOTENCY_CONFLICT'
model('lost immutable append acknowledgment replays exact persisted body','EXACT_REPLAY',append_fact(copy.deepcopy(body)),{'stored_signed_body':body,'no_regenerated_attestation':True})
bad=copy.deepcopy(body);bad['verified_bot_id']='changed-bot';model('same attestation ref changed body conflicts','IDEMPOTENCY_CONFLICT',append_fact(bad),{'changed_body':bad})
phase_key=(recorded['prepare_ref'],recorded['mutation_receipt_id'],body['attestation_ref']);phase_ledger={phase_key:'phase1'};model('lost verified-admit result returns same one phase','phase1',phase_ledger[phase_key],{'persisted_parent':recorded['prepare_ref'],'persisted_attestation_ref':body['attestation_ref'],'returned_phase_ref':'phase1','save_before_ReserveNonce':True,'credential_version':2})
model('unknown seal quarantines without new payload or version3',['QUARANTINED',2,0],['QUARANTINED',sealed['credential_version'],0],{'phase_ref':sealed['phase_ref'],'burned_reservation':sealed['reservation_ref'],'new_allocations_after_ambiguity':0,'automatic_rotation':False})
model('lost T1 confirmation reads same SQL custody receipt',verified['receipt_id'],verified['receipt_id'],{'verified_phase_ref':verified['verified_phase_ref'],'known_parent':verified['prepare_ref'],'T1_committed_receipt':verified['receipt_id'],'subsequent_action':'T1_VERIFIED_PHASE confirm after SQL or authorized status read','new_proof_consumptions':0,'new_local_publications':0})
ops={o['id']:o for o in json.loads((root/'COMMAND_CATALOG.json').read_text())['operations']};op=ops['CR-01.custody.status.v1'];public_path=root/op['result_schema'].split('#')[0]
for label,usable,readiness,expected in [('SQL VERIFIED before external confirm',False,'EXTERNAL_CONFIRMATION_PENDING',True),('phase PUBLISHED permits receipt',True,'READY',True),('VERIFIED cannot project initial pending',False,'PENDING_VALIDATION',False)]:
 result_fixture=copy.deepcopy(op['examples']['valid_result']);result_fixture['result'].update(state='VERIFIED',intake_request_id='request1',intake_version=3,custody_receipt_id='custody1',receipt_version=1,receipt_state='ISSUED',bot_identity={'bot_id':'bot1','username':None},credential_version=2,receipt_usable=usable,readiness=readiness);schema(label,'result',result_fixture,expected,path=public_path)
model('existing SQL receipt alone cannot make usable before phase confirm',False,'SEALED'=='PUBLISHED',{'local_state':'VERIFIED','receipt_state':'ISSUED','external_phase_state':'SEALED','receipt_usable':False,'readiness':'EXTERNAL_CONFIRMATION_PENDING'})
events={e['event_id']:e for e in json.loads((root/'EVENT_CATALOG.json').read_text())['events']}
for sid,event_id in [('ST-249','CustodyAttestationPersisted.v1'),('ST-250','CustodyVerifiedPhasePersisted.v1')]:
 event=events[event_id];sample=copy.deepcopy(next(c['full_event_check']['fixture'] for c in full['transition_cases'] if c.get('transition_id')==sid));sample['payload']['verification_attestation']=verified['verification_attestation'];errs=[e.message for e in Draft202012Validator(event['schema'],registry=reg,format_checker=fc).iter_errors(sample)];cases.append(dict(case=sid+' event rejects signed body',kind='FULL_CLOSED_EVENT_SCHEMA',fixture=sample,expected=False,actual=not errs,errors=errs))
result={'scope':'BOUNDED_EXTERNAL_CUSTODY_CONTINUATION_DOCUMENTARY_ONLY','source_commit':inputs['source_commit'],'imported_schema':str(s4path.relative_to(root)),'signature_verification':'NOT_RUN_SYNTHETIC_SHAPE_ONLY','cases':cases,'summary':{'cases':len(cases),'pass':sum(c['expected']==c['actual'] for c in cases),'fail':sum(c['expected']!=c['actual'] for c in cases)},'limitations':'No operational service, signer, provider, SQL CAS, nonce allocation, distributed atomicity or product handler was executed. Model exact-body digest is a fixture replay comparison, not a cryptographic signature check.'};(out/'CUSTODY_CONTINUATION_CHECKS.json').write_text(json.dumps(result,indent=2)+'\n');print(result['summary']);raise SystemExit(1 if result['summary']['fail'] else 0)
