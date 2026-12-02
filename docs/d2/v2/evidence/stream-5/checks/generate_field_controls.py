"""Generate synthetic schema boundary controls only; unresolved refs remain gaps."""
import argparse,copy,csv,datetime,hashlib,json,re
from pathlib import Path
from field_positive_contexts import select_context
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--field-id',action='append',default=[]);p.add_argument('--internal-id',action='append',default=[]);p.add_argument('--report',type=Path);p.add_argument('--strict',action='store_true');p.add_argument('--internal-output',type=Path);p.add_argument('--root',type=Path,required=True);p.add_argument('--matrix',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--source-sha',required=True);a=p.parse_args()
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
  pattern=s.get('pattern','')
  if 'file:'in pattern:return 'file:///synthetic_reference?version=1'
  if pattern.startswith('^custody-key:'):return 'custody-key:synthetic_reference:1'
  for length in [8,16,24,40,43,64,86]:
   if '{'+str(length)+'}'in pattern:return ('0'if length==24 else 'a'if length in [40,64]else 'A')*length
  if s.get('format')=='uri':return 'https://fixture.invalid'
  if pattern=='^/':return '/synthetic'
  if pattern.startswith('^[0-9]'):return '1'
  return 'x'*max(1,s.get('minLength',0))
 if t in ['integer','number']:return s.get('minimum',0)
 if t=='boolean':return False
 if t=='null':return None
 raise ValueError('No sample strategy: '+str(s)[:250])
def ptr(p):return '/'+ '/'.join(str(x).replace('~','~0').replace('/','~1') for x in p) if p else ''
matrix=list(csv.DictReader(a.matrix.open()));ids={(x['entity'],x['field']):x['field_acceptance_id'] for x in matrix}
rows=list(csv.DictReader((root/'DATA_DICTIONARY.csv').open()));vectors=[];base_by_entity={};base_gaps={};generation_gaps=[]
keys=[(r['entity'],r['field'])for r in rows]
if len(set(keys))!=len(keys):generation_gaps.append({'kind':'DUPLICATE_DICTIONARY_FIELD'})
for key in keys:
 if key not in ids:generation_gaps.append({'kind':'FIELD_ID_MAPPING_MISSING','entity':key[0],'field':key[1]})

owner_base_path=root/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json'
published_records=json.loads(owner_base_path.read_text()).get('entity_cases',[])+json.loads(owner_base_path.read_text()).get('transition_cases',[]) if owner_base_path.exists() else []
owner_bases={r['entity']:r['fixture'] for r in json.loads(owner_base_path.read_text()).get('entity_cases',[]) if 'fixture' in r} if owner_base_path.exists() else {}

for row in rows:
 if a.field_id and ids.get((row['entity'],row['field']))not in a.field_id:continue
 entity,field=row['entity'],row['field'];path=root/'schemas'/f'{entity}.entity.schema.json';schema=json.loads(path.read_text());resolver=registry.resolver(path.name);fs=schema['properties'][field]
 if entity not in base_by_entity and entity not in base_gaps:
  try:
   base=copy.deepcopy(owner_bases[entity]) if entity in owner_bases else sample(schema,resolver);errors=list(Draft202012Validator(schema,registry=registry,format_checker=checker).iter_errors(base))
   if errors:raise ValueError('; '.join(e.message for e in errors)[:400])
   base_by_entity[entity]=base
  except Exception as e:base_gaps[entity]=str(e)
 fid=ids.get((entity,field),'UNMAPPED:'+entity+'.'+field);record={'id':fid,'entity':entity,'field':field,'mappedField':field,'canonicalSchemaCommit':a.source_sha,'schema':f'schemas/{path.name}','fieldSchemaPointer':'/properties/'+field,'fieldConstraints':fs,'runtimeStatus':'NOT_RUN','tests':[],'baseSource':'published entity_cases fixture'if entity in owner_bases else 'synthetic schema sample','historicalControlSource':'37f3f1235c09f7c519581235a39dbb3a9c419678 docs/d2/v2/examples/FIELD_VECTORS.json'}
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
 cases=[('baseline',baseline,True)]
 resolved_fs=resolver.lookup(fs['$ref']).contents if '$ref'in fs else fs
 typed=next((b for b in resolved_fs.get('anyOf',[])if b.get('type')!='null'),resolved_fs)
 wrong={'unexpected':True}if typed.get('type')!='object'else 3
 if not Draft202012Validator(fs,registry=registry,format_checker=checker).is_valid(wrong):
  cases.append(('type_mismatch'if 'type'in typed else 'enum_non_member_type',wrong,False))
 else:record['typeNegativeLimitation']='No incompatible type chosen for this schema; no rejection fabricated.'
 if entity=='evaluation_reservation' and field in {'compute_units','compute_upper_bound'} and resolved_fs.get('const')==10000:
  record['historicalBoundaryDisposition']={'old_source':'fdaed342252a3ea2b382304b9e1ba84c1c9fbb54','old_fixture':'examples/M1_FIELD_VECTORS.json','old_minimum':1,'old_expected_valid':True,'current_write_const':10000,'disposition':'Old positive expectation preserved in immutable history; value1 is explicitly rejected for selected current E1 write domain, not replaced silently or marked N/A.'}
  cases.append(('historical_minimum_one_current_write_rejected',1,False))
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
   context_note=None
   if expected and errors and full:
    for candidate, note in select_context(entity,field,value,base,published_records):
     assert candidate[field] == value
     candidate_errors=list(Draft202012Validator(tested_schema,registry=registry,format_checker=checker).iter_errors(candidate))
     if not candidate_errors:
      obj=candidate;errors=[];context_note=note;break
   # Cross-field requirements can legitimately reject a property-valid boundary.
   actual=not errors
   full_errors=errors
   scope='FULL_ENTITY' if full else 'EXACT_FIELD_PROJECTION'
   if actual!=expected and full:
    scope='EXACT_FIELD_PROJECTION_WITH_FULL_CONTEXT_COUNTEREXAMPLE'
    projected={'type':'object','properties':{field:fs},'required':[field] if field in schema['required'] else []}
    errors=list(Draft202012Validator(projected,registry=registry,format_checker=checker).iter_errors({field:value} if name!='required_missing' else {}))
    actual=not errors
   record['tests'].append({'fullInstance':obj if context_note else None,'contextSelection':context_note,'expectedValidators':['const'] if not expected and 'const' in resolved_fs and (name=='enum_non_member_type' or name=='historical_minimum_one_current_write_rejected') else None,'mutation':name,'replacement':value,'expectedSchemaValid':expected,'observedSchemaValid':actual,'fieldConstraintExpectedValid':expected,'wholeEntityObservedValid':not full_errors,'supplementaryPropertyOnly':scope!='FULL_ENTITY','validationScope':scope,'fullContextErrors':[{'instancePointer':ptr(e.absolute_path),'schemaPointer':ptr(e.absolute_schema_path),'validator':e.validator,'message':e.message} for e in full_errors] if scope.endswith('COUNTEREXAMPLE') else [],'crossFieldConstraintAffectsExpectation':actual!=expected,'errors':[{'instancePointer':ptr(e.absolute_path),'schemaPointer':ptr(e.absolute_schema_path),'validator':e.validator,'message':e.message} for e in errors]})
  except Exception as e:record['tests'].append({'mutation':name,'status':'BLOCKED_REF','gap':str(e)})
 record['semanticGaps']=['Schema evidence does not execute authority, CAS, unique constraints, state transition, replay or transaction.']
 vectors.append(record)
a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(vectors,ensure_ascii=False,indent=2)+'\n')
summary={'source_sha':a.source_sha,'affected_field_ids':a.field_id,'affected_internal_ids':a.internal_id,'fields':len(vectors),'dictionary_fields':len(rows),'entities':len({r['entity']for r in rows}),'generation_gaps':generation_gaps,'entity_base_gaps':base_gaps,'cases':sum(len(x['tests'])for x in vectors),'blocked_fields':sum(not x['tests']for x in vectors),'mismatches':sum(t.get('observedSchemaValid')!=t.get('expectedSchemaValid')for v in vectors for t in v['tests']if 'expectedSchemaValid'in t),'runtime':'NOT_RUN'}
print(json.dumps({'fields':len(vectors),'entities_with_complete_valid_base':len(base_by_entity),'entity_base_gaps':base_gaps,'cases':sum(len(x['tests']) for x in vectors),'blocked_fields':sum(not x['tests'] for x in vectors)}))

if a.internal_output:
 published_path=root/'evidence/streams/stream-3/R1_INTERNAL_VECTORS.json'
 published_rows=json.loads(published_path.read_text()).get('vectors',[])if published_path.exists()else[]
 published={r['protocol_id']:(i,r)for i,r in enumerate(published_rows)}
 def changes(before,after,validator):
  """Name only independently proven violations, also present in the full negative.

  Incidental schema-valid differences must never be described as denial causes.
  Compound source examples are retained separately; generated controls use one
  required-field removal from the exact validated positive base.
  """
  def flat(errors):
   for error in errors:
    yield error
    yield from flat(error.context)
  def pointer(parts):return ''.join('/'+str(k).replace('~','~0').replace('/','~1')for k in parts)
  def diffs(left,right,parts=()):
   if isinstance(left,dict)and isinstance(right,dict):
    for key in sorted(left.keys()-right.keys()):yield ('remove',parts+(key,))
    for key in sorted(right.keys()-left.keys()):yield ('add',parts+(key,))
    for key in sorted(left.keys()&right.keys()):yield from diffs(left[key],right[key],parts+(key,))
   elif left!=right:yield ('replace',parts)
  def matching(errors,operation,parts):
   found=[]
   for error in flat(errors):
    location=tuple(error.absolute_path)
    if operation=='remove'and error.validator=='required'and location==parts[:-1]and parts[-1]in error.validator_value:found.append(error)
    elif operation=='add'and error.validator=='additionalProperties'and location==parts[:-1]and repr(parts[-1])in error.message:found.append(error)
    elif operation=='replace'and error.validator in ['type','enum','const','pattern','format','minimum','maximum','minLength','maxLength','anyOf','oneOf']and location[:len(parts)]==parts:found.append(error)
   return found
  if list(validator.iter_errors(before)):raise ValueError('Negative control base is invalid')
  compound=list(validator.iter_errors(after));found=[]
  for operation,parts in diffs(before,after):
   isolated=copy.deepcopy(before);target=isolated;source=after
   for key in parts[:-1]:target=target[key];source=source[key]
   if operation=='remove':del target[parts[-1]]
   elif parts:target[parts[-1]]=copy.deepcopy(source[parts[-1]])
   else:isolated=copy.deepcopy(after)
   exact=matching(list(validator.iter_errors(isolated)),operation,parts)
   shared=matching(compound,operation,parts)
   keywords={e.validator for e in exact}&{e.validator for e in shared}
   if not keywords:raise ValueError('Unproven schema-negative mutation: '+pointer(parts))
   found.append({'operation':operation,'pointer':pointer(parts),'expectedValidator':sorted(keywords)[0]})
  if not found:raise ValueError('Negative control has no proven mutation')
  return found
 protocols=json.loads((root/'INTERNAL_PROTOCOLS.json').read_text())['protocols'];internal=[];internal_gaps=[]
 for protocol in protocols:
  if a.internal_id and protocol['protocol_id']not in a.internal_id:continue
  row={'procedure_id':protocol['protocol_id'],'runtime':'NOT_RUN','source_sha':a.source_sha}
  try:
   for part in ['request','result','error']:
    ref=protocol[part+'_schema'];resolved=registry.resolver().lookup(ref)
    published_entry=published.get(protocol['protocol_id'])
    if published_entry:
     index,published_row=published_entry;value=copy.deepcopy(published_row['cases'][part]['positive']);row['sourceFixture']=str(published_path.relative_to(root))+'#/vectors/'+str(index)
    else:value=sample(resolved.contents,resolved.resolver)
    errors=list(Draft202012Validator({'$ref':ref},registry=registry,format_checker=checker).iter_errors(value))
    if errors:raise ValueError(part+': '+'; '.join(e.message for e in errors)[:500])
    row[part]=value
    required=resolved.contents.get('required',[])
    validator=Draft202012Validator({'$ref':ref},registry=registry,format_checker=checker)
    source_negative=copy.deepcopy(published_entry[1]['cases'][part]['negative'])if published_entry else None
    if source_negative is not None and validator.is_valid(source_negative):raise ValueError(part+': declared schema-negative source case was accepted')
    if required:
     negative=copy.deepcopy(value);negative.pop(required[0])
    elif source_negative is not None:negative=copy.deepcopy(source_negative)
    else:raise ValueError('No simple required-field negative strategy for '+ref)
    row['negative_'+part]={'value':negative,'mutations':changes(value,negative,validator),'expectedSchemaValid':False}
    if source_negative is not None:
     row['negative_'+part]['sourceCompoundNegative']={'value':source_negative,'expectedSchemaValid':False,'role':'Original published compound rejection; incidental differences are not named denial causes'}


   internal.append(row)
  except Exception as error:internal_gaps.append({'procedure_id':protocol['protocol_id'],'kind':'UNRESOLVED_OR_UNSAMPLED_INTERNAL_VECTOR','error':str(error)})
 a.internal_output.write_text(json.dumps({'source_sha':a.source_sha,'scope':'SYNTHETIC_SCHEMA_CONTROLS_ONLY_NOT_AUTHORITATIVE_SOURCE_RELATIONS','vectors':internal,'gaps':internal_gaps},indent=2)+'\n')
 print(json.dumps({'internal_controls':len(internal),'internal_gaps':internal_gaps}))

summary['full_positive_context_gaps']=[{'field_id':v['id'],'entity':v['entity'],'field':v['field'],'mutation':t['mutation'],'errors':t.get('fullContextErrors',[])}for v in vectors for t in v['tests']if t.get('expectedSchemaValid')and t.get('validationScope')!='FULL_ENTITY']
summary['full_positive_cases']=sum(t.get('expectedSchemaValid')is True and t.get('validationScope')=='FULL_ENTITY'for v in vectors for t in v['tests'])
summary['supplementary_property_positive_cases']=len(summary['full_positive_context_gaps'])
if a.report:
 summary['fixture_sha256']=hashlib.sha256(a.output.read_bytes()).hexdigest()
 summary['generator_sha256']=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
 if a.internal_output:
  summary['internal_protocols']=len(protocols);summary['internal_controls']=len(internal);summary['internal_gaps']=internal_gaps;summary['internal_fixture_sha256']=hashlib.sha256(a.internal_output.read_bytes()).hexdigest()
 a.report.write_text(json.dumps(summary,indent=2)+'\n')
raise SystemExit(1 if summary['mismatches']or(a.strict and(summary['generation_gaps']or summary['full_positive_context_gaps']or base_gaps or summary['blocked_fields']or(a.internal_output and internal_gaps)))else 0)
