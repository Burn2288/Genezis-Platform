import json,csv,subprocess,re,copy
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
registry=Registry()
for schemafile in Path("docs/d2/v2/schemas").glob("*.json"):
 data=json.loads(schemafile.read_text())
 if "$schema" in data: registry=registry.with_resource(schemafile.name,Resource.from_contents(data))
root=Path('docs/d2/v2'); names=sorted(set(subprocess.check_output(['git','diff','--name-only','7acb11f7b73805eaa06f368495461db70f12c4cb'],text=True).splitlines()+subprocess.check_output(['git','ls-files','--others','--exclude-standard'],text=True).splitlines())); changed=[Path(x) for x in names if x.startswith(str(root))];errors=[];counts={}
def pointer(file,ptr):
 v=json.loads(file.read_text())
 if ptr:
  for k in ptr.lstrip('/').split('/'):
   k=k.replace('~1','/').replace('~0','~');v=v[int(k)] if isinstance(v,list) else v[k]
 return v
def walk(v):
 if isinstance(v,dict):
  for k,x in v.items():
   if k=='$ref':yield x
   yield from walk(x)
 elif isinstance(v,list):
  for x in v:yield from walk(x)
js=[p for p in changed if p.suffix=='.json'];counts['changed_json']=len(js);counts['schema_meta']=0;counts['local_schema_refs']=0
for p in js:
 try:d=json.loads(p.read_text())
 except Exception as e:errors.append([str(p),str(e)]);continue
 if '/schemas/' in str(p):
  try:Draft202012Validator.check_schema(d);counts['schema_meta']+=1
  except Exception as e:errors.append([str(p),str(e)])
  for ref in walk(d):
   if '://' in ref:continue
   try:
    f,_,ptr=ref.partition('#');pointer(p.parent/f if f else p,ptr);counts['local_schema_refs']+=1
   except Exception as e:errors.append([str(p),ref,str(e)])
cat=json.load(open(root/'COMMAND_CATALOG.json'));ops=[o for o in cat['operations'] if o['id'] in ['CR-01.custody.intake.v1','CR-01.custody.status.v1','CR-01.binding.stage.v1','CR-01.binding.rotate.v1']];counts['public_examples']=0
for o in ops:
 for t in ['request','result','error']:
  f,_,ptr=o[t+'_schema'].partition('#');s=pointer(root/f,ptr);v=o['examples']['valid_'+t]
  for e in Draft202012Validator(s,format_checker=FormatChecker(),registry=registry).iter_errors(v):errors.append([o['id'],t,e.message])
  counts['public_examples']+=1
reg=json.load(open(root/'schemas/registry-descriptor.schema.json'));counts['valid_descriptors']=0;counts['descriptor_negative_rejections']=0
for o in ops:
 if '.custody.' not in o['id']:continue
 desc=o['registry_descriptor'];es=list(Draft202012Validator(reg).iter_errors(desc));errors.extend([[o['id'],'descriptor',e.message] for e in es]);counts['valid_descriptors']+=1
intake=next(o for o in ops if '.custody.intake.' in o['id']);bad=copy.deepcopy(intake['registry_descriptor']);bad['dispatch_lane']='NORMAL'
for x in [bad,{k:v for k,v in intake['registry_descriptor'].items() if k!='dispatch_lane'}]:
 if list(Draft202012Validator(reg).iter_errors(x)):counts['descriptor_negative_rejections']+=1
 else:errors.append(['descriptor','unsafe intake lane accepted'])
s=pointer(root/'schemas/CR-01.custody.intake.v1.schema.json','/$defs/request');base=intake['examples']['valid_request'];counts['token_negative_rejections']=0
for token in ['x'*257,'ю']:
 b=copy.deepcopy(base);b['input']['token']=token
 if list(Draft202012Validator(s).iter_errors(b)):counts['token_negative_rejections']+=1
 else:errors.append(['token','out-of-bound token accepted'])
entities={'custody_intake','sealed_credential','custody_receipt','custody_nonce_counter'};rows=list(csv.DictReader(open(root/'DATA_DICTIONARY.csv')));counts['dictionary_fields']=len(rows);counts['dictionary_entities']=len({r['entity'] for r in rows});counts['new_field_pointers']=0
for row in rows:
 if row['entity'] in entities:
  try:f,ptr=row['schema_pointer'].split('#',1);pointer(root/f,ptr);counts['new_field_pointers']+=1
  except Exception as e:errors.append([row['schema_pointer'],str(e)])
st=list(csv.DictReader(open(root/'STATE_TRANSITIONS.csv')));new=[r for r in st if 229<=int(r['transition_id'].split('-')[1])<=247];ev=json.load(open(root/'EVENT_CATALOG.json'));events={e['id'] for e in ev['events']} if ev['events'] and 'id' in ev['events'][0] else {e['event_id'] for e in ev['events']};counts['new_transitions']=len(new)
for r in new:
 if r['event_id'] not in events:errors.append([r['transition_id'],'missing event'])
ips=json.load(open(root/'INTERNAL_PROTOCOLS.json'))['protocols'];counts['new_ip_schema_refs']=0
for ip in ips:
 if ip['entity'] not in entities:continue
 for k in ['input_schema','output_schema']:
  try:f,ptr=ip['coordinator'][k].split('#',1);pointer(root/f,ptr);counts['new_ip_schema_refs']+=1
  except Exception as e:errors.append([ip['protocol_id'],str(e)])
patterns=[r'-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----',r'gh[pousr]_[A-Za-z0-9]{30,}',r'(?<![A-Za-z0-9])\d{8,12}:[A-Za-z0-9_-]{30,}'];hits=[]
for p in changed:
 for pat in patterns:
  if re.search(pat,p.read_text()):hits.append(str(p))
counts['bounded_credential_scan_hits']=len(hits);errors.extend([[p,'credential pattern hit'] for p in hits]);counts['public_operations']=len(cat['operations'])
report={'stage':'A_ONLY','scope':'changed-schema metadata/local references, inline public examples, descriptors, selected bounds, field/event joins and bounded credential scan; not full fixtures/runtime/PII proof','counts':counts,'errors':errors,'full_fixture_stage':'B_NOT_RUN','s4_integration':'OPEN: see CE_R1_16_STAGE_A.md'}
print(json.dumps(report,indent=2));Path('/tmp/ce16_stage_a_checks.json').write_text(json.dumps(report,indent=2)+'\n')
raise SystemExit(bool(errors))
