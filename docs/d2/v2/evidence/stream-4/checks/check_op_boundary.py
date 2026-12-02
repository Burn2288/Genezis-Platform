"""Read-only documentary checks. Requires jsonschema; no SQL/network/crypto execution."""
import argparse,csv,hashlib,json,sys
from pathlib import Path
from datetime import datetime
import jsonschema
import op_predicates as model
p=argparse.ArgumentParser();p.add_argument('--source',type=Path,required=True);a=p.parse_args()
r=Path(__file__).resolve().parents[3];source=a.source
load=lambda p:json.loads(p.read_text())
s=load(r/'schemas/op-security.schema.json');d=s['$defs'];v=load(r/'evidence/stream-4/OP_BOUNDARY_VECTORS.json');contracts=load(r/'OP_CONTRACTS.json')['operations'];inv=load(r/'OP_INVENTORY.json')['records'];ports=load(r/'OP_INTERNAL_PORTS.json')['ports']
def validate(n,x):jsonschema.Draft202012Validator({**d[n],'$defs':d},format_checker=jsonschema.FormatChecker()).validate(x)
def pointer(q,ptr):
 for k in ptr.lstrip('/').split('/'):q=q[k.replace('~1','/').replace('~0','~')]
 return q
refs=0
for path in (r/'schemas').glob('*.json'):
 q=load(path);jsonschema.Draft202012Validator.check_schema(q)
 def walk(z):
  global refs
  if isinstance(z,dict):
   for k,x in z.items():
    if k=='$ref' and x.startswith('#/'):pointer(q,x[1:]);refs+=1
    else:walk(x)
  elif isinstance(z,list):
   for x in z:walk(x)
 walk(q)
for x in v['complete_record_fixtures']:validate(x['name'],x['instance'])
for x in v['complete_public_envelopes']:validate(x['schema'].split('/')[-1],x['instance'])
for x in v['complete_first_migration_records']:validate(x['record'],x['instance'])
for x in contracts:jsonschema.Draft202012Validator(load(r/'schemas/op-registry-descriptor.schema.json')).validate(x['registry_descriptor'])
for e in inv:
 q=d[e['record']];assert set(q['properties'])=={f['name'] for f in e['fields']}
 for f in e['fields']:assert f['schema']==q['properties'][f['name']] and f['required']==(f['name'] in q['required'])
 assert e['writer'] and e['state_disposition']
for e in ports:
 assert e['callers'] and e['guard']
 for k in ['request_schema','result_schema','error_schema']:assert e[k].split('/')[-1] in d
model.bundle=v['login_model']['trust_bundle'];model.provider=model.bundle['providers'][0];model.challenge=v['login_model']['challenge'];model.now=datetime.fromisoformat('2026-11-28T12:00:30+00:00')
assert model.login_pred(v['login_model']['assumed_verified_assertion'])
for x in v['login_negatives']:assert not model.login_pred(x['complete_instance']),x['case']
model.now='2026-11-28T12:00:30Z'
assert model.allowed(v['execution_document_model']['positive_model'])
for x in v['execution_negative_models']:assert not model.allowed(x['complete_model']),x['case']
t=v['terminal_proof'];keys=['binding_kind','mutation_receipt_id','bound_at','identity_epoch','role_epoch','auth_generation','action_binding']
assert all(t['bound'][k]==t['expired_preserving_binding'][k] for k in keys)
assert any(t['bound'][k]!=t['invalid_clear'][k] for k in keys)
sourceops=load(source/'COMMAND_CATALOG.json')['operations'];rows=list(csv.DictReader((r/'CAPABILITY_MATRIX.csv').open()))
assert len(sourceops)==143 and len(contracts)==10 and len(rows)==143
assert {x['operation_id'] for x in rows}=={x['id'] for x in sourceops+contracts}
for row in rows:
 op=next(x for x in sourceops+contracts if x['id']==row['operation_id'])
 for k in ['request_schema','result_schema','error_schema','capability','assurance']:assert row[k]==op[k]
# CE20 imported full definitions are byte-structure identical, not similarly named substitutes.
our=load(r/'schemas/operational-records.schema.json')['$defs'];other=load(source/'schemas/custody-preparation-continuation.schema.json')['$defs']
names=['CustodyPrepareConfirmRequest','CustodyPrepareConfirmResult','CustodyVerifiedPrepareRequest','CustodyVerifiedPrepareResult','CustodyVerifiedPrepareError','GetMeVerificationAttestation','PrepareCase','PreparePhase']
for n in names:assert our[n]==other[n],n
print(json.dumps({'scope':'DOCUMENTARY_CHECKS_ONLY','result':'PASS','runtime':'NOT_RUN','SQL':'NOT_RUN','cryptographic_verification':'NOT_RUN','source_sha':'d8cd637367ebb8db611f03a4d026ace0c518b357','record_fixtures':len(v['complete_record_fixtures']),'public_envelopes':len(v['complete_public_envelopes']),'full_migration_record_snapshots':len(v['complete_first_migration_records']),'login_negative_models':len(v['login_negatives']),'execution_negative_models':len(v['execution_negative_models']),'descriptors':len(contracts),'inventory_records':len(inv),'internal_ports':len(ports),'local_schema_refs':refs,'capability_rows':len(rows),'exact_CE20_imports':len(names),'independent_review':'PENDING','canonical_OP_integration':'TEN_DESCRIPTORS_REVIEWED; COLD_GENESIS_SOURCE_JOIN_OPEN'},indent=2))
