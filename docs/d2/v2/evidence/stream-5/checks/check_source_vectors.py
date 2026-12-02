"""Validate exact published positive/negative vectors, without product execution."""
import argparse,hashlib,json,runpy,sys
from pathlib import Path
from source_provenance import verify
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--source-manifest',type=Path);p.add_argument('--field-fixtures',type=Path);p.add_argument('--internal-fixtures',type=Path);p.add_argument('--full-state-fixtures',type=Path);p.add_argument('--internal-bindings',type=Path);p.add_argument('--result-bindings',type=Path);p.add_argument('--evaluate-narratives',action='store_true',help='Execute source-pinned documentary model in process; emits report but consumes no prior report');p.add_argument('--narrative-oracles',type=Path,help='Source-pinned documentary model/typed witness report; unresolved source expectations remain strict gaps');p.add_argument('--m1',action='store_true',help='Forward current integrated M1 scope to base checker');p.add_argument('--operational-fixtures',type=Path);p.add_argument('--operational-report',type=Path,help='Mandatory control-plane subreport for M1 base scope');p.add_argument('--output',type=Path,required=True);p.add_argument('--strict',action='store_true',help='Reject own gaps plus invoked base failures/gaps; source-byte mismatches always reject');a=p.parse_args()
if a.m1 and ((a.operational_report is None and a.operational_fixtures is None) or a.field_fixtures is None or a.internal_fixtures is None):
 p.error('--m1 requires explicit --operational-report or --operational-fixtures, --field-fixtures and --internal-fixtures')
sys.argv=['base','--root',str(a.root),'--source-sha',a.source_sha,'--verify-source','--output',str(a.output.with_suffix('.base.json'))]

if a.strict:sys.argv.append('--strict')
if a.m1:sys.argv.append('--m1')
if a.operational_fixtures:sys.argv.extend(['--operational-fixtures',str(a.operational_fixtures)])
if a.operational_report:sys.argv.extend(['--operational-report',str(a.operational_report)])
for option,value in [('--full-state-fixtures',a.full_state_fixtures),('--internal-bindings',a.internal_bindings),('--result-bindings',a.result_bindings)]:
 if value is not None:sys.argv.extend([option,str(value)])
if a.source_manifest:sys.argv.extend(['--source-manifest',str(a.source_manifest)])
if a.field_fixtures:sys.argv.extend(['--field-fixtures',str(a.field_fixtures)])
if a.internal_fixtures:sys.argv.extend(['--internal-fixtures',str(a.internal_fixtures)])
base_invocation=list(sys.argv)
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
  if 'protocol_id'in row and 'cases'in row:
   protocol=e.get('by_protocol',{}).get(row['protocol_id'])
   if not protocol:gaps.append({'kind':'UNRESOLVED_TYPED_PROTOCOL','protocol_id':row['protocol_id']});continue
   for part in ['request','result','error']:
    samples=row['cases'].get(part)
    if not samples:gaps.append({'kind':'PUBLISHED_INTERNAL_VECTOR_PART_MISSING','protocol_id':row['protocol_id'],'part':part});continue
    ref=protocol.get(part+'_schema',row['schema']+'#/$defs/'+part)
    check(row['protocol_id']+':'+part+':positive',ref,samples['positive'],True)
    check(row['protocol_id']+':'+part+':negative',ref,samples['negative'],False)
  elif 'operation_id'in row and 'type'in row and 'value'in row and 'expected_schema_valid'in row:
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
 narrative_rows=json.loads(data).get('vectors',[])
 oracle_document=json.loads(a.narrative_oracles.read_text()) if a.narrative_oracles else None
 if a.evaluate_narratives:
  if a.narrative_oracles:p.error('Select in-process narrative evaluation or prior report, not both')
  saved_argv=sys.argv
  sys.argv=['narrative','--root',str(a.root),'--source-sha',a.source_sha,'--output',str(a.output.with_suffix('.narratives.json'))]
  try:oracle_document=runpy.run_path(str(Path(__file__).with_name('check_finalq_narrative_oracles.py')))['report']
  finally:sys.argv=saved_argv
 narrative_oracle_summary={'provided':bool(oracle_document),'typed_checks':0,'vectors_bound':0,'source_conflict_vectors':0,'runtime':'NOT_RUN'}
 if oracle_document is None:
  for row in narrative_rows:gaps.append({'kind':'SEMANTIC_NARRATIVE_NOT_EXECUTABLE_SCHEMA_VECTOR','id':row.get('id')})
 else:
  def canonical(value):return json.dumps(value,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
  invalid=[]
  if oracle_document.get('source_sha')!=a.source_sha:invalid.append('oracle source SHA mismatch')
  if oracle_document.get('narrative_source_sha256')!=hashlib.sha256(data).hexdigest():invalid.append('original narrative bytes mismatch')
  checker_path=Path(oracle_document.get('checker_path',''))
  if not checker_path.is_file()or hashlib.sha256(checker_path.read_bytes()).hexdigest()!=oracle_document.get('checker_sha256'):invalid.append('documentary oracle checker bytes mismatch')
  for pin in oracle_document.get('source_files',[]):
   source_path=a.root/pin['path']
   if not source_path.is_file()or hashlib.sha256(source_path.read_bytes()).hexdigest()!=pin['sha256']:invalid.append('oracle source binding mismatch: '+pin['path'])
  oracle_rows=oracle_document.get('vectors',[]);by_id={r['id']:r for r in oracle_rows}
  if len(by_id)!=len(oracle_rows)or set(by_id)!={r['id']for r in narrative_rows}:invalid.append('narrative vector ID universe mismatch')
  if oracle_document.get('runtime')!='NOT_RUN':invalid.append('oracle must preserve runtime NOT_RUN')
  if invalid:gaps.append({'kind':'NARRATIVE_ORACLE_PROVENANCE_OR_SCOPE_INVALID','reasons':invalid})
  else:
   for row in narrative_rows:
    o=by_id[row['id']];problems=[];case_ids={c['id']for c in o.get('documentary_cases',[])};expectations=o.get('expectation_bindings',[])
    if o.get('original_vector')!=row or o.get('original_vector_sha256')!=hashlib.sha256(canonical(row)).hexdigest():problems.append('original vector/expectation changed')
    if {v.get('index')for v in expectations}!=set(range(len(row.get('expected',[]))))or len(expectations)!=len(row.get('expected',[])):problems.append('expectation coverage incomplete')
    for bound in expectations:
     index=bound.get('index',-1)
     if index<0 or index>=len(row['expected'])or bound.get('original_expected')!=row['expected'][index]:problems.append('original expectation not preserved')
     if not bound.get('documentary_case_ids')or not set(bound['documentary_case_ids'])<=case_ids:problems.append('finite expectation oracle missing')
     if bound.get('future_runtime_status')!='NOT_RUN':problems.append('future runtime classification missing')
    for case in o.get('documentary_cases',[]):
     if case.get('observed')!=case.get('expected')or case.get('matched')is not True:problems.append('formal documentary predicate mismatch: '+case['id'])
    if not case_ids or not o.get('typed_full_instances')or not o.get('future_runtime_criteria'):problems.append('finite model/typed binding/future criterion absent')
    if problems:gaps.append({'kind':'NARRATIVE_EXPECTATION_ORACLE_INCOMPLETE','id':row['id'],'reasons':problems});continue
    for i,typed in enumerate(o['typed_full_instances']):
     check('NARRATIVE:'+row['id']+':typed:'+str(i),typed['schema'],typed['instance'],typed['expected_valid']);narrative_oracle_summary['typed_checks']+=1
    narrative_oracle_summary['vectors_bound']+=1
    if o.get('source_conflicts'):
     narrative_oracle_summary['source_conflict_vectors']+=1
     gaps.append({'kind':'NARRATIVE_SOURCE_ADJUDICATION_REQUIRED','id':row['id'],'original_vector_sha256':o['original_vector_sha256'],'source_conflicts':o['source_conflicts'],'documentary_checks':'finite model and typed bindings checked; source expectation not silently weakened','runtime':'NOT_RUN'})

vector_provenance=verify(a.root,[a.root/x['path'] for x in inventory],a.source_sha,a.source_manifest)
report={'source_vector_provenance':vector_provenance,'source_sha':a.source_sha,'runtime':'NOT_RUN','counts':{'checks':len(checks),'mismatches':sum(not x['matched'] for x in checks),'gaps':len(gaps)},'checks':checks,'gaps':gaps,'inventory':inventory,'base_conformance':{'failures':base_failures,'gaps':len(e['gaps']),'source_verification':e['source_verification'],'source_mismatch_count':sum(x['kind']=='SOURCE_BYTES_MISMATCH'for x in e['failures']),'report_sha256':hashlib.sha256(a.output.with_suffix('.base.json').read_bytes()).hexdigest(),'checker_sha256':e['result']['checker_sha256']},'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest()}
# Strict is an integrated document gate; finite vector counts remain separate.
# Source byte mismatches are fatal in every mode. Non-strict does not claim base conformance.
report['narrative_oracle_summary']=locals().get('narrative_oracle_summary')
report['narrative_oracle_report']={'path':str(a.narrative_oracles),'sha256':hashlib.sha256(a.narrative_oracles.read_bytes()).hexdigest()}if a.narrative_oracles else None
report['strict_mode']=a.strict
report['base_invocation']=base_invocation
report['base_scope_requested']='M1_CURRENT_INTEGRATED' if a.m1 else 'LEGACY_DOCUMENTARY'
report['base_result_scope']=e['result'].get('scope')
report['base_result_mode']=e['result'].get('mode')
report['base_result_counts']=e['result'].get('counts')
report['base_result_strict']=e['result'].get('strict')
report['operational_frozen_fixture_input']=str(a.operational_fixtures) if a.operational_fixtures else None
report['operational_report_input']=str(a.operational_report) if a.operational_report else None
report['generated_fixture_inputs']={str(p):hashlib.sha256(p.read_bytes()).hexdigest() for p in [a.field_fixtures,a.internal_fixtures,a.full_state_fixtures,a.internal_bindings,a.result_bindings,a.operational_fixtures] if p is not None}
report['exit_reasons']=[]
if report['counts']['mismatches']:report['exit_reasons'].append('SOURCE_VECTOR_EXPECTATION_MISMATCH')
if vector_provenance['failures']:report['exit_reasons'].append('SOURCE_VECTOR_PROVENANCE_FAILURE')
if report['base_conformance']['source_mismatch_count']:report['exit_reasons'].append('BASE_SOURCE_BYTES_MISMATCH')
if a.strict and gaps:report['exit_reasons'].append('STRICT_SOURCE_VECTOR_GAPS')
if a.strict and base_failures:report['exit_reasons'].append('STRICT_BASE_FAILURES')
if a.strict and e['gaps']:report['exit_reasons'].append('STRICT_BASE_GAPS')
report['exit_code']=1 if report['exit_reasons'] else 0
a.output.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report['counts']))
raise SystemExit(report['exit_code'])
