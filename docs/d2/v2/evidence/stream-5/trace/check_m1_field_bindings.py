#!/usr/bin/env python3
"""M1 finite literal identity/type/DDL/source-ref review; never semantic closure."""
import csv,json,pathlib,re,hashlib,sys
root=pathlib.Path(sys.argv[1]if len(sys.argv)>1 else '/tmp/s5-m1-fdaed34');out=pathlib.Path('docs/d2/v2');pin='fdaed342252a3ea2b382304b9e1ba84c1c9fbb54'
def rows(p):return list(csv.DictReader(open(p)))
def load(p):return json.load(open(root/p))
def ptr(ref):
 path,_,pointer=ref.partition('#');o=load(path)
 if pointer:
  for part in pointer.lstrip('/').split('/'):o=o[part.replace('~1','/').replace('~0','~')]
 return o
T={x['transition_id']for x in rows(root/'STATE_TRANSITIONS.csv')};D=rows(root/'DATA_DICTIONARY.csv');M=rows(out/'FIELD_ACCEPTANCE_MATRIX.csv');B=rows(pathlib.Path('docs/d2/v1/FIELD_ACCEPTANCE_MATRIX.csv'));L=rows(out/'evidence/stream-5/M1_FIELD_IDENTITY_LEDGER.csv');P={p['protocol_id']:p for p in load('INTERNAL_PROTOCOLS.json')['protocols']};ops=load('COMMAND_CATALOG.json')['operations'];ops={p.get('operation_id',p.get('id'))for p in ops};manifest=load('SOURCE_MANIFEST.json');errors=[]
for f in manifest['files']:
 p=root/f['path']
 if not p.exists()or hashlib.sha256(p.read_bytes()).hexdigest()!=f['sha256']:errors.append({'kind':'source_manifest_mismatch','path':f['path']})
byid={r['field_acceptance_id']:r for r in M};ledger_by_id={r['field_acceptance_id']:r for r in L};current=[r for r in M if r['m1_identity_disposition']!='HISTORICAL_LITERAL_FIELD_ABSENT_NO_REBIND'];keys={(r['entity'],r['field'])for r in current};dkeys={(r['entity'],r['field'])for r in D}
for b in B:
 r=byid.get(b['field_acceptance_id'])
 if not r or (r['entity'],r['field'])!=(b['entity'],b['field']):errors.append({'kind':'baseline_literal_identity_changed','id':b['field_acceptance_id']})
for b in B:
 l=ledger_by_id.get(b['field_acceptance_id'],{})
 for col in ['entity','field','schema_pointer','actual_constraints']:
  if l.get('baseline_'+col)!=b[col]:errors.append({'kind':'baseline_ledger_changed','id':b['field_acceptance_id'],'column':col})
for l in L:
 if l['previous_entity'] and (l['previous_entity'],l['previous_field'])!=(l['m1_entity'],l['m1_field']):errors.append({'kind':'prior1120_rebound','id':l['field_acceptance_id']})
for id in ['FIELD-263','FIELD-264']:
 b=next(x for x in B if x['field_acceptance_id']==id);r=byid[id]
 if r['schema_pointer']!=b['schema_pointer']or r['m1_identity_disposition']!='HISTORICAL_LITERAL_FIELD_ABSENT_NO_REBIND' or int(r['executed_schema_cases']):errors.append({'kind':'historical_mismatch_rebound','id':id})
sql=(root/'09_DATA.md').read_text();tables={};tabletext={}
for m in re.finditer(r'CREATE TABLE\s+(\w+)\s*\((.*?)\n\);',sql,re.S):
 fields={};tabletext[m[1]]=m[2]
 for line in m[2].splitlines():
  z=re.match(r'\s*(\w+)\s+(varchar\(\d+\)|bigint|integer|text|boolean|jsonb|timestamptz)(.*)',line)
  if z:fields[z[1]]={'sql_type':z[2],'nullable':'NOT NULL'not in z[3]}
 tables[m[1]]=fields
for m in re.finditer(r'ALTER TABLE\s+(\w+)\s+ADD COLUMN\s+(\w+)\s+(varchar\(\d+\)|bigint|integer|text|boolean|jsonb|timestamptz)([^;]*);',sql):tables.setdefault(m[1],{})[m[2]]={'sql_type':m[3],'nullable':'NOT NULL'not in m[4]}
Mkey={(r['entity'],r['field']):r for r in current};report=[]
for d in D:
 key=(d['entity'],d['field']);r=Mkey.get(key);p=P.get(d['protocol_id']);ee=[]
 if not r:errors.append({'kind':'missing_matrix_field','field':key});continue
 try:s=ptr(d['schema_pointer'])
 except Exception as ex:ee.append('UNRESOLVED_SCHEMA_POINTER');s=None
 if s is not None and (json.loads(r['actual_constraints'])!=s or json.loads(r['m1_schema_constraints_json'])!=s):ee.append('CONSTRAINTS_DIFFER')
 if not p:ee.append('MISSING_WRITER_PROTOCOL');w=None
 else:
  ws=[w for w in p['writes']if w['field']==d['field']];w=ws[0]if len(ws)==1 else None
  if not w:ee.append('WRITER_COUNT_NOT_ONE')
  else:
   for k in ['schema_pointer','sql_type','nullable']:
    if w[k]!=(d[k]if k!='nullable'else d[k]=='True'):ee.append('WRITER_DICTIONARY_'+k)
   if r['current_protocol_assignment']!=w['assignment']:ee.append('ASSIGNMENT_DIFFER')
  for ref in [p['request_schema'],p['result_schema']]:
   try:ptr(ref)
   except Exception:ee.append('UNRESOLVED_IP_DTO')
 if tables.get(d['entity'],{}).get(d['field'])!={'sql_type':d['sql_type'],'nullable':d['nullable']=='True'}:ee.append('DDL_TYPE_NULL_DIFFER')
 for st in re.findall(r'ST-\d+',d['transition']):
  if st not in T:ee.append('UNRESOLVED_DECLARED_TRANSITION_'+st)
 if d['acceptance'].split(';')!=json.loads(r['m1_acceptance_refs_json']):ee.append('ACCEPTANCE_REFERENCE_DIFFER')
 errors.extend({'field':'.'.join(key),'kind':x}for x in ee)
 report.append({'field_acceptance_id':r['field_acceptance_id'],'entity_field':'.'.join(key),'protocol_id':d['protocol_id'],'binding_disposition':'EXACT_TYPED_REFERENCES_RESOLVED_NOT_SEMANTIC_PROOF'if not ee else 'EXACT_BINDING_DEFECT','defects':ee,'literal_assignment':(w or{}).get('assignment'),'calculation_authority_review':'OUTSIDE_BOUNDED_CHECK; literal assignment retained, no inference from type/pointer','acceptance_refs':d['acceptance'].split(';'),'declared_transition_text':d['transition'],'exact_ST_refs':re.findall(r'ST-\d+',d['transition']),'transition_scope':'Exact ST references resolve; narrative lifecycle/append/CAS labels remain source prose, not invented ST edges or execution'})
entity_schema_keys={(q.name.removesuffix('.entity.schema.json'),field)for q in (root/'schemas').glob('*.entity.schema.json')for field in json.load(open(q)).get('properties',{})}
if entity_schema_keys!=dkeys:errors.append({'kind':'ENTITY_SCHEMA_AUTHORITATIVE_FIELD_SET_DIFFER','dictionary_only':sorted(dkeys-entity_schema_keys),'schema_only':sorted(entity_schema_keys-dkeys)})
ddlkeys={(e,f)for e,v in tables.items()for f in v}
if ddlkeys!=dkeys:errors.append({'kind':'DDL_FIELD_SET_DIFFER','dictionary_only':sorted(dkeys-ddlkeys),'DDL_only':sorted(ddlkeys-dkeys)})
execution_report=out/'evidence/stream-5/M1_FIELD_VALIDATION.json'
if execution_report.exists():
 er=json.load(open(execution_report));fx=out/'examples/M1_FIELD_VECTORS.json';fr={x['id']:x for x in json.load(open(fx))}
 if hashlib.sha256(fx.read_bytes()).hexdigest()!=er['fixture_sha256']:errors.append({'kind':'executed_fixture_hash_differ'})
 for r in current:
  f=fr.get(r['field_acceptance_id'])
  if not f or (f['entity'],f['field'])!=(r['entity'],r['field'])or len(f['tests'])!=int(r['executed_schema_cases']):errors.append({'kind':'executed_case_identity_or_count_differ','id':r['field_acceptance_id']})
checks={'baseline630_literal_identity':all((byid[b['field_acceptance_id']]['entity'],byid[b['field_acceptance_id']]['field'])==(b['entity'],b['field'])for b in B),'unique_ids':len(byid)==len(M),'exact_current_dictionary':keys==dkeys and len(current)==len(D),'ledger_exact_ids':{r['field_acceptance_id']for r in L}==set(byid),'entity_schema_all_properties_exact_dictionary':entity_schema_keys==dkeys,'source_manifest609':len(manifest['files'])==609 and manifest['sources']==[pin],'new_ids_above1120':all(int(r['field_acceptance_id'].split('-')[1])>1120 for r in current if r['m1_identity_disposition']=='NEW_EXACT_FIELD_APPENDED')}
result={'source_commit':pin,'source_root':str(root),'scope':'BOUNDED_LITERAL_IDENTITY_SCHEMA_IP_DDL_REFERENCES_NOT_CALCULATION_AUTHORITY_REACHABILITY_CAS_RUNTIME_OR_105_FEATURE_REVIEW','counts':{'API_operations':len(ops),'IPs':len(P),'entities':len({d['entity']for d in D}),'dictionary_fields':len(D),'matrix_ids':len(M),'baseline_ids':len(B),'historical_literal_mismatches':2,'new_ids_after1120':sum(r['m1_identity_disposition']=='NEW_EXACT_FIELD_APPENDED'for r in M)},'checks':checks,'errors':errors,'passed':all(checks.values())and not errors,'fields':report,'runtime':'NOT_RUN','SQL_execution':'NOT_RUN','finite_schema_execution':'Separate M1 examples report, not performed by this checker','acceptance_reference_scope':'M1_FIELD_ACCEPTANCE_REFERENCES classifies44 A norm IDs versus22 audit/chief/review labels; neither pointer presence nor label presence is execution evidence'}
print(json.dumps(result,ensure_ascii=False,indent=2));sys.exit(0 if result['passed']else 1)
