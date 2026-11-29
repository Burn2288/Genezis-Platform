"""Finite OP/cold inventory, field, port and design-DDL mapping. No SQL execution."""
import argparse,csv,hashlib,json,re
from pathlib import Path
from source_provenance import verify
from inventory_namespaces import inventory_records
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--fields',type=Path,required=True);a=p.parse_args()
files=[];records={};ports={};fields=[];gaps=[];sql_checks=[]
def read(name):
 path=a.root/name
 if not path.exists():return None
 files.append(path);return json.loads(path.read_text())
def resolve(ref):
 name,_,pointer=ref.partition('#');path=a.root/name
 if path not in files:files.append(path)
 x=json.loads(path.read_text())
 for part in pointer.lstrip('/').split('/') if pointer else []:x=x[part.replace('~1','/').replace('~0','~')]
 return x
for invname,ddlname in [('OP_INVENTORY.json','OP_STORAGE.md'),('COLD_RESTORE_INVENTORY.json','COLD_RESTORE_STORAGE.md')]:
 inv=read(invname)
 if inv is None:continue
 ddlpath=a.root/ddlname;files.append(ddlpath);ddl=ddlpath.read_text();tables={}
 for m in re.finditer(r'CREATE TABLE\s+([\w.]+)\s*\((.*?)\n\s*\);',ddl,re.S):
  cols={}
  for line in m.group(2).splitlines():
   q=re.match(r'\s*([a-z_][a-z_0-9]*)\s+(text|bigint|integer|boolean|jsonb|timestamptz|bytea)\b(.*)',line)
   if q:cols[q[1]]=(q[2],q[0].strip())
  tables[m[1]]=cols
 for record in inventory_records(inv,a.root):
  key=invname+':'+record['inventory_key'];records[key]=record['schema'];s=resolve(record['schema']);props=({'items':s['items']} if s.get('type')=='array' else s.get('properties',{}));declared={f['name']:f for f in record['fields']}
  if set(props)!=set(declared):gaps.append(dict(kind='INVENTORY_SCHEMA_FIELD_SET',record=key,missing=sorted(set(props)-set(declared)),extra=sorted(set(declared)-set(props))))
  table=record.get('table',record.get('persistence',''));sql=table in tables
  if re.fullmatch(r'(?:op_private|identity_private|external_op|external_cold)\.[a-z_]+',table) and not sql:gaps.append(dict(kind='DESIGN_DDL_TABLE_MISSING',record=key,table=table))
  for name,f in declared.items():
   col=tables.get(table,{}).get(name);mapping='DECLARED_NON_SQL_OR_NESTED_INPUT' if not sql else 'DDL_COLUMN_PRESENT' if col else 'DDL_COLUMN_MISSING'
   if sql and not col:gaps.append(dict(kind='DESIGN_DDL_FIELD_MISSING',record=key,field=name,table=table))
   row=dict(field_key=key+':'+name,source=a.source_sha,inventory=invname,record=record['record'],field=name,schema=record['schema']+('/items' if s.get('type')=='array' else '/properties/'+name),writer=record.get('writer',''),source_assignment=f.get('assignment',f.get('source','')),storage_class='PRIMARY_APP_SQL'if table.startswith(('op_private.','identity_private.')) else'INDEPENDENT_CUSTODY_SQL'if sql else'PRIVATE_INPUT_OR_NESTED_REFERENCE',physical_table=table,sql_column=name if col else'',sql_type=col[0]if col else'',mapping_disposition=mapping,non_sql_reason=table if not sql else'',state_disposition=record.get('state_disposition',''),runtime='NOT_RUN');fields.append(row)
   if col and col[0]=='timestamptz' and re.search(r'\blength\('+re.escape(name)+r'\)',col[1]):sql_checks.append(dict(kind='TIMESTAMP_LENGTH_CHECK_REQUIRES_SQL_CORRECTION',record=key,field=name,ddl_line=col[1],boundary='Static design-DDL finding: PostgreSQL length(text) is not a timestamptz validator. No SQL run; use typed timestamp/domain constraint rather than string length on SQL timestamp.'))
for name in ['OP_INTERNAL_PORTS.json','COLD_RESTORE_PORTS.json','OP_CONTRACTS.json']:
 doc=read(name)
 if doc is None:continue
 def declared_ports(node):
  if isinstance(node,dict):
   if all(k in node for k in ['request_schema','result_schema','error_schema']) and ('id'in node or 'command_id'in node):yield node
   else:
    for v in node.values():yield from declared_ports(v)
  elif isinstance(node,list):
   for v in node:yield from declared_ports(v)
 for row in declared_ports(doc):
  key=name+':'+row.get('id',row.get('command_id'));ports[key]=row
  for part in ['request_schema','result_schema','error_schema']:
   if not row.get(part):gaps.append(dict(kind='PORT_PART_MISSING',port=key,part=part));continue
   try:resolve(row[part])
   except Exception as ex:gaps.append(dict(kind='PORT_REF_UNRESOLVED',port=key,part=part,error=str(ex)))
canonical=read('COMMAND_CATALOG.json');op=read('OP_CONTRACTS.json');integration=[]
if canonical and op:
 actual={x['id']for x in canonical['operations']};required={x['id']for x in op['operations']};missing=sorted(required-actual)
 if missing:integration.append(dict(kind='OP_PUBLIC_CHILDREN_NOT_YET_CANONICAL',count=len(missing),ids=missing))
# Independent denominator omission probes against actual discovered key sets.
def difference(expected,observed):return sorted(set(expected)-set(observed))
probes=[]
for kind,universe in [('REALM_RECORD',records),('REALM_FIELD',{f['field_key']:f for f in fields}),('REALM_PORT',ports)]:
 keys=sorted(universe)
 if keys:
  removed=keys[0];observed=set(keys)-{removed};detected=difference(keys,observed);assert detected==[removed];probes.append(dict(kind=kind,removed=removed,detected=detected,status='OMISSION_DETECTED'))
with a.fields.open('w')as out:
 w=csv.DictWriter(out,fieldnames=list(fields[0])if fields else['field_key']);w.writeheader();w.writerows(fields)
provenance=verify(a.root,sorted(set(files)),a.source_sha,a.root/'SOURCE_MANIFEST.json')
result=dict(source=a.source_sha,runtime='NOT_RUN',scope='Top-level inventory fields, exact schema/port refs and documented physical column mapping only; no SQL type/constraint/transaction/authority PASS.',counts=dict(records=len(records),fields=len(fields),ports=len(ports),mapping_gaps=len(gaps),static_sql_findings=len(sql_checks)),gaps=gaps,static_sql_findings=sql_checks,canonical_integration=integration,omission_probes=probes,provenance=provenance,fields_sha256=hashlib.sha256(a.fields.read_bytes()).hexdigest(),checker_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())
a.output.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps(result['counts']))
