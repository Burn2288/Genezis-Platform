"""Full-record positive and intended field-negative controls for inventory fields; shape only."""
import argparse,copy,hashlib,json
from pathlib import Path
from inventory_namespaces import inventory_records
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
p=argparse.ArgumentParser(description=__doc__)
for n in ['root','instances','output','cases']:p.add_argument('--'+n,type=Path,required=True)
p.add_argument('--inventory',action='append',required=True);p.add_argument('--source-sha',required=True);a=p.parse_args();resources=[]
for path in (a.root/'schemas').glob('*.json'):
 s=json.loads(path.read_text());r=Resource.from_contents(s,default_specification=DRAFT202012)
 for k in [path.name,'schemas/'+path.name,s.get('$id',path.name)]:resources.append((k,r))
registry=Registry().with_resources(resources);bases={x['schema']:x['value']for x in json.loads(a.instances.read_text())['full_positive_fixtures']};cases=[];gaps=[];fields=[]
def errors(ref,v):return list(Draft202012Validator({'$ref':ref},registry=registry,format_checker=FormatChecker()).iter_errors(v))
def flatten(es):
 for e in es:
  yield e
  yield from flatten(e.context)
for name in a.inventory:
 document=json.loads((a.root/name).read_text())
 for r in inventory_records(document,a.root):
  ref=r.get('field_schema',r['schema']);base=bases.get(ref)
  for f in r['fields']:
   key=name+':'+r['inventory_key']+':'+f['name'];entry=dict(field_key=key,record_schema=ref,field=f['name']);fields.append(entry)
   array_item=isinstance(base,list) and f['name']=='items'
   if base is None or (not array_item and f['name']not in base):gaps.append(dict(field_key=key,reason='No full source-backed baseline value; explicit context required'));continue
   assert not errors(ref,base)
   positive=dict(id=key+':positive',field_key=key,schema=ref,instance=base,expected_valid=True);cases.append(positive)
   found=None
   for replacement in [None,{},[],False,7,'SYNTHETIC_INVALID_VALUE']:
    bad=copy.deepcopy(base)
    if array_item:bad[0]=replacement
    else:bad[f['name']]=replacement
    es=errors(ref,bad)
    intended=[e for e in flatten(es) if list(e.absolute_path)[:1]==([0] if array_item else [f['name']])]
    if es and intended:
     found=dict(id=key+':field-negative',field_key=key,schema=ref,instance=bad,expected_valid=False,intended_field_violation=True,diagnostics=[dict(path=list(e.absolute_path),keyword=e.validator,message=e.message)for e in intended]);break
   if found:cases.append(found);entry['negative_case']=found['id'];entry['positive_case']=positive['id']
   else:gaps.append(dict(field_key=key,reason='No intended field negative among finite full-record candidates; no leaf-only acceptance'))
a.cases.write_text(json.dumps(dict(source=a.source_sha,runtime='NOT_RUN',scope='Full record schema controls only. No FK/crypto/time/authority/TX or exhaustive boundary PASS.',cases=cases),indent=2)+'\n')
result=dict(source=a.source_sha,runtime='NOT_RUN',counts=dict(fields=len(fields),positive_full_instances=sum(c['expected_valid']for c in cases),negative_full_instances=sum(not c['expected_valid']for c in cases),explicit_gaps=len(gaps)),fields=fields,gaps=gaps,case_sha256=hashlib.sha256(a.cases.read_bytes()).hexdigest(),checker_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),limits='One full baseline and intended field rejection per field, not exhaustive bounds, valid cross-record identities or procedure execution. Inventory/schema provenance is companion realm-scope report.')
a.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result['counts']));raise SystemExit(bool(gaps))
