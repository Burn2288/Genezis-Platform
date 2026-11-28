#!/usr/bin/env python3
"""Bind an actually completed source-pinned M1 field report, never inherited counts."""
import csv,json,pathlib,hashlib,sys
p=pathlib.Path('docs/d2/v2');report=pathlib.Path(sys.argv[1]);fixture=pathlib.Path(sys.argv[2]);checker=pathlib.Path(sys.argv[3]);d=json.load(open(report));pin='fdaed342252a3ea2b382304b9e1ba84c1c9fbb54'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
assert d['source_set']==[pin],d['source_set'];assert sha(fixture)==d['fixture_sha256'];assert sha(checker)==d['checker_sha256'];assert d['counts'].get('actual_dictionary_fields',d['counts'].get('fields'))==1259
fields={x['id']:x for x in d['fields']};assert len(fields)==1259
fixture_rows=json.load(open(fixture));assert isinstance(fixture_rows,list);fixture_index={x['id']:i for i,x in enumerate(fixture_rows)};assert set(fixture_index)==set(fields)
generation=json.load(open(p/'evidence/stream-5/M1_PRODUCT_GENERATION.json'));assert generation['source_sha']==pin
gaps={}
for g in generation['full_positive_context_gaps']:gaps.setdefault(g['field_id'],[]).append(g)
path=p/'FIELD_ACCEPTANCE_MATRIX.csv';rows=list(csv.DictReader(open(path)));n=0
for r in rows:r['m1_supplementary_positive_context_gaps_json']=json.dumps(gaps.get(r['field_acceptance_id'],[]),ensure_ascii=False)
for r in rows:
 if r['m1_identity_disposition']=='HISTORICAL_LITERAL_FIELD_ABSENT_NO_REBIND':
  assert r['field_acceptance_id']not in fields;assert int(r['executed_schema_cases'])==0;continue
 f=fields[r['field_acceptance_id']];assert(f['entity'],f['field'])==(r['entity'],r['field']);n+=f['cases']
 r.update(executed_schema_cases=str(f['cases']),schema_case_scopes_json=json.dumps(f.get('scopes',{'FULL_ENTITY':f.get('full_entity_cases',0),'SUPPLEMENTARY_PROPERTY':f.get('supplementary_property_cases',0)})),unexercised_boundary_keywords_json=json.dumps(f.get('unexercised_boundary_keywords',[])),schema_fixture_sha256=d['fixture_sha256'],schema_checker_sha256=d['checker_sha256'],schema_conformance_result_sha256=d.get('conformance_result_sha256',sha(report)),schema_field_report_sha256=sha(report),schema_validation_evidence=str(report.relative_to(p)),schema_validation_source_set_json=json.dumps([pin]),schema_case_observation_match='M1_ACTUAL_FINITE_SCHEMA_REPORT_BOUND',m1_fixture_status='M1_FINITE_SCHEMA_CASES_EXECUTED_NOT_SEMANTIC_CLOSURE',verification_state='M1_TYPED_BINDING_AND_FINITE_SCHEMA_EVIDENCE_DISTINCT_FROM_SEMANTICS',current_schema_case_scope='Per-field exact contexts in schema_case_scopes_json; full-entity vs property projection explicit; unexercised keywords retained; no authority/CAS/SQL/runtime proof.',current_vector_locator=str(fixture.relative_to(p))+'#/'+str(fixture_index[r['field_acceptance_id']]))
for r in rows:
 if r['m1_identity_disposition']!='HISTORICAL_LITERAL_FIELD_ABSENT_NO_REBIND':r['vector_locator']=r['current_vector_locator']
for r in rows:
 if gaps.get(r['field_acceptance_id']):r['m1_fixture_status']='M1_EXECUTED_WITH_SUPPLEMENTARY_POSITIVE_CONTEXT_GAPS_EXPLICIT'
assert n==d['counts'].get('schema_cases',d['counts'].get('cases')),(n,d['counts'])
with open(path,'w')as f:w=csv.DictWriter(f,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
print(json.dumps({'source_commit':pin,'fields_bound':len(fields),'executed_schema_cases':n,'fixture':str(fixture),'fixture_sha256':sha(fixture),'checker':str(checker),'checker_sha256':sha(checker),'report':str(report),'report_sha256':sha(report),'semantic_scope':'NOT_ESTABLISHED_BY_SCHEMA_TESTS','runtime':'NOT_RUN'},indent=2))
