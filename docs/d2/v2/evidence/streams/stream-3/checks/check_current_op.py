"""Read-only documentary checks. Requires jsonschema; no SQL/network/crypto execution."""
import argparse,csv,hashlib,json,sys
from pathlib import Path
from datetime import datetime
import jsonschema
from referencing import Registry, Resource
from referencing.jsonschema import DRAFT202012
sys.path.insert(0,str(Path(__file__).resolve().parents[4]/"evidence/stream-4/checks"))
sys.dont_write_bytecode=True
import op_predicates as model

r=Path(__file__).resolve().parents[4]
load=lambda p:json.loads(p.read_text())
s=load(r/'schemas/op-security.schema.json');d=s['$defs'];v=load(r/'evidence/stream-4/OP_BOUNDARY_VECTORS.json');contracts=load(r/'OP_CONTRACTS.json')['operations'];inv=load(r/'OP_INVENTORY.json')['records'];ports=load(r/'OP_INTERNAL_PORTS.json')['ports']
# Closed local registry resolves newly introduced native relative refs without IO.
registry=Registry()
for path in (r/'schemas').glob('*.json'):
 schema=load(path);schema['$id']=path.resolve().as_uri()
 registry=registry.with_resource(path.resolve().as_uri(),Resource.from_contents(schema,default_specification=DRAFT202012))
def validate(n,x):jsonschema.Draft202012Validator({'$ref':(r/'schemas/op-security.schema.json').resolve().as_uri()+'#/$defs/'+n},registry=registry,format_checker=jsonschema.FormatChecker()).validate(x)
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
 q=d[e['record']]
 if e['record']=='OpAuthFdEnvelope':
  assert e['fields_apply_to']=='ConfigMigrateFdEnvelope unchanged migration-only arm'
  assert [v['$ref'] for v in q['oneOf']]==['#/$defs/ConfigMigrateFdEnvelope','op-config-native.schema.json#/$defs/ConfigNativeFdEnvelope','op-config-native.schema.json#/$defs/ReleaseSwitchFdEnvelope']
  assert e['codec_variants']==['schemas/op-security.schema.json#/$defs/ConfigMigrateFdEnvelope','schemas/op-config-native.schema.json#/$defs/ConfigNativeFdEnvelope','schemas/op-config-native.schema.json#/$defs/ReleaseSwitchFdEnvelope']
  q=d['ConfigMigrateFdEnvelope']
 assert set(q['properties'])=={f['name'] for f in e['fields']}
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

current=load(r/'COMMAND_CATALOG.json')['operations'];by={x['id']:x for x in current};rows=list(csv.DictReader((r/'CAPABILITY_MATRIX.csv').open()))
assert len(rows)==len(current) and {x['operation_id'] for x in rows}==set(by)
for x in contracts:
 actual=by[x['id']]
 assert actual['ordinary_readiness_ref']=='INTERNAL_PROTOCOLS.json#/ordinary_readiness_guard'
 assert {k:v for k,v in actual.items() if k!='ordinary_readiness_ref'}==x,('exact OP upstream descriptor changed',x['id'])
for row in rows:
 for k in ['request_schema','result_schema','error_schema','assurance']:assert row[k]==by[row['operation_id']][k]
 expected_capability=by[row['operation_id']]['capability']
 if row['operation_id']=='CR-01.settings.update.v1':expected_capability+='; DETECTOR_EXCEPTIONS additionally rule.publish on actual resource'
 assert row['capability']==expected_capability
report={'scope':'CURRENT_OP_SHAPES_INVENTORY_PORTS_AND_FINITE_SOURCE_PREDICATES_NOT_RUNTIME','upstream':'b32429d07bd99ed9bd5a1184bd885f2258651f5c','record_fixtures':len(v['complete_record_fixtures']),'public_envelopes':len(v['complete_public_envelopes']),'first_migration_snapshots':len(v['complete_first_migration_records']),'login_negative_models':len(v['login_negatives']),'execution_negative_models':len(v['execution_negative_models']),'operational_records':len(inv),'operational_ports':len(ports),'exact_catalog_descriptors':len(contracts),'current_capability_rows':len(rows),'errors':[],'runtime':'NOT_RUN','sql':'NOT_RUN','cryptographic_verification':'NOT_RUN'}
(r/'evidence/streams/stream-3/PERSONAL_OP_CURRENT_CHECK.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
