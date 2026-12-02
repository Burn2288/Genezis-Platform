"""Finite scope/consumer type inventory and concrete privacy completion schema controls."""
import argparse,copy,hashlib,json
from pathlib import Path
from source_provenance import verify
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--fields',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--source-manifest',type=Path);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
resources=[];inventory=[]
keys={'scope','scope_kind','tenant_id','owner_ref','global_owner_id','consumer_id','subsystem','required_consumers','checkpoints','current_store_generations','store_id','store_generation','projection_kind','manifest_digest','watermark_id','watermark_revision','target_revision','target_kind','target_id'}
def walk(node,pointer,source):
 if isinstance(node,dict):
  for k,v in node.get('properties',{}).items():
   if k in keys:inventory.append({'source':source,'pointer':pointer+'/properties/'+k,'constraint_summary':{name:v[name] for name in ['type','enum','const','$ref','minimum','maximum','minLength','maxLength','format','pattern'] if name in v},'constraint_sha256':hashlib.sha256(json.dumps(v,sort_keys=True).encode()).hexdigest(),'required_in_parent':k in node.get('required',[])})
  for k,v in node.items():walk(v,pointer+'/'+k.replace('~','~0').replace('/','~1'),source)
 elif isinstance(node,list):
  for i,v in enumerate(node):walk(v,pointer+'/'+str(i),source)
for path in sorted((a.root/'schemas').rglob('*.json')):
 data=json.loads(path.read_text());resource=Resource.from_contents(data,default_specification=DRAFT202012)
 for name in [path.name,'schemas/'+path.name,data.get('$id',path.name)]:resources.append((name,resource))
 walk(data,'',path.relative_to(a.root).as_posix())
for event in json.loads((a.root/'EVENT_CATALOG.json').read_text())['events']:walk(event['schema'],'','EVENT_CATALOG.json#'+event['event_id'])
registry=Registry().with_resources(resources);fields=json.loads(a.fields.read_text());bases={}
for r in fields:
 if 'baseEntity'in r:bases.setdefault(r['entity'],r['baseEntity'])
schema=json.loads((a.root/'schemas/privacy-checkpoint.schema.json').read_text())['$defs']['completion_request'];validator=Draft202012Validator(schema,registry=registry,format_checker=FormatChecker());vectors=[]
for scope in ['TENANT','GLOBAL_OWNER']:
 for subsystem in ['SOURCE','RESTORE']:
  watermark=copy.deepcopy(bases['privacy_watermark']);ack=copy.deepcopy(bases['privacy_store_ack'])
  member={'subsystem':subsystem,'store_id':'store_restore' if subsystem=='RESTORE' else 'store_source','store_generation':7,'projection_kind':None}
  for record in [watermark,ack]:record.update(scope_kind=scope,tenant_id='tenant_fixture' if scope=='TENANT' else None,global_owner_id='owner_fixture' if scope=='GLOBAL_OWNER' else None,target_id='submission_fixture',target_kind='SUBMISSION')
  watermark.update(id='watermark_fixture',version=9,target_version=9,required_consumers=[member])
  ack.update(id='ack_fixture',watermark_id='watermark_fixture',subsystem=subsystem,store_id=member['store_id'],store_generation=7,applied_revision=9,required_revision=9,watermark_revision=9,target_revision=9)
  request={'watermark':watermark,'checkpoints':[ack],'current_store_registry_revision':7,'current_store_generations':[member]}
  errors=list(validator.iter_errors(request));vectors.append({'id':scope+'_'+subsystem,'schema':'schemas/privacy-checkpoint.schema.json#/$defs/completion_request','request':request,'expected_schema_valid':True,'observed_schema_valid':not errors,'errors':[{'instance':list(e.absolute_path),'schema':list(e.absolute_schema_path),'message':e.message}for e in errors]})
provenance=verify(a.root,list((a.root/'schemas').rglob('*.json'))+[a.root/'EVENT_CATALOG.json'],a.source_sha,a.source_manifest)
window_vectors=[]
window_schema=json.loads((a.root/'schemas/automation_window.entity.schema.json').read_text())
for scope_kind,expected in [('TENANT',True),('RESOURCE',True),('GLOBAL_OWNER',False)]:
 record=copy.deepcopy(bases['automation_window']);record['scope_kind']=scope_kind;record['tenant_id']='tenant_fixture'if scope_kind!='GLOBAL_OWNER'else None
 errors=list(Draft202012Validator(window_schema,registry=registry).iter_errors(record))
 window_vectors.append({'id':'AUTOMATION_'+scope_kind,'record':record,'expected_schema_valid':expected,'observed_schema_valid':not errors,'errors':[{'instance':list(e.absolute_path),'schema':list(e.absolute_schema_path),'message':e.message}for e in errors]})
report={'window_vectors':window_vectors,'provenance':provenance,'source_sha':a.source_sha,'runtime':'NOT_RUN','scope':'SCHEMA_CONTROLS_ONLY; no quorum/unique SQL execution','counts':{'scope_consumer_boundary_occurrences':len(inventory),'completion_controls':len(vectors),'automation_window_controls':len(window_vectors),'normative_shape_mismatches':sum(v['expected_schema_valid']!=v['observed_schema_valid']for v in vectors+window_vectors)},'vectors':vectors,'inventory':inventory,'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest()};a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report['counts']));raise SystemExit(1 if report['counts']['normative_shape_mismatches'] or provenance['failures'] else 0)
