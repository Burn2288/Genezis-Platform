"""Validate exact published positive/negative vectors, without product execution."""
import argparse,hashlib,json,runpy,sys
from pathlib import Path
from source_provenance import verify
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--source-manifest',type=Path);p.add_argument('--field-fixtures',type=Path);p.add_argument('--internal-fixtures',type=Path);p.add_argument('--output',type=Path,required=True);p.add_argument('--strict',action='store_true');a=p.parse_args()
sys.argv=['base','--root',str(a.root),'--source-sha',a.source_sha,'--verify-source','--output',str(a.output.with_suffix('.base.json'))]

if a.source_manifest:sys.argv.extend(['--source-manifest',str(a.source_manifest)])
if a.field_fixtures:sys.argv.extend(['--field-fixtures',str(a.field_fixtures)])
if a.internal_fixtures:sys.argv.extend(['--internal-fixtures',str(a.internal_fixtures)])
e=runpy.run_path(str(Path(__file__).with_name('check_document_conformance.py')))
base_failures=len(e['failures']);checks=[];gaps=[];inventory=[];seen_operations=[]
def check(label,ref,value,expected):
 before=len(e['failures']);e['check_value'](label,ref,value,expected)
 checks.append({'label':label,'schema':ref,'expected_valid':expected,'matched':len(e['failures'])==before,'diagnostics':e['failures'][before:]})
for path in sorted(a.root.glob('evidence/**/R1_*VECTORS.json')):
 data=path.read_bytes();inventory.append({'path':str(path.relative_to(a.root)),'sha256':hashlib.sha256(data).hexdigest()})
 document=json.loads(data)
 if 'positive_policy'in document:
  check(path.name+':positive_policy','schemas/common.schema.json#/$defs/DeliveryRetryPolicy',document['positive_policy'],document['positive_valid'])
  check(path.name+':negative_policy','schemas/common.schema.json#/$defs/DeliveryRetryPolicy',document['negative_policy'],document['negative_valid'])
  continue
 if 'vectors'not in document:
  gaps.append({'kind':'SOURCE_VECTOR_CONTAINER_UNCLASSIFIED','file':str(path),'keys':list(document)});continue
 for row in document['vectors']:
  if 'operation_id'in row and 'type'in row and 'value'in row and 'expected_schema_valid'in row:
   op=e['by_operation'].get(row['operation_id'])
   if op:check(row['operation_id']+':'+row.get('case',''),op[row['type']+'_schema'],row['value'],row['expected_schema_valid'])
   else:gaps.append({'kind':'UNRESOLVED_TYPED_OPERATION','operation_id':row['operation_id']})
  elif 'operation_id'in row and ('request'in row or 'result'in row) and 'expected_schema_valid'in row:
   op=e['by_operation'].get(row['operation_id'])
   if op:
    part='request'if 'request'in row else 'result'
    check(row['operation_id']+':'+row.get('branch','')+':'+row.get('case',''),op[part+'_schema'],row[part],row['expected_schema_valid'])
   else:gaps.append({'kind':'UNRESOLVED_BRANCH_OPERATION','operation_id':row['operation_id']})
  elif 'operation_id'in row:
   seen_operations.append(row['operation_id'])
   for part in ['request','result','error']:
    if part not in row['examples']:gaps.append({'kind':'PUBLISHED_PUBLIC_VECTOR_PART_MISSING','operation_id':row['operation_id'],'part':part})
   op=e['by_operation'].get(row['operation_id'])
   if not op:gaps.append({'kind':'UNRESOLVED_OPERATION','operation_id':row['operation_id']});continue
   for part,samples in row['examples'].items():
    check(row['operation_id']+':'+part+':positive',op[part+'_schema'],samples['positive'],True)
    check(row['operation_id']+':'+part+':negative',op[part+'_schema'],samples['negative'],False)
  elif all(k in row for k in ['schema','value','expected_schema_valid']):check(row.get('case_id','unnamed'),row['schema'],row['value'],row['expected_schema_valid'])
  else:gaps.append({'kind':'UNCLASSIFIED_SOURCE_VECTOR','file':str(path),'keys':list(row)})
for operation_id in e['by_operation']:
 if operation_id not in seen_operations:gaps.append({'kind':'PUBLIC_OPERATION_VECTOR_MISSING','operation_id':operation_id})
for operation_id in set(seen_operations):
 if seen_operations.count(operation_id)>1:gaps.append({'kind':'DUPLICATE_PUBLIC_VECTOR','operation_id':operation_id})
path=a.root/'examples/STATE_PROTOCOL_VECTORS.json'
if path.exists():
 data=path.read_bytes();inventory.append({'path':str(path.relative_to(a.root)),'sha256':hashlib.sha256(data).hexdigest()})
 for row in json.loads(data).get('vectors',[]):gaps.append({'kind':'SEMANTIC_NARRATIVE_NOT_EXECUTABLE_SCHEMA_VECTOR','id':row.get('id')})
vector_provenance=verify(a.root,[a.root/x['path'] for x in inventory],a.source_sha,a.source_manifest)
report={'source_vector_provenance':vector_provenance,'source_sha':a.source_sha,'runtime':'NOT_RUN','counts':{'checks':len(checks),'mismatches':sum(not x['matched'] for x in checks),'gaps':len(gaps)},'checks':checks,'gaps':gaps,'inventory':inventory,'base_conformance':{'failures':base_failures,'gaps':len(e['gaps']),'source_verification':e['source_verification'],'source_mismatch_count':sum(x['kind']=='SOURCE_BYTES_MISMATCH'for x in e['failures']),'report_sha256':hashlib.sha256(a.output.with_suffix('.base.json').read_bytes()).hexdigest(),'checker_sha256':e['result']['checker_sha256']},'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest()}
a.output.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report['counts']))
raise SystemExit(1 if report['counts']['mismatches'] or vector_provenance['failures'] or (a.strict and gaps) else 0)
