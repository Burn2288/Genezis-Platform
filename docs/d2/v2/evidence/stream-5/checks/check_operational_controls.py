"""Document-only full operational record and field boundary controls; never runs SQL."""
import argparse,copy,csv,datetime,hashlib,json,re
from pathlib import Path
from source_provenance import verify as verify_sources
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--matrix',type=Path,required=True);p.add_argument('--config-fixtures',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--source-manifest',type=Path);p.add_argument('--fixtures',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
checker=FormatChecker()
@checker.checks('date-time')
def timestamp(v):
 if not isinstance(v,str):return True
 if not re.fullmatch(r'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z',v):return False
 try:datetime.datetime.fromisoformat(v.replace('Z','+00:00'));return True
 except ValueError:return False
schema=json.loads((a.root/'schemas/operational-records.schema.json').read_text());config_schema=json.loads((a.root/'schemas/deployment-config.schema.json').read_text());registry=Registry().with_resources([('deployment-config.schema.json',Resource.from_contents(config_schema,default_specification=DRAFT202012))]);config=json.loads(a.config_fixtures.read_text())['vectors'][0]['value'];digest=hashlib.sha256(json.dumps(config,sort_keys=True,separators=(',',':')).encode()).hexdigest();now='2026-11-28T20:01:00Z'
def sample(s):
 if '$ref'in s:
  if s['$ref']=='deployment-config.schema.json':return copy.deepcopy(config)
  raise ValueError(s['$ref'])
 if 'const'in s:return s['const']
 if 'enum'in s:return s['enum'][0]
 if 'anyOf'in s:return sample(s['anyOf'][0])
 t=s.get('type')
 if isinstance(t,list):t=next((x for x in t if x!='null'),'null')
 if t=='object':return {k:sample(s['properties'][k])for k in s['required']}
 if t=='array':return [sample(s['items'])for _ in range(s.get('minItems',0))]
 if t=='integer':return s.get('minimum',0)
 if t=='null':return None
 if t=='boolean':return False
 if t=='string':
  if s.get('format')=='date-time':return now
  pattern=s.get('pattern','')
  if '64'in pattern:return 'a'*64
  if '24'in pattern:return '0'*24
  if 'file:'in pattern:return 'file:///synthetic_key?version=1'
  return 'x'*max(1,s.get('minLength',0))
 raise ValueError(s)
records={name:sample(s)for name,s in schema['$defs'].items()}
for name,r in records.items():
 for key in r:
  if key=='deployment_id':r[key]='synthetic_doc_fixture'
  if key in ['config_digest','digest']:r[key]=digest
  if key=='config_version' or key=='applied_version':r[key]=1
  if key in ['permit_id','receipt_id','installation_receipt_id','authority_ref']:r[key]={'permit_id':'install_permit_fixture','receipt_id':'install_receipt_fixture','installation_receipt_id':'install_receipt_fixture','authority_ref':'install_receipt_fixture'}[key]
records['ConfigRevision'].update(version=1,expected_parent=0,case_id=None,actor_ref=None,installation_receipt_id='install_receipt_fixture',normalized_config=config,status='ACTIVE')
records['BootstrapMetadata'].update(state='INSTALLED',version=1,phase0_checksum='f'*64)
records['ActiveConfig'].update(version=1,generation=1)
records['InstallationPermitConsumption']['permit_expires_at']='2026-11-28T20:05:00Z'
records['ConfigAudit']['action']='INSTALL'
records['ProcessConfigApplication']['readiness']='NOT_READY'
records['SchemaMigration'].update(status='IN_PROGRESS',finished_at=None)
records['CryptoKeyGeneration']['key_id']='synthetic_key_generation1'
records['NonceAllocation'].update(key_id='synthetic_key_generation1',ciphertext_digest=None,status='ALLOCATED')
checks=[];vectors=[]
def verify(label,name,obj,expected):
 errors=list(Draft202012Validator(schema['$defs'][name],registry=registry,format_checker=checker).iter_errors(obj));checks.append({'id':label,'expected_valid':expected,'actual_valid':not errors,'errors':[{'instance':list(e.absolute_path),'schema':list(e.absolute_schema_path),'message':e.message}for e in errors]})
for name,r in records.items():verify(name+':full',name,r,True)
for row in csv.DictReader(a.matrix.open()):
 name=row.get('record',row.get('entity'));field=row['field'];fid=row.get('field_acceptance_id',row.get('operational_field_id'));s=schema['$defs'][name]['properties'][field];base=records[name];cases=[('baseline',base[field],True),('required_missing',None,False),('type_mismatch',{'unexpected':True}if not isinstance(base[field],dict)else 3,False)];nn=next((x for x in s.get('anyOf',[])if x.get('type')!='null'),s)
 if 'enum'in nn:cases += [('enum',x,True)for x in nn['enum']]+[('enum_unknown','UNKNOWN_CONTROL',False)]
 for key,delta in [('minimum',-1),('maximum',1)]:
  if key in nn:cases += [(key+'_boundary',nn[key],True),(key+'_outside',nn[key]+delta,False)]
 for key,delta in [('minLength',-1),('maxLength',1)]:
  if key in nn and not nn.get('format') and not nn.get('pattern'):
   cases += [(key+'_boundary','x'*nn[key],True),(key+'_outside','x'*max(0,nn[key]+delta),False)]
 if nn.get('format')=='date-time':cases.append(('invalid_calendar','2026-02-29T20:01:00Z',False))
 if nn.get('pattern'):
  cases.append(('invalid_pattern','INVALID_PATTERN_CONTROL',False))
  if 'file:'in nn['pattern']:cases += [('uri_key128','file:///'+'x'*128+'?version=1',True),('uri_key129','file:///'+'x'*129+'?version=1',False)]
 entry={'id':fid,'record':name,'field':field,'schema':'schemas/operational-records.schema.json#/$defs/'+name,'base_record':base,'constraints':s,'tests':[],'runtime':'NOT_RUN'}
 for mutation,value,expected in cases:
  obj=copy.deepcopy(base)
  if mutation=='required_missing':obj.pop(field)
  else:obj[field]=value
  verify(str(fid)+':'+mutation,name,obj,expected);entry['tests'].append({'mutation':mutation,'replacement':value,'expected_schema_valid':expected})
 vectors.append(entry)
for name,r in records.items():
 obj=copy.deepcopy(r);obj['record_type']='UNKNOWN_CODEC';verify(name+':codec_constant',name,obj,False)
a.fixtures.write_text(json.dumps({'source_sha':a.source_sha,'runtime':'NOT_RUN','scope':'SYNTHETIC_OPERATIONAL_RECORD_SHAPES; no installation,SQL,AEAD,signature,authority or build executed','records':records,'field_vectors':vectors},indent=2)+'\n');provenance=verify_sources(a.root,[a.root/'schemas/operational-records.schema.json',a.root/'schemas/deployment-config.schema.json'],a.source_sha,a.source_manifest);report={'provenance':provenance,'source_sha':a.source_sha,'runtime':'NOT_RUN','legal_transition_completeness':'NOT_ESTABLISHED_BY_SCHEMA_CHECKS; product STATE_TRANSITIONS207 excludes operational protocols. Enum variants are full-record shape controls only; see OPERATIONAL_STATE_CONTROL_LIMITS.json for exact sourced edge obligations.', 'counts':{'full_records':len(records),'fields':len(vectors),'codec_constant_negatives':len(records),'schema_cases':len(checks),'mismatches':sum(c['expected_valid']!=c['actual_valid']for c in checks)},'checks':checks,'fixture_sha256':hashlib.sha256(a.fixtures.read_bytes()).hexdigest(),'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest()};a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report['counts']));raise SystemExit(1 if report['counts']['mismatches']or provenance['failures']else 0)
