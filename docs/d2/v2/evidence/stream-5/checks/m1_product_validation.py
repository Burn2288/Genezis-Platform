"""Bounded M1 instance/completeness checks; no product or semantic procedures execute."""
import collections,copy,csv,hashlib,json,re,subprocess
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
import datetime

def run(args):
 root=args.root.resolve();failures=[];gaps=[];counts=collections.Counter();controls=[];maps=[];inspected=set()
 def read(path):
  path=Path(path);inspected.add(path.resolve());return json.loads(path.read_text())
 def table(path):
  path=Path(path);inspected.add(path.resolve());return list(csv.DictReader(path.open()))
 def issue(kind,**details):gaps.append({'kind':kind,**details})
 checker=FormatChecker()
 @checker.checks('date-time')
 def calendar(v):
  if not isinstance(v,str):return True
  if not re.fullmatch(r'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d)',v):return False
  try:return datetime.datetime.fromisoformat(v.replace('Z','+00:00')).tzinfo is not None
  except ValueError:return False
 schemas={};items=[];ids={}
 for path in sorted((root/'schemas').rglob('*.json')):
  s=read(path);name=path.relative_to(root/'schemas').as_posix();schemas[name]=s
  if '$id'in s:
   if s['$id']in ids:failures.append({'kind':'DUPLICATE_SCHEMA_ID','id':s['$id'],'files':[ids[s['$id']],name]})
   ids[s['$id']]=name
  resource=Resource.from_contents(s,default_specification=DRAFT202012)
  for uri in [name,'schemas/'+name,'../schemas/'+name,path.as_uri(),s.get('$id',name)]:items.append((uri,resource))
 eventdoc=read(root/'EVENT_CATALOG.json');eventresource=Resource.from_contents(eventdoc,default_specification=DRAFT202012)
 items += [(x,eventresource)for x in ['EVENT_CATALOG.json','../EVENT_CATALOG.json']]
 registry=Registry().with_resources(items)
 def flat(errors):
  for error in errors:
   yield error
   yield from flat(error.context)
 def ptr(parts):return '/'+ '/'.join(str(p).replace('~','~0').replace('/','~1')for p in parts)if parts else ''
 def validate(ref,value,override=None):return list(Draft202012Validator(override if override is not None else {'$ref':ref},registry=registry,format_checker=checker).iter_errors(value))
 def check_value(label,ref,value,expected=True,schema_override=None):
  try:
   errors=validate(ref,value,schema_override);counts['schema_instance_checks']+=1
   if bool(errors)==expected:failures.append({'kind':'INSTANCE','label':label,'schema':ref,'expected_valid':expected,'errors':[{'instance':ptr(e.absolute_path),'schema':ptr(e.absolute_schema_path),'keyword':e.validator,'message':e.message}for e in errors]})
   return errors
  except Exception as error:
   failures.append({'kind':'INSTANCE_RESOLUTION','label':label,'schema':ref,'error':str(error)});return []
 def equality(kind,expected,actual):
  for value in sorted(expected-actual):issue('MISSING_ACTUAL_'+kind,id=value)
  for value in sorted(actual-expected):failures.append({'kind':'UNEXPECTED_'+kind,'id':value})
 def unique(kind,values):
  for value,n in collections.Counter(values).items():
   if n>1:failures.append({'kind':'DUPLICATE_'+kind,'id':value,'count':n})
 dictionary=table(root/'DATA_DICTIONARY.csv');field_path=args.field_fixtures or root/'examples/FIELD_VECTORS.json';fields=read(field_path)
 actual_fields={r['entity']+'.'+r['field']for r in dictionary};schema_fields={name.removesuffix('.entity.schema.json')+'.'+field for name,schema in schemas.items()if name.endswith('.entity.schema.json')for field in schema.get('properties',{})};equality('DICTIONARY_SCHEMA_FIELD',schema_fields,actual_fields);counts['actual_entity_schema_fields']=len(schema_fields); fixture_fields=[r['entity']+'.'+r.get('mappedField',r['field'])for r in fields]
 equality('FIELD_FIXTURE',actual_fields,set(fixture_fields));unique('FIELD_FIXTURE',fixture_fields);unique('FIELD_ID',[r['id']for r in fields])
 operations=read(root/'COMMAND_CATALOG.json')['operations'];by_operation={r['id']:r for r in operations};unique('PUBLIC_OPERATION',[r['id']for r in operations])
 protocols=read(root/'INTERNAL_PROTOCOLS.json')['protocols'];by_protocol={r['protocol_id']:r for r in protocols};unique('INTERNAL_PROTOCOL',[r['protocol_id']for r in protocols])
 internal_path=args.internal_fixtures or root/'evidence/streams/stream-3/R1_INTERNAL_VECTORS.json';internal=read(internal_path)['vectors'];internal_ids=[r.get('procedure_id',r.get('protocol_id'))for r in internal]
 equality('INTERNAL_FIXTURE',set(by_protocol),set(internal_ids));unique('INTERNAL_FIXTURE',internal_ids)
 ip_path=args.internal_bindings or root/'IP_TRANSITION_BINDINGS.csv';ipbindings=table(ip_path);equality('INTERNAL_BINDING',set(by_protocol),{r['protocol_id']for r in ipbindings});unique('INTERNAL_BINDING',[r['protocol_id']for r in ipbindings])
 transitions=table(root/'STATE_TRANSITIONS.csv');by_transition={r['transition_id']:r for r in transitions};unique('ACTUAL_TRANSITION',list(r['transition_id']for r in transitions))
 result_path=args.result_bindings or root/'TRANSITION_RESULT_TARGETS.csv';targets=table(result_path);targetmap={r['transition_id']:r for r in targets};equality('RESULT_MAPPING',set(by_transition),set(targetmap));unique('RESULT_MAPPING',[r['transition_id']for r in targets])
 state_path=args.full_state_fixtures or root/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json';state_document=read(state_path);state_rows=state_document.get('transition_cases',[])
 active={r['transition_id']for r in transitions if r.get('transition_kind')!='ALIAS'};covered={r['transition_id']for r in state_rows if 'fixture'in r};equality('TRANSITION_FIXTURE',active,covered)
 entity_rows=state_document.get('entity_cases',[]);actual_entities={r['entity']for r in dictionary};equality('ENTITY_FIXTURE',actual_entities,{r['entity']for r in entity_rows if'fixture'in r})
 counts.update({'schemas_discovered':len(schemas),'actual_dictionary_fields':len(actual_fields),'field_fixtures':len(fields),'actual_entities':len(actual_entities),'actual_public_operations':len(operations),'actual_internal_protocols':len(protocols),'internal_fixtures':len(internal),'actual_transition_rows':len(transitions),'actual_active_transitions':len(active),'actual_alias_rows':len(transitions)-len(active),'published_transition_instances':len(state_rows),'source_result_mappings':len(targets)})
 # Explicit source-derived mapping, never a historical machine-name whitelist.
 for i,row in enumerate(state_rows):
  tid=row['transition_id'];schema=row.get('schema','schemas/'+row['entity']+'.entity.schema.json')
  maps.append({'fixture_pointer':'FULL_STATE_RECORD_VALIDATION.json#/transition_cases/'+str(i),'transition_id':tid,'entity':row['entity'],'schema':schema,'target_state':row.get('target_state'),'result_target':targetmap.get(tid),'alias':False})
 for row in transitions:
  if row.get('transition_kind')=='ALIAS':maps.append({'transition_id':row['transition_id'],'alias':True,'alias_of':row.get('alias_of_transition'),'instance':'N/A no second mutation; original transition fixture required'})
 if not args.completeness_only:
  for name,schema in schemas.items():
   try:Draft202012Validator.check_schema(schema);counts['metadata_schemas_checked']+=1
   except Exception as error:failures.append({'kind':'META_SCHEMA','schema':name,'error':str(error)})
   def refs(value,resolver):
    if isinstance(value,dict):
     if '$id'in value:resolver=resolver.in_subresource(Resource.from_contents(value,default_specification=DRAFT202012))
     if '$ref'in value:
      counts['refs_checked']+=1
      try:resolver.lookup(value['$ref'])
      except Exception as error:failures.append({'kind':'REF','schema':name,'ref':value['$ref'],'error':str(error)})
     for v in value.values():refs(v,resolver)
    elif isinstance(value,list):
     for v in value:refs(v,resolver)
   refs(schema,registry.resolver(name))
  public_examples_path=root/'evidence/streams/stream-3/R1_PUBLIC_VECTORS.json'
  public_examples=read(public_examples_path).get('vectors',[]) if public_examples_path.exists() else []
  public_example_map={r['operation_id']:(i,r)for i,r in enumerate(public_examples)if 'operation_id'in r}
  for operation in operations:
   for part in ['request','result','error']:
    value=operation.get('examples',{}).get('valid_'+part)
    if value is None and operation['id'] in public_example_map:
     index,published=public_example_map[operation['id']]
     value=published.get('examples',{}).get(part,{}).get('positive')
     if value is not None:maps.append({'operation_id':operation['id'],'part':part,'fixture_pointer':str(public_examples_path.relative_to(root))+'#/vectors/'+str(index)+'/examples/'+part+'/positive','binding':'EXACT_PUBLISHED_FULL_PUBLIC_INSTANCE_NO_CATALOG_EMBEDDED_EXAMPLE'})
    if value is None:issue('PUBLIC_POSITIVE_MISSING',operation=operation['id'],part=part)
    else:check_value(operation['id']+':'+part,operation[part+'_schema'],value);counts['public_positive_instances']+=1
  for control in fields:
   field=control.get('mappedField',control['field']);base=control.get('baseEntity');ref=control['schema']
   if base is None:issue('FIELD_FULL_BASE_MISSING',field_id=control['id']);continue
   base_errors=check_value(control['id']+':full_base',ref,base);counts['field_full_base_checks']+=1
   for test in control['tests']:
    if 'expectedSchemaValid'not in test:issue('FIELD_CASE_BLOCKED',field_id=control['id'],mutation=test['mutation']);continue
    value=copy.deepcopy(base);mutation=test['mutation'];expected=test['expectedSchemaValid']
    if mutation=='required_missing':value.pop(field,None)
    else:value[field]=test['replacement']
    if test.get('fullInstance') is not None:
     value=copy.deepcopy(test['fullInstance'])
     if mutation!='required_missing' and value.get(field)!=test['replacement']:failures.append({'kind':'TESTED_FIELD_VALUE_CHANGED','field_id':control['id'],'mutation':mutation})
    scope=test.get('validationScope','FULL_ENTITY');override=None
    if scope!='FULL_ENTITY':
     if expected:issue('FULL_POSITIVE_CONTEXT_REJECTED',field_id=control['id'],mutation=mutation,scope='SUPPLEMENTARY_PROPERTY_ONLY',full_context_errors=test.get('fullContextErrors',[]))
     value={}if mutation=='required_missing'else{field:test['replacement']};override={'type':'object','properties':{field:control['fieldConstraints']},'required':[field]};counts['supplementary_property_cases']+=1
    else:counts['full_entity_field_cases']+=1
    errors=check_value(control['id']+':'+mutation,ref,value,expected,override);counts['field_cases']+=1
    if not expected:
     expected_keywords={'required_missing':{'required'},'type_mismatch':{'type'},'enum_unknown':{'enum'},'enum_non_member_type':{'enum','anyOf','oneOf','required','additionalProperties'},'minimum_minus_one':{'minimum'},'maximum_plus_one':{'maximum'},'min_length_minus_one':{'minLength'},'max_length_plus_one':{'maxLength'},'invalid_calendar':{'format'},'non_utc_offset':{'pattern'}}.get(mutation)
     if test.get('expectedValidators'):expected_keywords=set(test['expectedValidators'])
     matching=[e for e in flat(errors)if (not expected_keywords or e.validator in expected_keywords)and((e.validator=='required'and field in e.validator_value and field not in value)or list(e.absolute_path)[:1]==[field])]
     if base_errors or not matching:issue('NAMED_NEGATIVE_NOT_PROVEN',field_id=control['id'],mutation=mutation,expected_keywords=sorted(expected_keywords or []),base_valid=not base_errors)
     else:counts['field_negative_intended_violations_verified']+=1
  for row,pid in zip(internal,internal_ids):
   if pid not in by_protocol:continue
   protocol=by_protocol[pid]
   for part in ['request','result','error']:
    if 'cases'in row:positive=row['cases'][part]['positive'];negative=row['cases'][part]['negative']
    else:positive=row.get(part);negative=row.get('negative_'+part,{}).get('value')
    if positive is None or negative is None:issue('INTERNAL_PHASE_FIXTURE_MISSING',protocol_id=pid,part=part);continue
    positive_errors=check_value(pid+':'+part,protocol[part+'_schema'],positive);negative_errors=check_value(pid+':negative_'+part,protocol[part+'_schema'],negative,False);counts['internal_positive_instances']+=1;counts['internal_negative_instances']+=1
    if positive_errors:issue('INTERNAL_NEGATIVE_BASE_INVALID',protocol_id=pid,part=part)
    if not negative_errors:issue('INTERNAL_NEGATIVE_NOT_REJECTED',protocol_id=pid,part=part)
    mutations=row.get('negative_'+part,{}).get('mutations',[])
    def changed(before,after,path=''):
     if isinstance(before,dict)and isinstance(after,dict):
      entries=[{'operation':'remove','pointer':path+'/'+k}for k in before.keys()-after.keys()]+[{'operation':'add','pointer':path+'/'+k}for k in after.keys()-before.keys()]
      for k in before.keys()&after.keys():entries.extend(changed(before[k],after[k],path+'/'+k))
      return entries
     return [{'operation':'replace','pointer':path}]if before!=after else[]
    mutations=mutations or changed(positive,negative)
    for mutation in mutations:
     target=mutation['pointer'];parent,_,leaf=target.rpartition('/')
     matching=[]
     for error in flat(negative_errors):
      location=ptr(error.absolute_path)
      if mutation['operation']=='remove'and error.validator=='required'and leaf in error.validator_value and location==parent:matching.append(error)
      elif mutation['operation']=='add'and error.validator=='additionalProperties'and location==parent and repr(leaf)in error.message:matching.append(error)
      elif mutation['operation']=='replace'and error.validator in ['type','enum','const','pattern','format','minimum','maximum','minLength','maxLength','anyOf','oneOf']and(location==target or location.startswith(target+'/')):matching.append(error)
     if positive_errors or not matching:issue('NAMED_INTERNAL_NEGATIVE_NOT_PROVEN',protocol_id=pid,part=part,mutation=mutation)
     else:counts['internal_negative_intended_violations_verified']+=1

  public_path=root/'evidence/streams/stream-3/R1_PUBLIC_VECTORS.json'
  public_rows=read(public_path).get('vectors',[]);equality('PUBLIC_VECTOR',set(by_operation),{r['operation_id']for r in public_rows});unique('PUBLIC_VECTOR',[r['operation_id']for r in public_rows])
  for row in public_rows:
   operation=by_operation.get(row['operation_id'])
   if not operation:continue
   for part in ['request','result','error']:
    case=row.get('examples',{}).get(part)
    if not case:issue('PUBLIC_PHASE_VECTOR_MISSING',operation=operation['id'],part=part);continue
    check_value(operation['id']+':published-positive-'+part,operation[part+'_schema'],case['positive']);errors=check_value(operation['id']+':published-negative-'+part,operation[part+'_schema'],case['negative'],False);counts['published_public_positive_instances']+=1;counts['published_public_negative_instances']+=1
    if not errors:issue('PUBLIC_NAMED_NEGATIVE_NOT_PROVEN',operation=operation['id'],part=part)
  for row in entity_rows:
   if'fixture'in row:
    ref='schemas/'+row['entity']+'.entity.schema.json';check_value('entity:'+row['entity'],ref,row['fixture']);counts['published_entity_full_instances']+=1
    negative=copy.deepcopy(row['fixture']);negative['m1_unknown_property']=True;errors=check_value('entity-negative:'+row['entity'],ref,negative,False);counts['entity_negative_instances']+=1
    if not any(e.validator=='additionalProperties'and'm1_unknown_property'in e.message for e in flat(errors)):issue('NAMED_ENTITY_NEGATIVE_NOT_PROVEN',entity=row['entity'])
  for i,row in enumerate(state_rows):
   tid=row['transition_id'];transition=by_transition.get(tid)
   if not transition:continue
   if'fixture'not in row:issue('FULL_TRANSITION_INSTANCE_MISSING',transition_id=tid);continue
   check_value(tid+':full:'+str(i),row.get('schema','schemas/'+row['entity']+'.entity.schema.json'),row['fixture']);counts['published_state_full_instances']+=1
   target=targetmap.get(tid)
   if target:
    for key,expected in row.get('exact_result_target',{}).items():
     if key in target and expected!=target[key]:issue('SOURCE_FIXTURE_RESULT_MAPPING_DRIFT',transition_id=tid,column=key,source_fixture=expected,actual_mapping=target[key])
   linked=row.get('linked_public_schema_checks',{})
   for part,case in linked.items():
    if'fixture'in case:check_value(tid+':linked_'+part+':'+str(i),case['schema'],case['fixture']);counts['linked_public_full_instances']+=1
   result_case=linked.get('result',{}).get('fixture')
   if result_case is not None:
    for category,resolved in row.get('resolved_result_target',{}).items():
     if not isinstance(resolved,dict):continue # Source metadata flags are not pointer bindings.
     pointer_text=resolved.get('pointer','')
     if pointer_text.startswith('/'):
      try:
       actual=result_case
       for component in pointer_text.lstrip('/').split('/'):actual=actual[int(component)]if isinstance(actual,list)else actual[component.replace('~1','/').replace('~0','~')]
       if resolved.get('not_exposed'):issue('DECLARED_NONEXPOSED_RESULT_POINTER_EXISTS',transition_id=tid,pointer=pointer_text)
       elif 'value'in resolved and actual!=resolved['value']:failures.append({'kind':'RESULT_POINTER_WITNESS_MISMATCH','transition_id':tid,'pointer':pointer_text,'expected_source_value':resolved['value'],'actual':actual})
       counts['result_pointer_instance_checks']+=1
      except (KeyError,IndexError,TypeError):
       if resolved.get('not_exposed'):counts['explicit_nonexposed_result_pointers']+=1
       else:issue('RESULT_POINTER_INSTANCE_MISSING',transition_id=tid,pointer=pointer_text)
   if 'full_event_check'in row and 'fixture'in row['full_event_check']:
    event_id=transition['event_id'];events=[e for e in eventdoc['events']if e['event_id']==event_id]
    if len(events)!=1:issue('EVENT_ID_NOT_UNIQUE_FOR_FIXTURE',transition_id=tid,event_id=event_id,count=len(events))
    else:check_value(tid+':event:'+str(i),'EVENT_CATALOG:'+event_id,row['full_event_check']['fixture'],schema_override=events[0]['schema']);counts['linked_event_full_instances']+=1
  auth_kinds={'Challenge':'CHALLENGE','StepUpProof':'PROOF','Approval':'APPROVAL','JIT':'JIT','Recovery':'RECOVERY','FactorEnrollment':'ENROLLMENT','BrowserFlow':'BROWSER','BootstrapPermit':'BOOTSTRAP_PERMIT','InvitedFactorPermit':'INVITED_FACTOR_PERMIT','RecoveryAuthorization':'RECOVERY_AUTHORIZATION'}
  for t in transitions:
   if t['machine']not in auth_kinds or t.get('transition_kind')=='ALIAS':continue
   for state in t['to_state'].split('|'):
    value={'request_id':'m1_status','correlation_id':'m1_status','result':{'reference_id':'m1_reference','record_kind':auth_kinds[t['machine']],'state':state,'version':2,'expires_at':'2026-11-28T20:00:00Z'}}
    if t['machine']=='StepUpProof':value['result']['binding']={'kind':'LOCAL_MUTATION','mutation_receipt_id':'m1_receipt'}if state in ['BOUND','EXPIRED','REVOKED']else None
    check_value(t['transition_id']+':auth_status','schemas/CR-14.assurance.read.v1.schema.json#/$defs/result',value);counts['auth_status_positive_instances']+=1
  for machine,state in [('StepUpProof','INVALID'),('FactorEnrollment','COMPLETED'),('BrowserFlow','ISSUED'),('Approval','REJECTED')]:
   value={'request_id':'m1_status','correlation_id':'m1_status','result':{'reference_id':'m1_reference','record_kind':auth_kinds[machine],'state':state,'version':2,'expires_at':'2026-11-28T20:00:00Z'}};check_value('auth_negative:'+machine,'schemas/CR-14.assurance.read.v1.schema.json#/$defs/result',value,False);counts['auth_status_negative_instances']+=1
 operational=None
 if getattr(args,'operational_fixtures',None):
  # Frozen mode forbids external/generated-on-the-fly consumed inputs or helpers.
  for option in ['field_fixtures','internal_fixtures','full_state_fixtures','internal_bindings','result_bindings','operational_fixtures']:
   value=getattr(args,option,None)
   if value is not None and not Path(value).resolve().is_relative_to(root):failures.append({'kind':'FROZEN_INPUT_OUTSIDE_SOURCE','option':option,'path':str(value)})
  for executed in Path(__file__).parent.glob('*.py'):
   expected=root/'evidence/stream-5/checks'/executed.name
   inspected.add(expected.resolve())
   if not expected.is_file() or expected.read_bytes()!=executed.read_bytes():failures.append({'kind':'FROZEN_EXECUTED_HELPER_BYTES_DIFFER','path':executed.name})
  from frozen_operational_inputs import validate as validate_frozen
  inspected.add(args.operational_fixtures.resolve())
  operational=validate_frozen(root,args.operational_fixtures,registry)
  if operational['gaps']:issue('FROZEN_OPERATIONAL_INPUTS_INCOMPLETE',details=operational['gaps'])
 elif args.operational_report:
  operational=read(args.operational_report)
  if operational.get('source_sha')!=args.source_sha:failures.append({'kind':'OPERATIONAL_SOURCE_PIN_MISMATCH'})
  if operational.get('mismatches')or operational.get('gaps'):issue('OPERATIONAL_SUBREPORT_INCOMPLETE',counts=operational.get('counts'))
  for filename,digest in operational.get('sha256',{}).items():
   path=Path(filename)
   if not path.exists()or hashlib.sha256(path.read_bytes()).hexdigest()!=digest:failures.append({'kind':'OPERATIONAL_SUBREPORT_INPUT_HASH_MISMATCH','path':filename})
 elif not args.completeness_only:issue('MANDATORY_OPERATIONAL_INSTANCE_REPORT_MISSING')
 manifest=read(args.source_manifest)if args.source_manifest else None;inventory=[]
 if manifest:
  if set(manifest.get('sources',[]))!={args.source_sha}:failures.append({'kind':'M1_SINGLE_SOURCE_LABEL_MISMATCH','declared':args.source_sha,'manifest_sources':manifest.get('sources')})
  pins={pin['path']:pin for pin in manifest['files']}
  for pin in manifest['files']:
   if pin['source_sha']!=args.source_sha:failures.append({'kind':'M1_PIN_SOURCE_MISMATCH','path':pin['path'],'pin_source':pin['source_sha']})
  for inspected_path in sorted(inspected):
   if inspected_path==Path(args.source_manifest).resolve():continue
   try:relative=inspected_path.relative_to(root).as_posix()
   except ValueError:continue # External generated inputs have their own hashes, not normative source pins.
   if relative not in pins:failures.append({'kind':'INSPECTED_NORMATIVE_SOURCE_PIN_MISSING','path':relative})
   elif hashlib.sha256(inspected_path.read_bytes()).hexdigest()!=pins[relative]['sha256']:failures.append({'kind':'SOURCE_MANIFEST_HASH_MISMATCH','path':relative})
 if args.verify_source:
  if not manifest:issue('SOURCE_MANIFEST_REQUIRED_FOR_M1')
  else:
   for pin in manifest['files']:
    path=root/pin['path'];proc=subprocess.run(['git','show',pin['source_sha']+':'+pin['git_path']],capture_output=True);equal=proc.returncode==0 and path.exists()and proc.stdout==path.read_bytes();inventory.append({'path':pin['path'],'source_sha':pin['source_sha'],'sha256':hashlib.sha256(path.read_bytes()).hexdigest()if path.exists()else None,'git_blob_equal':equal})
    if not equal:failures.append({'kind':'SOURCE_BYTES_MISMATCH','path':pin['path']})
 source_verification='GIT_BLOB_EQUALITY_EXECUTED'if args.verify_source else'PIN_ASSERTED_ONLY'
 result={'mode':'M1_BOUNDED_SCHEMA_INSTANCE_AND_POINTER_SCOPE','scope':'COMPLETENESS_ONLY'if args.completeness_only else'PRODUCT_INSTANCE_CHECKS_WITH_SEPARATE_MANDATORY_OPERATIONAL_INSTANCE_SUBREPORT','source_sha':args.source_sha,'source_verification':source_verification,'runtime':'NOT_RUN','counts':dict(counts),'failures':failures,'gaps':gaps,'fixture_mapping':maps,'source_inventory':inventory,'input_inventory':[{'path':str(p),'sha256':hashlib.sha256(p.read_bytes()).hexdigest()}for p in sorted(inspected)],'operational_instance_subreport':{'path':str(getattr(args,'operational_fixtures',None)or args.operational_report),'sha256':hashlib.sha256(Path(getattr(args,'operational_fixtures',None)or args.operational_report).read_bytes()).hexdigest(),'counts':operational.get('counts'),'status':operational.get('status')}if operational else None,'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'main_checker_sha256':hashlib.sha256(Path(__file__).with_name('check_document_conformance.py').read_bytes()).hexdigest(),'completion':'INCOMPLETE'if failures or gaps else'COMPLETE_IN_DECLARED_BOUNDED_SCOPE','limits':['No product/procedure/SQL/crypto execution or semantic PASS.','Full schema-positive record is not evidence of authority/CAS/transaction or M2 semantics.','Supplementary property positives are explicit strict full-context gaps, not full-instance acceptance.']}
 args.output.parent.mkdir(parents=True,exist_ok=True);args.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({'mode':'M1','counts':dict(counts),'failures':len(failures),'gaps':len(gaps)}))
 return {'root':root,'by_operation':by_operation,'by_protocol':by_protocol,'failures':failures,'gaps':gaps,'counts':counts,'result':result,'source_verification':source_verification,'check_value':check_value,'exit_code':1 if failures or(args.strict and gaps)else 0}
