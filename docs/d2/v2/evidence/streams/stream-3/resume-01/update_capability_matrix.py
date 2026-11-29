"""Derive physical matrix rows from exact current descriptors; preserves row prose.
source_sha pins the catalog bytes, not the future matrix commit's own SHA.
"""
from pathlib import Path
import csv,json,subprocess,copy,sys
R=Path('docs/d2/v2');source=sys.argv[1];p=R/'COMMAND_CATALOG.json';assert subprocess.check_output(['git','show',source+':'+str(p)])==p.read_bytes(),'source SHA does not contain current catalog'
cat=json.loads(p.read_text());p=R/'CAPABILITY_MATRIX.csv';old=list(csv.DictReader(p.open()));by={x['operation_id']:x for x in old};result=[]
for o in cat['operations']:
 row=copy.deepcopy(by.get(o['id'],by['CR-13.export.request.v1']))
 if 'transaction'not in o:
  assert o['id']in by,'Unmapped private OP row'
  result.append(row);continue
 schema=json.loads((R/o['request_schema'].split('#')[0]).read_text())
 for part in o['request_schema'].partition('#')[2].strip('/').split('/'):schema=schema[part]
 def keys(s):
  out=list(s.get('properties',{}))
  for variant in s.get('oneOf',[])+s.get('anyOf',[]):out+=keys(variant)
  return list(dict.fromkeys(out))
 row.update(operation_id=o['id'],owner=o['owner'],capability=o['capability'],assurance=o['assurance'],proof=o.get('security_reference_semantics',row['proof']),request_fields='|'.join(keys(schema)),input_fields='|'.join(keys(schema.get('properties',{}).get('input',{}))),transaction=o['transaction'],request_schema=o['request_schema'],result_schema=o['result_schema'],error_schema=o['error_schema'],source_sha=source)
 if o.get('registry_descriptor',{}).get('dispatch_lane',o.get('transport',{}).get('lane'))=='OP_CASE':row['server_context']='Current private OpPrincipal/OpSession + actual MOD07 assigned OperatorCase, tenant selector not authority; no tenant/install fallback'
 if 'DETECTOR_EXCEPTIONS'in str(o.get('branch_contracts',{})):row['capability']+='; DETECTOR_EXCEPTIONS additionally rule.publish on actual resource'
 result.append(row)
with p.open('w',newline='')as f:w=csv.DictWriter(f,list(old[0]),lineterminator='\n');w.writeheader();w.writerows(result)
print('current capability rows',len(result),'catalog source',source)
