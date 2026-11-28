"""Synthetic schema controls for declared operational/custody records and ports. No SQL/HTTP/provider runs."""
import argparse,copy,csv,datetime,hashlib,json,re
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
from source_provenance import verify
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--source-manifest',type=Path,required=True);p.add_argument('--operational-matrix',type=Path,required=True);p.add_argument('--custody-matrix',type=Path,required=True);p.add_argument('--config-fixtures',type=Path,required=True);p.add_argument('--fixtures',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--strict',action='store_true');a=p.parse_args();resources=[];checker=FormatChecker();schemas={}
@checker.checks('date-time')
def timestamp(v):
 if not isinstance(v,str):return True
 if not re.fullmatch(r'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z',v):return False
 try:datetime.datetime.fromisoformat(v.replace('Z','+00:00'));return True
 except ValueError:return False
for path in (a.root/'schemas').rglob('*.json'):
 s=json.loads(path.read_text());schemas[path.name]=s;r=Resource.from_contents(s,default_specification=DRAFT202012)
 for n in [path.name,'schemas/'+path.name,s.get('$id',path.name)]:resources.append((n,r))
registry=Registry().with_resources(resources);config=json.loads(a.config_fixtures.read_text())['vectors'][0]['value']
def valid(s,v):return Draft202012Validator(s,registry=registry,format_checker=checker).is_valid(v)
def sample(s,resolver,overrides=None,depth=0):
 if depth>24:raise ValueError('Finite fixture depth exceeded')
 if '$ref'in s:
  if s['$ref']=='deployment-config.schema.json':return copy.deepcopy(config)
  r=resolver.lookup(s['$ref']);return sample(r.contents,r.resolver,depth=depth+1)
 if 'const'in s:return s['const']
 if 'enum'in s:return s['enum'][0]
 for choice in ['oneOf','anyOf']:
  if choice in s and 'properties'not in s:
   return sample(s[choice][0],resolver,depth=depth+1)
 t=s.get('type','object'if'properties'in s else None)
 if isinstance(t,list):t=t[0]
 if t=='object':
  value={k:sample(s['properties'][k],resolver,depth=depth+1)for k in s.get('required',[])}
  if overrides:value.update(overrides)
  def overlay(branch):
   for k,prop in branch.get('properties',{}).items():
    if k not in value and k not in branch.get('required',[]):continue
    merged={**s.get('properties',{}).get(k,{}),**prop}
    if'type'in prop:merged={key:v for key,v in merged.items()if key not in ['anyOf','oneOf']}
    value[k]=sample(merged,resolver,depth=depth+1)
  if'oneOf'in s:overlay(s['oneOf'][0])
  for clause in s.get('allOf',[]):
   if'if'in clause:overlay(clause.get('then',{})if valid(clause['if'],value)else clause.get('else',{}))
  return value
 if t=='array':return [sample(s['items'],resolver,depth=depth+1)for _ in range(s.get('minItems',0))]
 if t in ['integer','number']:return s.get('minimum',0)
 if t=='boolean':return False
 if t=='null':return None
 if t=='string':
  if s.get('format')=='date-time':return '2026-11-28T20:01:00Z'
  pattern=s.get('pattern','')
  if'file:'in pattern:return 'file:///synthetic_reference?version=1'
  if pattern.startswith('^custody-key:'):return 'custody-key:synthetic_key:1'
  for length in [24,64,86]:
   if '{'+str(length)+'}'in pattern:return ('0'if length==24 else 'a'if length==64 else 'A')*length
  if s.get('format')=='uri':return 'http://127.0.0.1:8080'
  if pattern=='^/':return '/synthetic'
  return 'x'*max(1,s.get('minLength',0))
 raise ValueError(str(s)[:200])
checks=[];gaps=[];full=[];field_vectors=[];state_variants=[];codec_negatives=[]
def check(label,ref,value,expected,scope):
 try:
  resolved=registry.resolver().lookup(ref);errors=list(Draft202012Validator({'$ref':ref},registry=registry,format_checker=checker).iter_errors(value));checks.append({'id':label,'schema':ref,'expected':expected,'observed':not errors,'scope':scope,'errors':[{'instance':list(e.absolute_path),'schema':list(e.absolute_schema_path),'message':e.message}for e in errors]});return errors
 except Exception as e:gaps.append({'id':label,'schema':ref,'reason':str(e)});return None
matrices=list(csv.DictReader(a.operational_matrix.open()))+list(csv.DictReader(a.custody_matrix.open()));by_record={}
for row in matrices:
 ref=row['schema_pointer'].split('/properties/')[0];by_record.setdefault(ref,[]).append(row)
for ref,rows in by_record.items():
 try:
  resolved=registry.resolver().lookup(ref);s=resolved.contents;base=sample(s,resolved.resolver);errors=check(ref+':full',ref,base,True,'FULL_RECORD')
  if errors:
   gaps.append({'schema':ref,'reason':'Synthetic full-record sample needs source-specific review; not assumed a product defect.'});continue
  full.append({'schema':ref,'record':base})
  if 'record_type'in base:
   unknown=copy.deepcopy(base);unknown['record_type']='UNKNOWN_CODEC_TAG';codec_negatives.append({'schema':ref,'value':unknown,'expected_schema_valid':False});check(ref+':unknown-codec',ref,unknown,False,'CODEC_CONSTANT_NEGATIVE')
  for field in ['state','status','readiness']:
   if'enum'in s.get('properties',{}).get(field,{}):
    for value in s['properties'][field]['enum']:
     variant=sample(s,resolved.resolver,{field:value});state_variants.append({'schema':ref,'field':field,'value':value,'record':variant});check(ref+':'+field+':'+value,ref,variant,True,'FULL_STATE_ENUM_VARIANT_NOT_LEGAL_EDGE_PROOF')
  for row in rows:
   field=row['field'];fid=row.get('operational_field_id',row.get('custody_field_id'));fs=s['properties'][field];nn=next((v for v in fs.get('anyOf',[])if v.get('type')!='null'),fs);cases=[('baseline',base[field],True),('required_missing',None,False),('type_mismatch',{'unexpected':True}if not isinstance(base[field],dict)else 3,False)]
   if'enum'in nn:cases += [('enum_boundary',v,True)for v in nn['enum']]+[('enum_unknown','UNKNOWN_ENUM_CONTROL',False)]
   for keyword,delta in [('minimum',-1),('maximum',1)]:
    if keyword in nn:cases += [(keyword,nn[keyword],True),(keyword+'_outside',nn[keyword]+delta,False)]
   for keyword,delta in [('minLength',-1),('maxLength',1)]:
    if keyword in nn and not nn.get('format')and not nn.get('pattern'):cases += [(keyword,'x'*nn[keyword],True),(keyword+'_outside','x'*max(0,nn[keyword]+delta),False)]
   if nn.get('format')=='date-time':cases.append(('invalid_calendar','2026-02-29T20:01:00Z',False))
   if nn.get('pattern'):cases.append(('pattern_rejected','INVALID_PATTERN_CONTROL',False))
   record={'id':fid,'schema':ref,'field':field,'base_record':base,'constraints':fs,'tests':[],'unexercised_boundary_keywords':[k for k in ['minItems','maxItems','uniqueItems','pattern','oneOf','allOf']if k in fs]}
   for mutation,replacement,expected in cases:
    value=copy.deepcopy(base)
    if mutation=='required_missing':value.pop(field,None)
    else:value[field]=replacement
    projected={'type':'object','properties':{field:fs},'required':[field]};full_errors=list(Draft202012Validator(s,registry=registry,format_checker=checker).iter_errors(value));scope='FULL_RECORD'
    if bool(full_errors)==expected:
     value={}if mutation=='required_missing'else{field:replacement};errors=list(Draft202012Validator(projected,registry=registry,format_checker=checker).iter_errors(value));scope='EXACT_FIELD_PROJECTION_WITH_FULL_CONTEXT_DIAGNOSTIC';checks.append({'id':str(fid)+':'+mutation,'expected':expected,'observed':not errors,'schema':row['schema_pointer'],'scope':scope,'errors':[e.message for e in errors]})
    else:check(str(fid)+':'+mutation,ref,value,expected,scope)
    record['tests'].append({'mutation':mutation,'replacement':replacement,'expected_schema_valid':expected,'validation_scope':scope,'full_context_errors':[{'instance':list(e.absolute_path),'message':e.message}for e in full_errors]if scope!='FULL_RECORD'else[]})
   field_vectors.append(record)
 except Exception as e:gaps.append({'schema':ref,'reason':str(e)})
record_refs=set(by_record)
for name in ['operational-records.schema.json','custody-intake.adapter.schema.json','custody-ports.schema.json']:
 for definition,s in schemas[name]['$defs'].items():
  ref='schemas/'+name+'#/$defs/'+definition
  if ref in record_refs:continue
  try:
   r=registry.resolver().lookup(ref);value=sample(s,r.resolver);full.append({'schema':ref,'record':value,'kind':'PORT_OR_EPHEMERAL_CODEC_NOT_ASSUMED_SQL'});check(ref+':full',ref,value,True,'PORT_OR_ADAPTER_SHAPE')
   required=s.get('required',[])
   if required:negative=copy.deepcopy(value);negative.pop(required[0]);check(ref+':required_missing',ref,negative,False,'PORT_OR_ADAPTER_SHAPE')
  except Exception as e:gaps.append({'schema':ref,'reason':str(e)})
provenance=verify(a.root,list((a.root/'schemas').rglob('*.json')),a.source_sha,a.source_manifest);a.fixtures.write_text(json.dumps({'scope':'SYNTHETIC_SCHEMA_SHAPES_NOT_SIGNATURE_AEAD_PROVIDER_AUTHORITY_SQL_OR_TRANSACTION_PROOF','runtime':'NOT_RUN','full_controls':full,'state_enum_variants':state_variants,'codec_negatives':codec_negatives,'field_vectors':field_vectors,'gaps':gaps},indent=2)+'\n');report={'provenance':provenance,'runtime':'NOT_RUN','legal_transition_coverage':'NOT_ESTABLISHED; enum variants are not source-edge/guard/atomicity execution. Exact literal edge review is separately owned by trace reviewer.','counts':{'codec_constant_negatives':len(codec_negatives),'material_fields':len(field_vectors),'full_record_or_port_controls':len(full),'state_enum_full_record_variants':len(state_variants),'schema_cases':len(checks),'mismatches':sum(c['expected']!=c['observed']for c in checks),'gaps':len(gaps)},'mismatches':[c for c in checks if c['expected']!=c['observed']],'gaps':gaps,'fixture_sha256':hashlib.sha256(a.fixtures.read_bytes()).hexdigest(),'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest()};a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report['counts']));raise SystemExit(1 if report['counts']['mismatches']or provenance['failures']or(a.strict and gaps)else 0)
