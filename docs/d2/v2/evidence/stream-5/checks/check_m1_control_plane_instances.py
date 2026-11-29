"""M1 immutable-source full instance validation; no SQL, network, signature or crypto execution."""
import argparse,copy,datetime,hashlib,json,re
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
from source_provenance import verify
from inventory_namespaces import inventory_records
p=argparse.ArgumentParser(description=__doc__)
for name in ['root','fixtures','output','scope_report']:p.add_argument('--'+name.replace('_','-'),type=Path,required=True)
p.add_argument('--additional-schema',action='append',default=[],help='Exact additional source-declared private/preflight schema files; all definitions receive full controls')
p.add_argument('--realm-inventory',action='append',default=[],help='Optional explicit supplemental realm-only scope; default discovers all inventories')
p.add_argument('--strict',action='store_true',help='Fail on explicit scope gaps as well as mismatch/provenance errors');p.add_argument('--source-sha',required=True);p.add_argument('--source-manifest',type=Path,required=True);a=p.parse_args()
checker=FormatChecker()
@checker.checks('date-time')
def utc(v):
 if not isinstance(v,str):return True
 if not re.fullmatch(r'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z',v):return False
 try:datetime.datetime.fromisoformat(v.replace('Z','+00:00'));return True
 except ValueError:return False
schemas={};resources=[]
for path in sorted((a.root/'schemas').glob('*.json')):
 s=json.loads(path.read_text());schemas[path.name]=s;resource=Resource.from_contents(s,default_specification=DRAFT202012)
 for key in [path.name,'schemas/'+path.name,s.get('$id',path.name)]:resources.append((key,resource))
registry=Registry().with_resources(resources)
def valid(s,v):return Draft202012Validator(s,registry=registry,format_checker=checker).is_valid(v)
source_fixture_by_ref={}
source_positive_instances=[]
source_positive_seen=set()
source_fixture_files=[]
def collect_fixtures(value):
 if isinstance(value,dict):
  ref=value.get('schema');instance=value.get('instance',value.get('value'))
  if isinstance(ref,str) and ref.startswith('schemas/') and instance is not None:
   try:
    if valid({'$ref':ref},instance):
     source_fixture_by_ref.setdefault(ref,instance)
     key=(ref,json.dumps(instance,sort_keys=True))
     if key not in source_positive_seen:source_positive_seen.add(key);source_positive_instances.append((ref,instance))
   except Exception:pass
  for v in value.values():collect_fixtures(v)
 elif isinstance(value,list):
  for v in value:collect_fixtures(v)
for path in sorted(a.root.glob('evidence/**/OP_BOUNDARY_VECTORS.json'))+sorted(a.root.glob('evidence/**/COLD_RESTORE_VECTORS.json'))+sorted(a.root.glob('evidence/**/PERSONAL_RESOURCE_SOURCE_CHECKS.json'))+sorted(a.root.glob('evidence/**/NATIVE_CASES.json'))+sorted(a.root.glob('evidence/stream-4/**/FINITE_CASES.json')):
 source_fixture_files.append(path);collect_fixtures(json.loads(path.read_text()))
def sample(s,resolver,overrides=None,depth=0):
 if depth>40:raise ValueError('finite synthesis depth exceeded')
 if '$ref' in s:
  r=resolver.lookup(s['$ref'])
  base_uri=getattr(resolver,'_base_uri','')
  full_ref=s['$ref'] if not s['$ref'].startswith('#') else base_uri.split('#')[0]+s['$ref']
  candidates=[v for k,v in source_fixture_by_ref.items() if k==full_ref or k.removeprefix('schemas/')==full_ref]
  if candidates and not overrides:return copy.deepcopy(candidates[0])
  return sample(r.contents,r.resolver,overrides,depth+1)
 if 'const'in s:return s['const']
 if 'enum'in s:return s['enum'][0]
 for keyword in ['oneOf','anyOf']:
  if keyword in s and 'properties'not in s:return sample(s[keyword][0],resolver,overrides,depth+1)
 t=s.get('type','object'if'properties'in s else None)
 if isinstance(t,list):t=t[0]
 if t=='object':
  value={k:sample(s['properties'][k],resolver,depth=depth+1)for k in s.get('required',[])}
  if overrides:value.update(overrides)
  def overlay(branch):
   for k,prop in branch.get('properties',{}).items():
    if k not in value and k not in branch.get('required',[]):continue
    merged={**s.get('properties',{}).get(k,{}),**prop}
    if 'type'in prop:
     for x in ['anyOf','oneOf']:merged.pop(x,None)
    value[k]=sample(merged,resolver,depth=depth+1)
  for clause in s.get('allOf',[]):
   if 'if'in clause:overlay(clause.get('then',{})if valid(clause['if'],value)else clause.get('else',{}))
  return value
 if t=='array':
  arr=[sample(s['items'],resolver,depth=depth+1)for _ in range(s.get('minItems',0))]
  if s.get('uniqueItems') and len(arr)>1:
   for i,item in enumerate(arr):
    if isinstance(item,str):arr[i]=chr(97+i)*len(item)
    elif isinstance(item,dict) and 'signature' in item:item['signature']=chr(97+i)*len(item['signature'])
    else:raise ValueError('unique-array synthesis needs explicit source fixture')
  return arr
 if t in ['integer','number']:return s.get('minimum',s.get('exclusiveMinimum',-1)+1 if 'exclusiveMinimum'in s else 0)
 if t=='null':return None
 if t=='boolean':return False
 if t=='string':
  if s.get('format')=='date-time':return '2026-11-28T20:01:00Z'
  if s.get('format')in ['uri','uri-reference']:return 'https://synthetic.invalid'
  pat=s.get('pattern','')
  if pat=='^/':return '/synthetic'
  if pat in ['^-?[1-9][0-9]{0,19}$','^[1-9][0-9]{0,19}$']:return '1'
  if pat=='^[A-Za-z0-9_-]{42}[AEIMQUYcgkosw048]$':return 'A'*43
  if 'A-Za-z0-9_-' in pat and pat.count('.')==2:return 'syntheticHeader.syntheticPayload.syntheticSignature'
  if 'file:'in pat:return 'file:///synthetic_reference?version=1'
  if pat.startswith('^custody-key:'):return 'custody-key:synthetic_key:1'
  for length in [8,16,24,40,43,64,86]:
   if '{'+str(length)+'}'in pat:return 'a'*length
  return 'x'*max(1,s.get('minLength',0))
 if not s:return {} # unconstrained schema is explicitly a gap, never a negative-control PASS
 raise ValueError('unsupported synthesis '+str(s)[:180])
inv=json.loads((a.root/'OPERATIONAL_INVENTORY.json').read_text()) if not a.realm_inventory else {'records':[]};byob=json.loads((a.root/'BYOB_INVENTORY.json').read_text()) if not a.realm_inventory else {'records':[]};targets={}
for row in inv['records']:targets[row['schema']]=dict(kind='OPERATIONAL_INVENTORY_RECORD',record=row['record'])
for row in byob['records']:targets[row['schema']]=dict(kind='BYOB_INVENTORY_RECORD',record=row['name'])
# Discover every published operational realm, including OP/cold recovery. Inventories
# are denominator inputs; filename custody matching cannot silently omit new realms.
extra_inventories={}
for path in sorted(a.root.glob('*INVENTORY.json')):
 if path.name in ['OPERATIONAL_INVENTORY.json','BYOB_INVENTORY.json'] or (a.realm_inventory and path.name not in a.realm_inventory):continue
 document=json.loads(path.read_text())
 if not isinstance(document,dict) or 'records' not in document:continue
 extra_inventories[path.name]=document
 for row in inventory_records(document,a.root):
  if row.get('schema'):targets.setdefault(row['schema'],dict(kind='DISCOVERED_REALM_INVENTORY_RECORD',record=row.get('record',row.get('name')),inventory=path.name))
port_catalogs={}
for name in ['OP_CONTRACTS.json','OP_INTERNAL_PORTS.json','COLD_RESTORE_PORTS.json']:
 path=a.root/name
 if a.realm_inventory and ((name.startswith('OP_') and 'OP_INVENTORY.json' not in a.realm_inventory) or (name.startswith('COLD_') and 'COLD_RESTORE_INVENTORY.json' not in a.realm_inventory)):continue
 if path.exists():port_catalogs[name]=json.loads(path.read_text())
internal_document=a.root/'INTERNAL_PROTOCOLS.json'
if not a.realm_inventory and internal_document.exists():
 port_catalogs['INTERNAL_PROTOCOLS.json']={k:v for k,v in json.loads(internal_document.read_text()).items() if k!='protocols'}
def schema_refs(value):
 if isinstance(value,dict):
  for k,v in value.items():
   if k.endswith('schema') and isinstance(v,str) and v.startswith('schemas/'):yield v
   else:yield from schema_refs(v)
 elif isinstance(value,list):
  for v in value:yield from schema_refs(v)
library_files=set()
for name,document in port_catalogs.items():
 for ref in schema_refs(document):
  file=ref.split('#')[0].removeprefix('schemas/')
  if '#'not in ref and file in schemas and '$defs'in schemas[file] and 'type'not in schemas[file]:
   library_files.add(file);continue
  targets.setdefault(ref,dict(kind='DISCOVERED_REALM_PUBLIC_PRIVATE_PORT',record=ref.split('/')[-1],catalog=name))
realm_schema_files={ref.split('#')[0].removeprefix('schemas/') for ref in targets}
# Explicit instance-validation scope: each definition, including errors, private sealed handler,
# trusted prepare/status, and MOD06 internal custody writers. No inferred SQL mapping.
inventory_writer_files={row['writer_schema'].split('#')[0].removeprefix('schemas/') for row in byob['records'] if row.get('writer_schema')}
files=sorted((set() if a.realm_inventory else {n for n in schemas if n=='operational-records.schema.json' or 'custody' in n or 'sealed_credential' in n})|inventory_writer_files|realm_schema_files|set(a.additional_schema)|library_files)
for name in files:
 if name not in schemas:continue # Unresolved source ref remains a target and explicit gap below.
 if not schemas[name].get('$defs'):targets.setdefault('schemas/'+name,dict(kind='DISCOVERED_CUSTODY_ENTITY_ROOT',record=name))
 for definition in schemas[name].get('$defs',{}):targets.setdefault('schemas/'+name+'#/$defs/'+definition,dict(kind='EXPLICIT_PUBLIC_PRIVATE_PORT_OR_HELPER',record=definition))
checks=[];gaps=[];fixtures=[];scope=[]
def check(ref,label,value,expected):
 errors=list(Draft202012Validator({'$ref':ref},registry=registry,format_checker=checker).iter_errors(value));observed=not errors
 intended=None
 if ':required:' in label:
  field=label.rsplit(':required:',1)[1];intended=any(e.validator=='required' and e.instance==value and field in e.validator_value and field not in value for e in errors)
 elif label.endswith(':unknown-property'):intended=any(e.validator=='additionalProperties' and 'm1_unknown_field' in e.message for e in errors)
 if intended is False:gaps.append({'schema':ref,'reason':['Negative rejected without intended required/unknown-property violation: '+label]})
 case={'intended_violation_verified':intended,'id':label,'schema':ref,'instance':value,'expected_valid':expected,'observed_valid':observed,'errors':[{'instance_path':list(e.absolute_path),'schema_path':list(e.absolute_schema_path),'message':e.message}for e in errors]};checks.append(case);return observed
for ref,meta in sorted(targets.items()):
 start=len(checks);status='FULL_INSTANCE_POSITIVE_AND_NEGATIVE';reason=[]
 try:
  resolved=registry.resolver().lookup(ref);s=resolved.contents;base=copy.deepcopy(source_fixture_by_ref[ref]) if ref in source_fixture_by_ref else sample(s,resolved.resolver)
  if not check(ref,ref+':positive',base,True):raise ValueError('Synthesized full instance rejected; needs explicit authored fixture, not a source defect claim')
  fixtures.append({'schema':ref,'kind':meta['kind'],'value':base})
  for keyword in ['oneOf','anyOf']:
   for i,branch in enumerate(s.get(keyword,[])):
    variant=sample(branch,resolved.resolver);check(ref,ref+':'+keyword+':'+str(i),variant,True)
  # Wrong root type is a real full instance negative unless schema accepts it.
  negative=[]
  for bad in [None,[],False,7,'SYNTHETIC_WRONG_ROOT']:
   if not valid({'$ref':ref},bad):negative.append(bad);break
  if negative:check(ref,ref+':wrong-root',negative[0],False)
  else:reason.append('UNCONSTRAINED_SCHEMA_ACCEPTS_ALL_ROOT_TYPES; no rejectable root negative')
  for field in s.get('required',[]):
   bad=copy.deepcopy(base);bad.pop(field,None);check(ref,ref+':required:'+field,bad,False)
  if s.get('additionalProperties') is False:
   bad=copy.deepcopy(base);bad['m1_unknown_field']=True;check(ref,ref+':unknown-property',bad,False)
  # Every literal top-level enum/conditional discriminator gets a full-record variant.
  for field,prop in s.get('properties',{}).items():
   for v in prop.get('enum',[]):
    obj=sample(s,resolved.resolver,{field:v});check(ref,ref+':enum:'+field+':'+str(v),obj,True)
  if reason:status='EXPLICIT_GAP'
 except Exception as e:status='EXPLICIT_GAP';reason.append(str(e))
 if reason:gaps.append({'schema':ref,'kind':meta['kind'],'reason':reason})
 scope.append({'schema':ref,**meta,'status':status,'reason':reason,'positive_instances':sum(c['expected_valid']for c in checks[start:]),'negative_instances':sum(not c['expected_valid']for c in checks[start:])})
# All source files, including inventories and source manifest entries, are Git byte checked.
for index,(ref,instance) in enumerate(source_positive_instances):
 if ref in targets:check(ref,ref+':source-full-shape:'+str(index),instance,True)
provenance=verify(a.root,[a.root/'OPERATIONAL_INVENTORY.json',a.root/'BYOB_INVENTORY.json',*[a.root/n for n in extra_inventories],*[a.root/n for n in port_catalogs],*source_fixture_files,*list((a.root/'schemas').glob('*.json'))],a.source_sha,a.source_manifest)
limits=['Schema instances only; not SQL constraints/transactions/CAS/role grants','No signature verification, encryption, provider call, HTTP route or procedure execution','Enum-valid instances do not prove legal edges, temporal guards or authority','Synthetic strings/signatures/ciphertext-shaped data are public fixtures, never credentials','All declared targets have positive/negative full instances or explicit gap; field-boundary and semantic completeness not claimed']
a.fixtures.write_text(json.dumps({'source_sha':a.source_sha,'runtime':'NOT_RUN','scope':limits,'full_positive_fixtures':fixtures,'cases':checks},indent=2)+'\n')
a.scope_report.write_text(json.dumps({'source_sha':a.source_sha,'runtime':'NOT_RUN','source_manifest_entries':len(json.loads(a.source_manifest.read_text())['files']),'operational_inventory_records':len(inv['records']),'byob_inventory_records':len(byob['records']),'additional_realm_inventory_records':{n:len(d['records'])for n,d in extra_inventories.items()},'additional_realm_transient_codecs':{n:len(d.get('transient_codecs',[]))for n,d in extra_inventories.items()},'scope':scope,'gaps':gaps,'limits':limits,'companion_product_fields':'The four BYOB product entities and public/internal child schemas overlap product review; no new-field or denominator increment is inferred','discovery':{'custody_named_schema_files':sorted(n for n in schemas if 'custody' in n or 'sealed_credential' in n),'realm_port_catalogs':list(port_catalogs),'explicit_additional_source_schema_files':a.additional_schema,'rule':'All discovered *INVENTORY records and OP/cold port/catalog schema refs, every definition in their schema files; All OPERATIONAL_INVENTORY and BYOB_INVENTORY schema pointers and every BYOB writer_schema; every definition in operational-records; all definitions or root instance of every schema filename containing custody or sealed_credential. Other schemas loaded solely for ref resolution/provenance.', 'explicit_port_schema_files':files,'excluded_schema_files':sorted(set(schemas)-set(files)-{r[8:].split('#')[0] for r in targets}),'excluded_custody_ports':[], 'unmapped_custody_schema_files':sorted(n for n in schemas if ('custody' in n or 'sealed_credential' in n) and n not in files and 'schemas/'+n not in targets)}},indent=2)+'\n')
mismatches=[c for c in checks if c['expected_valid']!=c['observed_valid']]
report={'source_sha':a.source_sha,'runtime':'NOT_RUN','explicit_realm_only_scope':a.realm_inventory,'status':('INSTANCE_CHECKS_INCOMPLETE_MISMATCH'if mismatches else'INSTANCE_CHECKS_COMPLETE_WITH_EXPLICIT_GAPS'if gaps else'INSTANCE_CHECKS_COMPLETE'),'provenance':provenance,'counts':{'targets':len(targets),'operational_inventory_records':len(inv['records']),'byob_inventory_records':len(byob['records']),'additional_realm_inventory_records':{n:len(d['records'])for n,d in extra_inventories.items()},'additional_realm_transient_codecs':{n:len(d.get('transient_codecs',[]))for n,d in extra_inventories.items()},'positive_instances':sum(c['expected_valid']for c in checks),'negative_instances':sum(not c['expected_valid']for c in checks),'checks':len(checks),'mismatches':len(mismatches),'explicit_gaps':len(gaps)},'mismatches':mismatches,'positive_failure_interpretation':'A rejected synthesized positive/enum/union variant is a source-or-generator alignment diagnostic requiring review, never schema metacheck success or automatic source-defect proof','negative_violation_path_checks':{'required_or_unknown_verified':sum(c['intended_violation_verified'] is True for c in checks),'intended_violation_failures':sum(c['intended_violation_verified'] is False for c in checks)},'gaps':gaps,'limits':limits,'sha256':{str(path):hashlib.sha256(path.read_bytes()).hexdigest()for path in [Path(__file__),Path(__file__).with_name('inventory_namespaces.py'),Path(__file__).with_name('source_provenance.py'),a.fixtures,a.scope_report]}}
a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report['counts']));raise SystemExit(bool(mismatches or provenance['failures'] or (a.strict and gaps)))
