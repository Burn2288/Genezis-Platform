"""Generate synthetic schema boundary controls only; unresolved refs remain gaps."""
import argparse,copy,csv,datetime,hashlib,json,re
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--internal-output',type=Path);p.add_argument('--root',type=Path,required=True);p.add_argument('--matrix',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--source-sha',required=True);a=p.parse_args()
root=a.root;checker=FormatChecker()
@checker.checks('date-time')
def timestamp(v):
 if not isinstance(v,str):return True
 if not re.fullmatch(r'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z',v):return False
 try:datetime.datetime.fromisoformat(v.replace('Z','+00:00'));return True
 except ValueError:return False
resources=[]
for f in (root/'schemas').rglob('*.json'):
 d=json.loads(f.read_text());r=Resource.from_contents(d,default_specification=DRAFT202012)
 for name in [f.name,'schemas/'+f.name,d.get('$id',f.name)]:resources.append((name,r))
catalog=root/'EVENT_CATALOG.json'
if catalog.exists():
 d=json.loads(catalog.read_text());resources.extend((name,Resource.from_contents(d,default_specification=DRAFT202012)) for name in ['../EVENT_CATALOG.json','EVENT_CATALOG.json'])
registry=Registry().with_resources(resources)
def valid(s,v):return Draft202012Validator(s,registry=registry,format_checker=checker).is_valid(v)
def sample(s,resolver):
 if '$ref'in s:
  resolved=resolver.lookup(s['$ref']);return sample(resolved.contents,resolved.resolver)
 if 'const'in s:return s['const']
 if 'enum'in s:return s['enum'][0]
 for key in ['oneOf','anyOf']:
  if key in s and 'properties' not in s:
   branches=s[key]
   if any(b.get('type')=='null' for b in branches):return None
   return sample(branches[0],resolver)
 t=s.get('type')
 if isinstance(t,list):t=next((x for x in t if x!='null'),'null')
 if t=='object' or 'properties'in s:
  obj={k:sample(s.get('properties',{})[k],resolver) for k in s.get('required',[])}
  def overlay(properties):
   for k,v in properties.items():
    if k not in obj and k not in s.get('required',[]):continue
    combined={**s.get('properties',{}).get(k,{}),**v}
    if 'type'in v:combined={key:value for key,value in combined.items() if key not in ['anyOf','oneOf']}
    obj[k]=sample(combined,resolver)
  if 'oneOf'in s:overlay(s['oneOf'][0].get('properties',{}))
  for clause in s.get('allOf',[]):
   if '$ref'in clause:
    nested=resolver.lookup(clause['$ref']);other=sample(nested.contents,nested.resolver)
    if isinstance(other,dict):obj.update(other)
   elif 'if'in clause:
    branch=clause.get('then',{}) if valid(clause['if'],obj) else clause.get('else',{})
    overlay(branch.get('properties',{}))
  return obj
 if t=='array':return [sample(s['items'],resolver) for _ in range(s.get('minItems',0))]
 if t=='string':
  if s.get('format')=='date-time':return '2026-11-28T20:00:00Z'
  if s.get('pattern') in ['^[a-f0-9]{64}$','^[0-9a-f]{64}$']:return 'a'*64
  return 'x'*max(1,s.get('minLength',0))
 if t in ['integer','number']:return s.get('minimum',0)
 if t=='boolean':return False
 if t=='null':return None
 raise ValueError('No sample strategy: '+str(s)[:250])
def ptr(p):return '/'+ '/'.join(str(x).replace('~','~0').replace('/','~1') for x in p) if p else ''
matrix=list(csv.DictReader(a.matrix.open()));ids={(x['entity'],x['field']):x['field_acceptance_id'] for x in matrix}
rows=list(csv.DictReader((root/'DATA_DICTIONARY.csv').open()));vectors=[];base_by_entity={};base_gaps={}
owner_base_path=root/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json'
owner_bases={r['entity']:r['fixture'] for r in json.loads(owner_base_path.read_text()).get('entity_cases',[]) if 'fixture' in r} if owner_base_path.exists() else {}

for row in rows:
 entity,field=row['entity'],row['field'];path=root/'schemas'/f'{entity}.entity.schema.json';schema=json.loads(path.read_text());resolver=registry.resolver(path.name);fs=schema['properties'][field]
 if entity not in base_by_entity and entity not in base_gaps:
  try:
   base=copy.deepcopy(owner_bases[entity]) if entity in owner_bases else sample(schema,resolver);errors=list(Draft202012Validator(schema,registry=registry,format_checker=checker).iter_errors(base))
   if errors:raise ValueError('; '.join(e.message for e in errors)[:400])
   base_by_entity[entity]=base
  except Exception as e:base_gaps[entity]=str(e)
 fid=ids[(entity,field)];record={'id':fid,'entity':entity,'field':field,'mappedField':field,'canonicalSchemaCommit':a.source_sha,'schema':f'schemas/{path.name}','fieldSchemaPointer':'/properties/'+field,'fieldConstraints':fs,'runtimeStatus':'NOT_RUN','tests':[]}
 full=entity in base_by_entity
 record['wholeEntityValidationAvailable']=full
 if full:record['baseEntity']=base_by_entity[entity]
 else:record['wholeEntityGap']=base_gaps[entity]
 try:
  baseline=sample(fs,resolver)
 except Exception as e:
  record['status']='BLOCKED_UNRESOLVED_OR_UNSAMPLED_FIELD';record['gap']=str(e);vectors.append(record);continue
 tested_schema=schema if full else {'type':'object','properties':{field:fs},'required':[field]}
 base=copy.deepcopy(base_by_entity.get(entity,{field:baseline}));baseline=base.get(field,baseline)
 cases=[('baseline',baseline,True),('type_mismatch',{'unexpected':True} if not isinstance(baseline,dict) else 3,False)]
 if field in schema['required']:cases.append(('required_missing',None,False))
 nonnull=next((b for b in fs.get('anyOf',[]) if b.get('type')!='null'),fs)
 if 'enum'in nonnull:
  cases += [('enum_boundary',v,True) for v in nonnull['enum']]+[('enum_unknown','UNKNOWN_SCHEMA_CONTROL',False)]
 if 'minimum'in nonnull:cases += [('minimum_boundary',nonnull['minimum'],True),('minimum_minus_one',nonnull['minimum']-1,False)]
 if 'maximum'in nonnull:cases += [('maximum_boundary',nonnull['maximum'],True),('maximum_plus_one',nonnull['maximum']+1,False)]
 if 'minLength'in nonnull and not nonnull.get('pattern') and not nonnull.get('format'):
  cases += [('min_length_boundary','x'*nonnull['minLength'],True)]
  if nonnull['minLength']>0:cases += [('min_length_minus_one','x'*(nonnull['minLength']-1),False)]
 if 'maxLength'in nonnull and not nonnull.get('pattern') and not nonnull.get('format'):cases += [('max_length_boundary','x'*nonnull['maxLength'],True),('max_length_plus_one','x'*(nonnull['maxLength']+1),False)]
 if nonnull.get('format')=='date-time':cases += [('invalid_calendar','2026-02-29T20:00:00Z',False),('non_utc_offset','2026-11-28T20:00:00+02:00',False)]
 if any(b.get('type')=='null' for b in fs.get('anyOf',[])):cases.append(('nullable_null',None,True))
 for name,value,expected in cases:
  obj=copy.deepcopy(base)
  if name=='required_missing':obj.pop(field,None)
  else:obj[field]=value
  try:
   errors=list(Draft202012Validator(tested_schema,registry=registry,format_checker=checker).iter_errors(obj))
   # Cross-field requirements can legitimately reject a property-valid boundary.
   actual=not errors
   full_errors=errors
   scope='FULL_ENTITY' if full else 'EXACT_FIELD_PROJECTION'
   if actual!=expected and full:
    scope='EXACT_FIELD_PROJECTION_WITH_FULL_CONTEXT_COUNTEREXAMPLE'
    projected={'type':'object','properties':{field:fs},'required':[field] if field in schema['required'] else []}
    errors=list(Draft202012Validator(projected,registry=registry,format_checker=checker).iter_errors({field:value} if name!='required_missing' else {}))
    actual=not errors
   record['tests'].append({'mutation':name,'replacement':value,'expectedSchemaValid':expected,'observedSchemaValid':actual,'fieldConstraintExpectedValid':expected,'validationScope':scope,'fullContextErrors':[{'instancePointer':ptr(e.absolute_path),'schemaPointer':ptr(e.absolute_schema_path),'validator':e.validator,'message':e.message} for e in full_errors] if scope.endswith('COUNTEREXAMPLE') else [],'crossFieldConstraintAffectsExpectation':actual!=expected,'errors':[{'instancePointer':ptr(e.absolute_path),'schemaPointer':ptr(e.absolute_schema_path),'validator':e.validator,'message':e.message} for e in errors]})
  except Exception as e:record['tests'].append({'mutation':name,'status':'BLOCKED_REF','gap':str(e)})
 record['semanticGaps']=['Schema evidence does not execute authority, CAS, unique constraints, state transition, replay or transaction.']
 vectors.append(record)
a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(vectors,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({'fields':len(vectors),'entities_with_complete_valid_base':len(base_by_entity),'entity_base_gaps':base_gaps,'cases':sum(len(x['tests']) for x in vectors),'blocked_fields':sum(not x['tests'] for x in vectors)}))

if a.internal_output:
 protocols=json.loads((root/'INTERNAL_PROTOCOLS.json').read_text())['protocols'];internal=[];internal_gaps=[]
 for protocol in protocols:
  row={'procedure_id':protocol['protocol_id'],'runtime':'NOT_RUN','source_sha':a.source_sha}
  try:
   for part in ['request','result']:
    ref=protocol[part+'_schema'];resolved=registry.resolver().lookup(ref);value=sample(resolved.contents,resolved.resolver)
    errors=list(Draft202012Validator(resolved.contents,registry=registry,format_checker=checker).iter_errors(value))
    if errors:raise ValueError(part+': '+'; '.join(e.message for e in errors)[:500])
    row[part]=value
    required=resolved.contents.get('required',[])
    if not required:raise ValueError('No simple required-field negative strategy for '+ref)
    negative=copy.deepcopy(value);negative.pop(required[0])
    row['negative_'+part]={'value':negative,'mutation':'remove /'+required[0]}
   internal.append(row)
  except Exception as error:internal_gaps.append({'procedure_id':protocol['protocol_id'],'kind':'UNRESOLVED_OR_UNSAMPLED_INTERNAL_VECTOR','error':str(error)})
 a.internal_output.write_text(json.dumps({'source_sha':a.source_sha,'scope':'SYNTHETIC_SCHEMA_CONTROLS_ONLY_NOT_AUTHORITATIVE_SOURCE_RELATIONS','vectors':internal,'gaps':internal_gaps},indent=2)+'\n')
 print(json.dumps({'internal_controls':len(internal),'internal_gaps':internal_gaps}))
