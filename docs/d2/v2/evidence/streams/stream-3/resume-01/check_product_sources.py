"""Finite documentary coherence checks only. No SQL, product handlers or network.
Run from repository root with PYTHONDONTWRITEBYTECODE=1.
"""
from pathlib import Path
import json,csv,re,hashlib,subprocess,sys,importlib.metadata
from urllib.parse import unquote
from jsonschema import Draft202012Validator
R=Path('docs/d2/v2');O=R/'evidence/streams/stream-3/resume-01';used=set();checks=[]
def read(p):
 p=Path(p);used.add(p);return p.read_bytes()
def js(p):return json.loads(read(p))
def rows(p):return list(csv.DictReader(read(p).decode().splitlines()))
def check(name,valid,details=None):checks.append({'check':name,'valid':bool(valid),'details':details})
cat=js(R/'COMMAND_CATALOG.json');ops={o['id']:o for o in cat['operations']};ip=js(R/'INTERNAL_PROTOCOLS.json');ips={p['entity']:p for p in ip['protocols']};dd=rows(R/'DATA_DICTIONARY.csv');ddl=read(R/'09_DATA.md').decode();tables={m[0]:m[1]for m in re.findall(r'CREATE TABLE (\w+)\s*\((.*?)\n\);',ddl,re.S)}
schemas={p.name:js(p)for p in sorted((R/'schemas').glob('*.json'))}
for name,s in schemas.items():
 try:Draft202012Validator.check_schema(s);valid=True
 except Exception as e:valid=False
 check('schema meta '+name,valid)
 def refs(x):
  if isinstance(x,dict):
   if '$ref'in x:yield x['$ref']
   for v in x.values():yield from refs(v)
  elif isinstance(x,list):
   for v in x:yield from refs(v)
 for ref in refs(s):
  if ref.startswith('https:'):continue
  file,_,ptr=ref.partition('#');t=schemas.get(file or name)
  if t is None and file:
   target=(R/'schemas'/file).resolve()
   if target.is_relative_to(R.resolve()) and target.is_file():t=js(target)
  try:
   assert t is not None
   for part in ptr.lstrip('/').split('/')if ptr else []:t=t[int(part)]if isinstance(t,list)else t[unquote(part).replace('~1','/').replace('~0','~')]
   valid=True
  except (AssertionError,KeyError,IndexError,ValueError,TypeError):valid=False
  check('local ref '+name+' '+ref,valid)
for entity in sorted({v['entity']for v in dd}):
 f={v['field']:v for v in dd if v['entity']==entity};s=schemas[entity+'.entity.schema.json'];p=ips[entity]
 check('dictionary equals closed entity '+entity,set(f)==set(s['properties'])==set(s['required']) and s.get('additionalProperties')is False)
 check('writer exact owned fields '+entity,set(f)=={w['field']for w in p['writes']})
 check('own literal calls_writer '+entity,p['coordinator']['calls_writer']==p['protocol_id'])
 check('root commands registered '+entity,all(z in ops for z in p['coordinator']['root_commands']))
 check('DDL table '+entity,entity in tables)
 if entity not in tables:continue
 for field,v in f.items():
  m=re.search(r'^\s*'+re.escape(field)+r'\s+([^,\n]+)',tables[entity],re.M);typ=m[1].split()[0]if m else None;expected=v['sql_type'];compatible=typ==expected or (expected=='text' and typ and typ.startswith('varchar('))
  check('DDL type '+entity+'.'+field,compatible,{'expected':expected,'actual':typ}if not compatible else None)
  if m:check('DDL nullability '+entity+'.'+field,('NOT NULL'in m[1])==(v['nullable']=='False'))
for entity,fields in {'resource_control_attempt':['binding_version','binding_epoch','credential_epoch'],'resource_control_evidence':['binding_epoch','credential_epoch']}.items():
 for field in fields:
  v=next(x for x in dd if x['entity']==entity and x['field']==field);check('chief numeric nullable '+entity+'.'+field,v['sql_type']=='bigint'and v['nullable']=='True')
for f in ['AGENTS.md','docs/auditor/OWNER_DIRECTIVES/2026-11-29_D2-RESUME-01.txt','CURRENT_D2R1_TASK.md','docs/d2/v2/CURRENT_D2R1_TASK.md','docs/d2/v2/MANIFEST.json','docs/d2/v2/MACHINE_READABLE_INDEX.json','docs/d2/v2/OP_STORAGE.md']:
 b=subprocess.check_output(['git','show','7000614147ee37b1b3ea297880a5f8a4b232acf3:'+f]);check('preserved chief/other editor bytes '+f,read(f)==b)
# These prevent the formerly missing fixture and stale copy metadata from returning.
export=ops['CR-13.export.download.issue.v1'];check('download issue has complete examples',all('valid_'+z in export.get('examples',{})for z in ['request','result','error']))
check('download source not pure read',export['kind']=='mutation'and export['registry_descriptor']['handler_reference']=='COORD-export-download-receipt.v1')
check('immutable touch vs mutable self-report disposition',ips['attribution_touch']['state_transitions']==['N/A_ATOMIC_VALUE_CAS'])
check('empty analytics producer reachable','CR-01.project.create.v1'in ips['analytics_projection_head']['coordinator']['root_commands'])
check('analytics unique exact community','UNIQUE (tenant_id,community_id)'in tables.get('analytics_projection_head',''))
# Source inventory includes this checker and actual validation-library versions.
used.add(Path(__file__))
parent_sha=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()
normalized=sorted({p.resolve().relative_to(Path.cwd().resolve()) for p in used})
input_rows=[{'path':str(p),'sha256':hashlib.sha256(p.read_bytes()).hexdigest()}for p in normalized]
exact=True
for p in normalized:
 result=subprocess.run(['git','show',parent_sha+':'+str(p)],capture_output=True)
 if result.returncode or result.stdout!=p.read_bytes():exact=False
report={'scope':'DOCUMENTARY_PRODUCT_SOURCE_COHERENCE_NOT_SQL_OR_RUNTIME','source_sha':parent_sha if exact else None,'source_parent_sha':parent_sha,'all_inputs_identical_to_source_commit':exact,'inputs':input_rows,'dependencies':{'python':sys.version,'jsonschema':importlib.metadata.version('jsonschema'),'referencing':importlib.metadata.version('referencing')},'summary':{'checks':len(checks),'failures':sum(not x['valid']for x in checks)},'checks':checks,'runtime':'NOT_RUN','SQL':'NOT_RUN','achieved_level':'NONE'}
(O/'PRODUCT_SOURCE_CHECK.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(report['summary']);print(json.dumps([x for x in checks if not x['valid']],ensure_ascii=False)[:3000]);sys.exit(bool(report['summary']['failures']))
