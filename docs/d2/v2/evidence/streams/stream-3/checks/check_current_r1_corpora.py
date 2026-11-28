"""Every current R1_*VECTORS container, exact expectations; no product execution."""
import json,hashlib,sys,re
from pathlib import Path
from datetime import datetime
from urllib.parse import urlparse,unquote
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
from jsonschema import Draft202012Validator,FormatChecker
root=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2').resolve();out=root/'evidence/streams/stream-3';fc=FormatChecker()
@fc.checks('date-time',raises=(ValueError,TypeError))
def calendar(x):
 if not isinstance(x,str):return True
 if not re.fullmatch(r'\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z',x):return False
 datetime.fromisoformat(x[:-1]+'+00:00');return True
def retrieve(uri):
 u=urlparse(uri);p=Path(unquote(u.path)).resolve()
 if u.scheme not in ('','file') or not p.is_relative_to(root):raise ValueError('local refs only')
 s=json.loads(p.read_text());s['$id']=p.as_uri();return Resource.from_contents(s,default_specification=DRAFT202012)
reg=Registry(retrieve=retrieve)
for p in (root/'schemas').glob('*.json'):
 s=json.loads(p.read_text());s['$id']=p.as_uri();reg=reg.with_resource(p.as_uri(),Resource.from_contents(s,default_specification=DRAFT202012))
ops={o['id']:o for o in json.load(open(root/'COMMAND_CATALOG.json'))['operations']};ips={p['protocol_id']:p for p in json.load(open(root/'INTERNAL_PROTOCOLS.json'))['protocols']};cases=[];gaps=[];inventory=[];public=[]
def check(path,ptr,label,ref,value,want):
 f,_,frag=ref.partition('#');uri=(root/f).as_uri()+('#'+frag if frag else '')
 try:errors=[{'pointer':'/'+ '/'.join(map(str,e.absolute_path)),'message':e.message} for e in Draft202012Validator({'$ref':uri},registry=reg,format_checker=fc).iter_errors(value)];valid=not errors
 except Exception as e:errors=[{'resolution_error':str(e)}];valid=None
 cases.append({'file':str(path.relative_to(root)),'pointer':ptr,'label':label,'schema':ref,'expected_valid':want,'actual_valid':valid,'matched':valid==want,'value_sha256':hashlib.sha256(json.dumps(value,sort_keys=True,separators=(',',':')).encode()).hexdigest(),'errors':errors})
for path in sorted(root.glob('evidence/**/R1_*VECTORS.json')):
 d=json.load(path.open());inventory.append({'path':str(path.relative_to(root)),'sha256':hashlib.sha256(path.read_bytes()).hexdigest()})
 if 'positive_policy'in d:
  for side in ['positive','negative']:check(path,'/'+side+'_policy',side+' retry policy','schemas/common.schema.json#/$defs/DeliveryRetryPolicy',d[side+'_policy'],d[side+'_valid'])
  continue
 if 'vectors'not in d:gaps.append({'file':str(path),'reason':'unclassified container'});continue
 for i,row in enumerate(d['vectors']):
  ptr='/vectors/'+str(i);label=row.get('case_id',row.get('operation_id',row.get('protocol_id','')))+':'+row.get('case','')
  if 'protocol_id'in row and 'cases'in row:
   if row['protocol_id']not in ips:gaps.append({'file':str(path),'pointer':ptr,'reason':'unknown protocol'});continue
   for part in ['request','result','error']:
    if part not in row['cases']:gaps.append({'file':str(path),'pointer':ptr,'reason':'missing internal '+part});continue
    for side,want in [('positive',True),('negative',False)]:check(path,ptr+'/cases/'+part+'/'+side,label+':'+part+':'+side,row['schema']+'#/$defs/'+part,row['cases'][part][side],want)
  elif 'operation_id'in row and 'type'in row and 'value'in row:
   check(path,ptr,label,ops[row['operation_id']][row['type']+'_schema'],row['value'],row['expected_schema_valid'])
  elif 'operation_id'in row and ('request'in row or 'result'in row) and 'expected_schema_valid'in row:
   part='request'if'request'in row else'result';check(path,ptr,label,ops[row['operation_id']][part+'_schema'],row[part],row['expected_schema_valid'])
  elif 'operation_id'in row and 'examples'in row:
   public.append(row['operation_id'])
   for part in ['request','result','error']:
    for side,want in [('positive',True),('negative',False)]:check(path,ptr+'/examples/'+part+'/'+side,label+':'+part+':'+side,ops[row['operation_id']][part+'_schema'],row['examples'][part][side],want)
  elif all(k in row for k in ['schema','value','expected_schema_valid']):check(path,ptr,label,row['schema'],row['value'],row['expected_schema_valid'])
  else:gaps.append({'file':str(path.relative_to(root)),'pointer':ptr,'keys':list(row),'reason':'unclassified row'})
for op in ops:
 if public.count(op)!=1:gaps.append({'operation':op,'public_vector_rows':public.count(op)})
history_start=len(cases)
for row in json.load(open(out/'PERSONAL_REJECTED_HISTORICAL_PAYLOADS.json'))['vectors']:check(out/'PERSONAL_REJECTED_HISTORICAL_PAYLOADS.json',row['source_pointer'],row['case_id'],row['schema'],row['value'],False)
historical=cases[history_start:];cases=cases[:history_start]
named_start=len(cases)
for row in json.load(open(out/'PERSONAL_NAMED_NEGATIVE_CONTROLS.json'))['controls']:
 check(out/'PERSONAL_NAMED_NEGATIVE_CONTROLS.json',row['mutation_pointer'],row['case']+':valid baseline',row['schema'],row['valid_baseline'],True)
 check(out/'PERSONAL_NAMED_NEGATIVE_CONTROLS.json',row['mutation_pointer'],row['case']+':isolated negative',row['schema'],row['mutated_negative'],False)
named=cases[named_start:];cases=cases[:named_start]
side_start=len(cases)
for i,row in enumerate(json.load(open(out/'R1_SCOPE_COUNTEREXAMPLE_REPLAY.json'))['cases']):check(out/'R1_SCOPE_COUNTEREXAMPLE_REPLAY.json','/cases/'+str(i),'accounting scope sidecar','schemas/automation_window.entity.schema.json',row['instance'],row['expected_valid'])
sidecar=cases[side_start:];cases=cases[:side_start]
report={'scope':'ALL_CURRENT_R1_CORPORA_SCHEMA_EXPECTATIONS_NOT_RUNTIME','inventory':inventory,'counts':{'corpora':len(inventory),'cases':len(cases),'matched':sum(c['matched']for c in cases),'mismatches':sum(not c['matched']for c in cases),'gaps':len(gaps)},'cases':cases,'historical_negative_checks':historical,'named_guard_controls':named,'scope_sidecar_checks':sidecar,'other_R1_artifact_classification':{'R1_PUBLIC_VALIDATION.json':'Source-pinned generated validation report; not an independent instance corpus','R1_SEMANTIC_TRACES.json':'Narrative/semantic traces, not executed product/SQL procedures; no schema-pass claim'},'gaps':gaps,'runtime':'NOT_RUN'}
(out/'PERSONAL_R1_CURRENT_VALIDATION.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report['counts']));print(json.dumps([{'file':c['file'],'pointer':c['pointer'],'label':c['label'],'errors':c['errors'][:2]}for c in cases if not c['matched']],ensure_ascii=False)[:11000]);raise SystemExit(bool(gaps or any(not c['matched']for c in cases+historical+named+sidecar)))
