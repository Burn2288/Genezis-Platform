#!/usr/bin/env python3
"""Resolve explicit reference arrays only. This does not infer semantic mappings."""
import csv,json,sys
from pathlib import Path
v=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2');b=Path(sys.argv[2] if len(sys.argv)>2 else 'docs/d2/v1')
def read(p):
 with p.open() as f:return list(csv.DictReader(f))
ops={o['id'] for o in json.load(open(b/'COMMAND_CATALOG.json'))['operations']};ips={p['protocol_id'] for p in json.load(open(b/'INTERNAL_PROTOCOLS.json'))['protocols']};fields={x['entity']+'.'+x['field'] for x in read(b/'DATA_DICTIONARY.csv')};states={x['transition_id'] for x in read(b/'STATE_TRANSITIONS.csv')}
def pointer(ref):
 file,sep,ptr=ref.partition('#');path=b/file
 if not path.is_file():return False,'FILE_ABSENT'
 try:
  obj=json.load(open(path))
  if ptr:
   if not ptr.startswith('/'):return False,'NOT_JSON_POINTER'
   for segment in ptr[1:].split('/'):
    segment=segment.replace('~1','/').replace('~0','~');obj=obj[int(segment)] if isinstance(obj,list) else obj[segment]
  return True,'RESOLVED'
 except (KeyError,IndexError,ValueError,TypeError):return False,'POINTER_ABSENT'
rows=[]
for x in read(v/'evidence/stream-5/FEATURE_COVERAGE.csv'):
 checks=[]
 for column,domain in [('canonical_public_refs_json',ops),('canonical_internal_refs_json',ips),('canonical_storage_refs_json',fields),('canonical_transition_refs_json',states)]:
  for ref in json.loads(x[column]):checks.append({'kind':column,'ref':ref,'resolved':ref in domain})
 for ref in json.loads(x['canonical_schema_refs_json']):
  ok,reason=pointer(ref);checks.append({'kind':'canonical_schema_refs_json','ref':ref,'resolved':ok,'reason':reason})
 rows.append({'feature_id':x['feature_id'],'references':checks,'all_explicit_refs_resolved':all(c['resolved'] for c in checks),'schema_na':x['schema_link_na_reason'],'storage_na':x['storage_link_na_reason'],'semantic_disposition':x['verification_state']})
fieldrows=[]
for x in read(v/'FIELD_ACCEPTANCE_MATRIX.csv'):
 ok,reason=pointer(x['schema_pointer']);key=x['entity']+'.'+x['field'];known=x['verification_state']=='EXACT_BASELINE_DICTIONARY_MISMATCH'
 fieldrows.append({'field_id':x['field_acceptance_id'],'entity_field':key,'dictionary_resolved':key in fields,'schema_pointer':x['schema_pointer'],'schema_pointer_resolved':ok,'reason':reason,'documented_mismatch':known})
result={'scope':'EXPLICIT_BASELINE_REFERENCE_RESOLUTION_ONLY_NOT_SEMANTIC_OR_RUNTIME_CLOSURE','source_root':str(b),'features':rows,'field_matrix':fieldrows,'summary':{'feature_rows':len(rows),'explicit_references':sum(len(x['references']) for x in rows),'feature_reference_failures':sum(not x['all_explicit_refs_resolved'] for x in rows),'field_rows':len(fieldrows),'field_reference_failures':[x['field_id'] for x in fieldrows if not x['dictionary_resolved'] or not x['schema_pointer_resolved']],'undocumented_field_failures':[x['field_id'] for x in fieldrows if (not x['dictionary_resolved'] or not x['schema_pointer_resolved']) and not x['documented_mismatch']]},'limits':'Resolved pointer proves referenced bytes exist, not source authority, producer reachability, guards or semantic coverage. Narrative target fields and historical operation names are never parsed as actual refs.'}
print(json.dumps(result,ensure_ascii=False,indent=2));sys.exit(0 if not result['summary']['feature_reference_failures'] and not result['summary']['undocumented_field_failures'] else 1)
