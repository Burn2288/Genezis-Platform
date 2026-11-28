#!/usr/bin/env python3
"""Exact dictionary/SQL/schema/IP field binding, separate from source semantics."""
import csv,json,sys,subprocess,io,re
root=sys.argv[1]if len(sys.argv)>1 else 'docs/d2/v2';pin=sys.argv[2]if len(sys.argv)>2 else '7acb11f7b73805eaa06f368495461db70f12c4cb'
def text(name):return subprocess.check_output(['git','show',pin+':docs/d2/v2/'+name],text=True)
def load(name):return json.loads(text(name))
D=list(csv.DictReader(io.StringIO(text('DATA_DICTIONARY.csv'))));P={p['protocol_id']:p for p in load('INTERNAL_PROTOCOLS.json')['protocols']};sql=text('09_DATA.md');tables={};cache={}
for m in re.finditer(r'CREATE TABLE\s+(\w+)\s*\((.*?)\n\);',sql,re.S):
 fields={}
 for line in m[2].splitlines():
  z=re.match(r'\s*(\w+)\s+(varchar\(\d+\)|bigint|integer|text|boolean|jsonb|timestamptz)(.*)',line)
  if z:fields[z[1]]={'sql_type':z[2],'nullable':'NOT NULL'not in z[3]}
 tables[m[1]]=fields
# Apply explicit additive DDL statements after base CREATE definitions.
for m in re.finditer(r'ALTER TABLE\s+(\w+)\s+ADD COLUMN\s+(\w+)\s+(varchar\(\d+\)|bigint|integer|text|boolean|jsonb|timestamptz)([^;]*);',sql):
 tables.setdefault(m[1],{})[m[2]]={'sql_type':m[3],'nullable':'NOT NULL'not in m[4]}
errors=[];sources=[]
for d in D:
 key=d['entity']+'.'+d['field'];p=P[d['protocol_id']];writers=[w for w in p['writes']if w['field']==d['field']];path,_,ptr=d['schema_pointer'].partition('#')
 if path not in cache:cache[path]=load(path)
 obj=cache[path]
 try:
  for part in ptr[1:].split('/'):obj=obj[part.replace('~1','/').replace('~0','~')]
 except (KeyError,TypeError):errors.append({'field':key,'kind':'schema_pointer_missing'});continue
 if len(writers)!=1:errors.append({'field':key,'kind':'writer_count','actual':len(writers)});continue
 w=writers[0]
 for col in ['schema_pointer','sql_type','nullable']:
  expected=d[col]if col!='nullable'else d[col]=='True'
  if w[col]!=expected:errors.append({'field':key,'kind':'dictionary_IP_mismatch','column':col})
 if tables.get(d['entity'],{}).get(d['field'])!={'sql_type':d['sql_type'],'nullable':d['nullable']=='True'}:errors.append({'field':key,'kind':'DDL_dictionary_mismatch'})
 sources.append({'entity_field':key,'protocol_id':p['protocol_id'],'assignment':w['assignment'],'guard':p['guard'],'transaction':p['transaction']})
dictkeys={(d['entity'],d['field'])for d in D};ddlkeys={(e,f)for e,fs in tables.items()for f in fs}
if dictkeys!=ddlkeys:errors.append({'kind':'DDL_field_set_mismatch','dictionary_only':sorted(dictkeys-ddlkeys),'DDL_only':sorted(ddlkeys-dictkeys)})
result={'source_commit':pin,'scope':'EXACT_TYPED_AND_PHYSICAL_BINDING_NOT_SOURCE_AUTHORITY_REACHABILITY_OR_RUNTIME_CLOSURE','dictionary_fields':len(D),'protocols':len(P),'DDL_tables':len(tables),'schema_files':len(cache),'errors':errors,'passed':not errors,'source_semantics_review':'See ASSIGNMENT_SOURCE_REVIEW/PRODUCER_REACHABILITY; source text exists but is not autoaccepted as authoritative calculation. Current finite schema vectors are separately evidence-scoped.','runtime':'NOT_RUN','SQL_execution':'NOT_RUN'}
print(json.dumps(result,indent=2));sys.exit(0 if result['passed']else 1)
