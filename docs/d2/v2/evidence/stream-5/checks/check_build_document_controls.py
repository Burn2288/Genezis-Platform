"""Schema-only synthetic config/release controls; no build, boot, secrets or files verified."""
import argparse,copy,datetime,hashlib,json,re
from pathlib import Path
from source_provenance import verify
from jsonschema import Draft202012Validator,FormatChecker
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--source-manifest',type=Path);p.add_argument('--fixtures',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
f=FormatChecker()
@f.checks('date-time')
def date(v):
 if not isinstance(v,str):return True
 if not re.fullmatch(r'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d)',v):return False
 try:return datetime.datetime.fromisoformat(v.replace('Z','+00:00')).tzinfo is not None
 except ValueError:return False
config={'deployment_id':'synthetic_doc_fixture','region_id':'synthetic_region','config_version':1,'environment':'synthetic','process_mode':'all','database_ref':'file:///synthetic_db?version=1','secrets_root':'/run/secrets/genezis','public_origin':'http://127.0.0.1:8080','assets_dir':'/opt/genezis/release/web','migration_dir':'/opt/genezis/release/migrations','ingress_bind':'127.0.0.1:8080','health_bind':'127.0.0.1:8081','external_effects_enabled':False,'audit_required':True,'queue_per_tenant':1000,'worker_concurrency':4,'ingress_max_bytes':65536,'max_attempts':5,'retry_seconds':[1,5,30,120,600],'log_level':'INFO','operations_profile':'OPS-DAILY-UTC-1','allowed_browser_origins':['http://127.0.0.1:8080'],'webauthn_rp_id':'127.0.0.1','trusted_issuer_registry_ref':'file:///synthetic_issuers?version=1','trusted_reviewer_registry_ref':'file:///synthetic_reviewers?version=1','custody_connection_descriptor_ref':'file:///synthetic_custody_descriptor?version=1'}
release={'release_id':'SYNTHETIC_NOT_BUILT','source_commit':'a'*40,'source_tree':'b'*40,'backend_lock_sha256':'a'*64,'frontend_lock_sha256':'b'*64,'assets_sha256':'c'*64,'vendor_lock_sha256':'e'*64,'phase0_checksum':'f'*64,'schema_min':1,'schema_max':1,'migration_target':1,'target':'x86_64-unknown-linux-gnu','toolchain_revision':'BUILD-STACK-1','built_at':'2026-11-28T20:00:00Z','files':[{'path':path,'sha256':'d'*64,'bytes':0} for path in ['bin/genezis-core','web/index.html','web/assets/synthetic.js','web/vendor/telegram-web-app.js','web/vendor-lock.json','migrations/phase0.sql','migrations/1_initial.sql','LICENSES/SYNTHETIC','sbom.json']]}
vectors=[]
def add(id,kind,value,expected,semantic=None):vectors.append({'id':id,'schema':'schemas/'+kind+'.schema.json','value':value,'expected_schema_valid':expected,'future_semantic_requirement':semantic})
add('CONFIG-SYNTHETIC-FULL','deployment-config',config,True,'Fake refs only; no real DB or secrets; boot NOT_RUN')
for id,key,value in [('UNKNOWN','unknown_option',1),('NUMERIC_STRING','worker_concurrency','4'),('EFFECTS_IN_SYNTHETIC','external_effects_enabled',True),('RAW_SECRET_FIELD','password','SYNTHETIC_NON_SECRET'),('BAD_SECRET_REFERENCE','database_ref','file:///../escape')]:
 c=copy.deepcopy(config);c[key]=value;add('CONFIG-'+id,'deployment-config',c,False)
c=copy.deepcopy(config);c.update(environment='pilot',public_origin='https://synthetic.invalid');add('CONFIG-PILOT-MISSING-INPUTS','deployment-config',c,False)
add('RELEASE-FULL-SYNTHETIC','release-manifest',release,True,'All digests/byte counts fictional shape data; no artifact or lock digest verified')
for id,key,value in [('INVALID_DIGEST','assets_sha256','bad'),('INVALID_CALENDAR','built_at','2026-02-29T20:00:00Z'),('NO_FILES','files',[]),('NON_HEX_COMMIT','source_commit','z'*40)]:
 c=copy.deepcopy(release);c[key]=value;add('RELEASE-'+id,'release-manifest',c,False)
c=copy.deepcopy(release);c['files'][0]['path']='web/../synthetic_escape';add('RELEASE-PATH-TRAVERSAL-SEMANTIC-GUARD','release-manifest',c,True,'Artifact verifier must reject path traversal before extraction despite schema accepting it; NOT_RUN')
c=copy.deepcopy(release);c['schema_min']=2;c['schema_max']=1;add('RELEASE-INVERTED-RANGE-SEMANTIC-GUARD','release-manifest',c,True,'Compatibility validator must reject inverted range; schema alone does not implement relational comparison; NOT_RUN')
a.fixtures.write_text(json.dumps({'source_sha':a.source_sha,'runtime':'NOT_RUN','scope':'SYNTHETIC_SHAPES_ONLY_NO_ACTUAL_DIGEST_OR_PROVIDER_CLAIM','vectors':vectors},indent=2)+'\n');checks=[]
for row in vectors:
 schema=json.loads((a.root/row['schema']).read_text());errors=list(Draft202012Validator(schema,format_checker=f).iter_errors(row['value']));checks.append({'id':row['id'],'schema':row['schema'],'expected':row['expected_schema_valid'],'actual':not errors,'errors':[{'instance':list(e.absolute_path),'schema':list(e.absolute_schema_path),'message':e.message}for e in errors]})
provenance=verify(a.root,[a.root/'schemas/deployment-config.schema.json',a.root/'schemas/release-manifest.schema.json'],a.source_sha,a.source_manifest)
report={'provenance':provenance,'source_sha':a.source_sha,'runtime':'NOT_RUN','checks':checks,'counts':{'cases':len(checks),'mismatches':sum(r['expected']!=r['actual']for r in checks),'future_semantic_guard_controls':2},'fixture_sha256':hashlib.sha256(a.fixtures.read_bytes()).hexdigest(),'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest()};a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report['counts']));raise SystemExit(1 if report['counts']['mismatches'] or provenance['failures'] else 0)
