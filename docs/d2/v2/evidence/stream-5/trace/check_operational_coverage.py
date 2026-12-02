#!/usr/bin/env python3
"""Control-plane reference/storage integrity. Never assumes every record is SQL."""
import csv,json,sys,subprocess,re
from pathlib import Path
root=Path(sys.argv[1]if len(sys.argv)>1 else'docs/d2/v2');pin=sys.argv[2]if len(sys.argv)>2 else'6d2d6ad60631ff7bc96a93e3e0f53b43e4bebbae'
def source(n):return subprocess.check_output(['git','show',pin+':docs/d2/v2/'+n],text=True)
def read(p):
 with p.open()as f:return list(csv.DictReader(f))
def sqltables(text):
 out={}
 for m in re.finditer(r'CREATE TABLE\s+(\w+)\s*\((.*?)\n\s*\);',text,re.S):
  parts=[];depth=0;quoted=False;start=0;t=m[2]
  for i,ch in enumerate(t):
   if ch=="'":quoted=not quoted
   if not quoted:
    if ch=='(':depth+=1
    elif ch==')':depth-=1
    elif ch==','and depth==0:parts.append(t[start:i]);start=i+1
  parts.append(t[start:]);cols=set()
  for p in parts:
   z=re.match(r'\s*(\w+)\s+(?:varchar\(\d+\)|char\(\d+\)|bigint|text|jsonb|boolean|timestamptz)\s',p+' ')
   if z:cols.add(z[1])
  out[m[1]]=cols
 return out
I=json.loads(source('OPERATIONAL_INVENTORY.json'))['records'];S=json.loads(source('schemas/operational-records.schema.json'));R=read(root/'OPERATIONAL_FIELD_ACCEPTANCE_MATRIX.csv');C=read(root/'evidence/stream-5/OPERATIONAL_CODEC_FIELDS.csv');T=sqltables(source('OPERATIONAL_STORAGE.md'));actual={(r['record'],f['name']):(r,f)for r in I for f in r['fields']if f['name']!='record_type'}
external={'CustodyHead':'custody_head','CustodyEntry':'custody_entry','ExternalNonceReservation':'external_nonce_reservation','WrappedKeyMaterial':'wrapped_key_material'};sqlchecks=[];files=[]
for rec in I:
 rows=[r for r in R if r['record']==rec['record']];cls=rows[0]['storage_class']
 if cls=='SIGNED_MOUNTED_DESCRIPTOR_OR_IMMUTABLE_EXTERNAL_FILE':files.append(rec['record']);continue
 table=external.get(rec['record'],rec['table']);expected={f['name']for f in rec['fields']if f['name']!='record_type'};sqlchecks.append({'record':rec['record'],'table':table,'equal':T.get(table)==expected,'missing':sorted(expected-T.get(table,set())),'extra':sorted(T.get(table,set())-expected)})
BI=json.loads(source('BYOB_INVENTORY.json'))['records'];BS=json.loads(source('schemas/custody-records.schema.json'));BR=read(root/'CUSTODY_FIELD_ACCEPTANCE_MATRIX.csv');BT=sqltables(source('BYOB_STORAGE.md'));ba={(r['name'],n):r for r in BI for n in r['fields']}
checks={'unique_operational_ids':len(R)==len({r['operational_field_id']for r in R}),'exact_material_inventory_set':set(actual)=={(r['record'],r['field'])for r in R},'ops_constraints_equal':all(json.loads(r['actual_constraints_json'])==S['$defs'][r['record']]['properties'][r['field']]for r in R),'explicit_sql_record_field_sets':all(c['equal']for c in sqlchecks),'codec_constant_refs_exact':len(C)==len(I)and all(S['$defs'][c['record']]['properties'][c['field']]=={'const':c['source_value']}for c in C),'source_pins_exact':all(r['source_commit']==pin for r in R+C+BR),'exact_byob_material_set':set(ba)=={(r['record'],r['field'])for r in BR},'byob_constraints_equal':all(json.loads(r['actual_constraints_json'])==BS['$defs'][r['record']]['properties'][r['field']]for r in BR),'byob_DDL_fields_exact':all(BT.get(r['table'])==set(r['fields'])for r in BI),'no_fictitious_byob_codec_field':all('record_type'not in BS['$defs'][r['name']]['properties']for r in BI)}
result={'source_commit':pin,'scope':'MIXED_APP_SQL_EXTERNAL_SQL_SIGNED_FILE_CODEC_AND_CANDIDATE_CUSTODY_REFERENCE_INTEGRITY_NOT_SEMANTIC_OR_RUNTIME_CLOSURE','counts':{'operational_records':len(I),'operational_material_fields':len(R),'operational_codec_fields':len(C),'signed_file_records':len(files),'byob_candidate_records':len(BI),'byob_material_fields':len(BR),'byob_codec_fields':0},'checks':checks,'SQL_record_checks':sqlchecks,'non_SQL_records_with_explicit_file_storage':files,'passed':all(checks.values()),'source_expression_remaining':[r['operational_field_id']for r in R if r['verification_state']=='EXACT_TRANSITION_VALUE_RULE_REQUIRES_EXPLICIT_SOURCE'],'runtime':'NOT_RUN','SQL_execution':'NOT_RUN'}
print(json.dumps(result,indent=2));sys.exit(0 if result['passed']else 1)
