"""Independent current-package structural checks. No network or product execution."""
from pathlib import Path
import json,csv,hashlib,re,sys
from jsonschema import Draft202012Validator
root=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2').resolve();errors=[];refs=0;schema_count=0

def resolve(base,ref):
 global refs
 f,_,frag=ref.partition('#');p=(base.parent/f).resolve() if f else base
 if not p.is_relative_to(root):raise ValueError('reference outside package')
 x=json.loads(p.read_text())
 if frag:
  for k in frag.lstrip('/').split('/'):
   k=k.replace('~1','/').replace('~0','~');x=x[int(k)] if isinstance(x,list) else x[k]
 refs+=1;return x

def walk(x):
 if isinstance(x,dict):
  for k,v in x.items():
   if k=='$ref' and isinstance(v,str):yield v
   yield from walk(v)
 elif isinstance(x,list):
  for v in x:yield from walk(v)
for p in sorted((root/'schemas').glob('*.json')):
 try:
  s=json.loads(p.read_text());Draft202012Validator.check_schema(s);schema_count+=1
  for ref in walk(s):
   if '://' not in ref:resolve(p,ref)
 except Exception as e:errors.append([str(p.relative_to(root)),str(e)[:250]])
rows=list(csv.DictReader(open(root/'DATA_DICTIONARY.csv')));ips=json.load(open(root/'INTERNAL_PROTOCOLS.json'))['protocols'];ipby={p['protocol_id']:p for p in ips};joins=0
for r in rows:
 try:
  resolve(root/'dictionary.json',r['schema_pointer'])
  p=ipby[r['protocol_id']];w=next(w for w in p['writes'] if w['field']==r['field'])
  if w['schema_pointer']!=r['schema_pointer']:raise ValueError('writer pointer mismatch')
  joins+=1
 except Exception as e:errors.append([r['entity']+'.'+r['field'],str(e)])
cat=json.load(open(root/'COMMAND_CATALOG.json'));ids=[o['id'] for o in cat['operations']]
if len(ids)!=len(set(ids)):errors.append(['duplicate public IDs'])
for o in cat['operations']:
 for k in ['request_schema','result_schema','error_schema']:
  try:resolve(root/'catalog.json',o[k])
  except Exception as e:errors.append([o['id'],k,str(e)])
reg=json.load(open(root/'schemas/registry-descriptor.schema.json'));descriptors=0
for o in cat['operations']:
 if 'registry_descriptor' in o:
  es=list(Draft202012Validator(reg).iter_errors(o['registry_descriptor']))
  errors.extend([[o['id'],'descriptor',e.message] for e in es]);descriptors+=1
st=list(csv.DictReader(open(root/'STATE_TRANSITIONS.csv')));stids={r['transition_id'] for r in st};ipjoins=0
for p in ips:
 for k in ['input_schema','output_schema']:
  try:resolve(root/'protocols.json',p['coordinator'][k]);ipjoins+=1
  except Exception as e:errors.append([p['protocol_id'],k,str(e)])
 for t in p.get('state_transitions',[]):
  if t.startswith('ST-') and t not in stids:errors.append([p['protocol_id'],'missing transition',t])
patterns=[r'-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----',r'gh[pousr]_[A-Za-z0-9]{30,}',r'(?<![A-Za-z0-9])\d{8,12}:[A-Za-z0-9_-]{30,}'];hits=[]
# Scan current v2 text, including synthetic fixture payloads. Pattern-only scan
# is bounded and does not assert universal secret/PII absence.
for p in root.rglob('*'):
 if not p.is_file():continue
 try:text=p.read_text()
 except UnicodeDecodeError:continue
 for pat in patterns:
  if re.search(pat,text):hits.append(str(p.relative_to(root)))
errors.extend([[p,'credential pattern match'] for p in hits])
report={'scope':'CURRENT_SCHEMA_META_LOCAL_REFS_DICTIONARY_WRITER_JOINS_AND_BOUNDED_SCAN_NOT_RUNTIME','counts':{'schema_count':schema_count,'local_refs_and_pointers':refs,'dictionary_fields':len(rows),'entity_count':len({r['entity'] for r in rows}),'writer_protocols':len(ips),'field_writer_joins':joins,'IP_schema_joins':ipjoins,'public_operations':len(ids),'explicit_registry_descriptors':descriptors,'transition_rows':len(st),'credential_pattern_hits':len(hits)},'rules_schema_sha256':hashlib.sha256((root/'schemas/rules.schema.json').read_bytes()).hexdigest(),'errors':errors,'runtime':'NOT_RUN','limit':'No business handler/cryptography/transaction execution or overall PASS; source/whole-record fixture checks reported separately.'}
(root/'evidence/streams/stream-3/STAGE_B_PARENT_CHECKS.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report,ensure_ascii=False));raise SystemExit(bool(errors))
