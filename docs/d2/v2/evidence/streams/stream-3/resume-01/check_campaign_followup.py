"""Targeted documentary campaign + preservation checks. No full146 regression."""
from pathlib import Path
import json,copy,sys,subprocess,hashlib,importlib.metadata
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from preservation_boundary import evaluate,baseline,finite_columns,PINS,EXCLUSIONS
R=Path('docs/d2/v2');O=R/'evidence/streams/stream-3/resume-01';checks=[]
def check(name,valid):checks.append({'check':name,'valid':bool(valid)})
schema=json.loads((R/'schemas/campaign-mapping-source.schema.json').read_text());Draft202012Validator.check_schema(schema)
reg=Registry().with_resource('urn:campaign-source',Resource.from_contents(schema));fc=FormatChecker()
def valid(definition,obj):return Draft202012Validator({'$ref':'urn:campaign-source#/$defs/'+definition},registry=reg,format_checker=fc).is_valid(obj)
f=json.loads((O/'CAMPAIGN_FINITE_CASES.json').read_text())
check('closed current operational record',valid('CampaignMappingRevision',f['record_fixture']))
check('publish request fixture',valid('PublishRequest',f['publish_request_fixture']))
bad=copy.deepcopy(f['publish_request_fixture']);bad['deployment_id']='client-deployment';check('deployment is derived not client authority field',not valid('PublishRequest',bad))
for state in ['STAGED','ACTIVE','UNCHANGED']:check('result branch '+state,valid('PublishResult',{'revision':1,'state':state}))
check('unknown result branch rejected',not valid('PublishResult',{'revision':1,'state':'READY'}))
for c in f['cases']:
 x=c['input'];usable=all(x[k]for k in ['selected_current_config','selected_ref_digest','own_ready','own_applied_current','own_release_mode_current','effective','route_matches'])and x['heartbeat_age']<=30
 if not all(x[k]for k in ['authorized_config','deployment_matches','community_matches','input_valid']):state='DENIED';usable=False
 elif x['existing']and not(x['digest_equal']and x['content_equal']):state='CONFLICT';usable=False
 elif x['existing']:state='UNCHANGED'
 else:state='ACTIVE'if all(x[k]for k in ['selected_current_config','selected_ref_digest','own_ready','own_applied_current','own_release_mode_current','effective'])and x['heartbeat_age']<=30 else'STAGED'
 actual={'state':state,'usable':usable,'config_version':x['original_config_version']};check(c['case'],actual==c['expected'])
for c in f['consumer_cases']:check(c['case'],('UNKNOWN_PAIR'if not c['configured']else'DENY_SOURCE_ADMISSION'if not c['input_valid']else'CONTINUE')==c['expected'])
ip=json.loads((R/'INTERNAL_PROTOCOLS.json').read_text())['campaign_mapping_publisher'];check('writer exact deployment composite key','key(deployment_id,tenant_id,community_id,revision)'in ip['writer']);check('protocol current vs replay state branch',all(s in ip['publication_result']for s in ['STAGED','ACTIVE','UNCHANGED','own READY']))
# Test the preservation component without running missing-private-schema regression.
real=lambda p:Path(p).read_bytes();bc,ex=evaluate(real);checks.extend(bc)
check('exactly mutable chief packaging excluded',{x['path']for x in ex}=={'docs/d2/v2/MANIFEST.json','docs/d2/v2/MACHINE_READABLE_INDEX.json'})
check('exclusions point to chief delivery checkers',all('check_delivery_manifest.py'in x['verification']and 'check_delivery_applicability.py'in x['verification']for x in ex))
# Changed manifest bytes are not consulted; actual owner/task pins still are.
seen=[]
def metadata_changed(p):
 seen.append(p)
 if p in [x['path']for x in EXCLUSIONS]:return b'legitimate integration metadata changed'
 return real(p)
mut,_=evaluate(metadata_changed);check('metadata changes cannot cause old-base byte assertion',all(x['valid']for x in mut)and not any(x['path']in seen for x in EXCLUSIONS))
path='docs/d2/v2/OP_STORAGE.md';text=real(path);extended=text+b'\n-- legitimate new S4 content\n';mut,_=evaluate(lambda p:extended if p==path else real(p));check('OP_STORAGE later additions allowed while prior fixes hold',all(x['valid']for x in mut))
broken=text.replace(b'isfinite(initialized_at)',b'length(initialized_at)',1);mut,_=evaluate(lambda p:broken if p==path else real(p));check('timestamp length regression rejected',any(not x['valid']for x in mut))
mut,_=evaluate(lambda p:b'changed task'if p==PINS[-1]else real(p));check('actual task pin change rejected',any(not x['valid']for x in mut))
paths=[Path(__file__).resolve().relative_to(Path.cwd()),O/'preservation_boundary.py',O/'check_product_sources.py',O/'CAMPAIGN_FINITE_CASES.json',R/'schemas/campaign-mapping-source.schema.json',R/'INTERNAL_PROTOCOLS.json',R/'OP_STORAGE.md',*map(Path,PINS)]
paths.append(O/'CAMPAIGN_SOURCE_READBACK.json')
source=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip();inputs=[];exact=True
for p in paths:
 b=p.read_bytes();inputs.append({'path':str(p),'sha256':hashlib.sha256(b).hexdigest()});old=subprocess.run(['git','show',source+':'+str(p)],capture_output=True)
 if old.returncode or old.stdout!=b:exact=False
dependency_files=[]
for file in sorted({str(Path(m.__file__).resolve())for m in list(sys.modules.values())if getattr(m,'__file__',None)and Path(m.__file__).is_file()} | {str(Path(sys.executable).resolve())}):
 dependency_files.append({'path':file,'sha256':hashlib.sha256(Path(file).read_bytes()).hexdigest()})
pinned_baseline_inputs=[{'source_sha':'7000614147ee37b1b3ea297880a5f8a4b232acf3','path':p,'sha256':hashlib.sha256(baseline(p)).hexdigest()}for p in PINS+['docs/d2/v2/OP_STORAGE.md']]
report={'dependency_files':dependency_files,'pinned_baseline_inputs':pinned_baseline_inputs,'scope':'TARGETED_CAMPAIGN_SOURCE_AND_PRESERVATION_BOUNDARY_ONLY','semantic_source_sha':f['semantic_source_sha'],'source_sha':source if exact else None,'source_parent_sha':source,'all_inputs_identical_to_source_commit':exact,'inputs':inputs,'dependencies':{'python':sys.version,'jsonschema':importlib.metadata.version('jsonschema'),'referencing':importlib.metadata.version('referencing')},'summary':{'checks':len(checks),'failures':sum(not x['valid']for x in checks)},'checks':checks,'declared_exclusions':ex,'full146_schema_regression':'NOT_RUN_REQUIRED_S4_PRIVATE_DEFINITIONS_ABSENT','runtime':'NOT_RUN','SQL':'NOT_RUN','crypto':'NOT_RUN','achieved_level':'NONE'}
(O/'CAMPAIGN_FOLLOWUP_CHECK.json').write_text(json.dumps(report,indent=2)+'\n');print(report['summary']);print([x for x in checks if not x['valid']]);sys.exit(bool(report['summary']['failures']))
