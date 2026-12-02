"""Literal product field-to-design-DDL mapping, including ALTER additions. No SQL execution."""
import argparse,csv,hashlib,json,re
from pathlib import Path
from source_provenance import verify
p=argparse.ArgumentParser(description=__doc__)
for n in ['root','output','fields']:p.add_argument('--'+n,type=Path,required=True)
p.add_argument('--source-sha',required=True);p.add_argument('--strict',action='store_true');a=p.parse_args();R=a.root;dictionary=list(csv.DictReader(open(R/'DATA_DICTIONARY.csv',encoding='utf-8-sig',newline='')));sources=[R/'09_DATA.md',*sorted(R.glob('*.sql.md'))];tables={};table_constraints={};gaps=[];rows=[]
def split_sql(text,delimiter=','):
 out=[];start=0;depth=0;quote=None;i=0
 while i<len(text):
  ch=text[i]
  if quote:
   if ch==quote:
    if i+1<len(text)and text[i+1]==quote:i+=2;continue
    quote=None
  elif ch in ["'",'"']:quote=ch
  elif ch=='(':depth+=1
  elif ch==')':depth-=1
  elif ch==delimiter and depth==0:out.append(text[start:i]);start=i+1
  i+=1
 out.append(text[start:]);return out
def body(text,start):
 depth=1;quote=None;i=start
 while i<len(text):
  ch=text[i]
  if quote:
   if ch==quote:
    if i+1<len(text)and text[i+1]==quote:i+=2;continue
    quote=None
  elif ch in ["'",'"']:quote=ch
  elif ch=='(':depth+=1
  elif ch==')':
   depth-=1
   if depth==0:return text[start:i]
  i+=1
 raise ValueError('Unclosed DDL table body')
def column(decl,source,table):
 decl=re.sub(r'--[^\n]*','',decl).strip();m=re.match(r'"?([a-z_][a-z_0-9]*)"?\s+(varchar\s*\(\d+\)|character varying\s*\(\d+\)|bigint|integer|int|smallint|boolean|bool|jsonb|text|timestamptz|timestamp with time zone|bytea|uuid|numeric(?:\s*\([\d, ]+\))?)(?![a-z_])',decl,re.I)
 if not m:return None
 return m[1].lower(),dict(sql_type=re.sub(r'\s+',' ',m[2].lower()),nullable=not bool(re.search(r'\bNOT NULL\b|\bPRIMARY KEY\b',decl,re.I)),ddl=decl,source=source,table=table)
for path in sources:
 text=path.read_text();source=str(path.relative_to(R))
 for m in re.finditer(r'CREATE TABLE\s+(?:IF NOT EXISTS\s+)?([a-z_][a-z_0-9.]*)\s*\(',text,re.I):
  table=m[1].lower().split('.')[-1];cols={};constraints=[]
  for decl in split_sql(body(text,m.end())):
   c=column(decl,source,table)
   if c:cols[c[0]]=c[1]
   else:constraints.append(decl.strip())
  for decl in constraints:
   pk=re.search(r'PRIMARY KEY\s*\(([^)]+)\)',decl,re.I)
   if pk:
    for key in pk[1].split(','):
     if key.strip()in cols:cols[key.strip()]['nullable']=False
  tables.setdefault(table,{}).update(cols);table_constraints.setdefault(table,[]).extend(constraints)
 for m in re.finditer(r'ALTER TABLE\s+([a-z_][a-z_0-9.]*)\s+ADD COLUMN\s+(?:IF NOT EXISTS\s+)?([^;]+);',text,re.I):
  table=m[1].lower().split('.')[-1];c=column(m[2],source,table)
  if c:tables.setdefault(table,{})[c[0]]=c[1]
def family(t):
 t=t.lower().replace(' ','')
 if t.startswith(('varchar','charactervarying'))or t=='text':return 'TEXT'
 if t in ['bigint','integer','int','smallint']:return 'INTEGER'
 if t in ['bool','boolean']:return 'BOOLEAN'
 if t in ['timestamptz','timestampwithtimezone']:return 'UTC_TIMESTAMP'
 return t.upper()
for d in dictionary:
 entity=d['entity'];field=d['field'];col=tables.get(entity,{}).get(field);kind='LITERAL_COLUMN_MATCH';reasons=[]
 if col is None:kind='EXPLICIT_DDL_MAPPING_GAP';reasons.append('No literal CREATE/ADD COLUMN parsed in current09_DATA or *sql.md; inspect source before asserting physical absence.')
 else:
  if family(col['sql_type'])!=family(d['sql_type']):reasons.append('Dictionary/DDL SQL type family differs: '+d['sql_type']+' vs '+col['sql_type'])
  if col['nullable']!=(d['nullable'].lower()=='true'):reasons.append('Dictionary/DDL literal nullability differs; inspect later constraints/selected migration.')
  if family(col['sql_type'])=='UTC_TIMESTAMP'and re.search(r'length\(\s*'+re.escape(field)+r'\s*\)',col['ddl'],re.I):reasons.append('String length check on native SQL timestamp requires typed constraint correction.')
  if reasons:kind='EXPLICIT_DDL_SOURCE_ALIGNMENT_QUESTION'
 if reasons:gaps.append(dict(entity=entity,field=field,reasons=reasons,ddl=col))
 rows.append(dict(entity=entity,field=field,source=a.source_sha,product_schema=d['schema_pointer'],dictionary_sql_type=d['sql_type'],dictionary_nullable=d['nullable'],physical_table=entity,physical_column=field if col else'',ddl_source=col['source']if col else'',ddl_sql_type=col['sql_type']if col else'',ddl_nullable=str(col['nullable'])if col else'',mapping_disposition=kind,writer_protocol=d['protocol_id'],constraint_execution='NOT_RUN',source_question='; '.join(reasons)))
actual={d['entity']+'.'+d['field']for d in dictionary};extras=[table+'.'+field for table,cols in tables.items()if table in {d['entity']for d in dictionary}for field in cols if table+'.'+field not in actual]
with a.fields.open('w',encoding='utf-8',newline='')as out:w=csv.DictWriter(out,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
optional_manifest=R/'SOURCE_MANIFEST.json'
provenance=verify(R,[R/'DATA_DICTIONARY.csv',*sources],a.source_sha,optional_manifest if optional_manifest.is_file()else None)
report=dict(source=a.source_sha,scope='Literal design column/type-family/nullability mapping, not SQL parsing/execution, FK/unique/transaction/role or semantic PASS. Root product dictionary stays separate from OP/cold/private inventories.',counts=dict(product_fields=len(rows),product_entities=len({d['entity']for d in dictionary}),mapped_columns=sum(bool(r['physical_column'])for r in rows),source_alignment_questions=len(gaps),extra_product_DDL_columns=len(extras)),gaps=gaps,extra_product_DDL_columns=extras,provenance=provenance,field_matrix_sha256=hashlib.sha256(a.fields.read_bytes()).hexdigest(),checker_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),runtime='NOT_RUN',SQL='NOT_RUN')
a.output.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report['counts']))
raise SystemExit(bool(a.strict and (gaps or extras or provenance['failures'])))
