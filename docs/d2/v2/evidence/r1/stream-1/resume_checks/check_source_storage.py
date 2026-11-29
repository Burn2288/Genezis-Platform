"""Addressed immutable-source/current-config documentary model, not product or SQL."""
from pathlib import Path
import json,hashlib,subprocess,copy,sys
root=Path(__file__).resolve().parents[4];repo=root.parents[2]
S3='c19102d1cdb93bbb2cceec36e648e95994d17dcb';chief='6d088a77c7b09345cbe0ef081017cecc64f561b0';wip='e0777cfa792a884062cfe9397a687d69dad029dd'
inputs=[]
def read(sha,path):
 p='docs/d2/v2/'+path;b=subprocess.check_output(['git','show',sha+':'+p],cwd=repo);inputs.append({'source_sha':sha,'path':p,'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest()});return b
common=json.loads(read(S3,'schemas/current-config-source.schema.json'))['$defs'];private=json.loads(read(chief,'schemas/operational-records.schema.json'))['$defs']
assert all(common[n]==private[n] for n in ['ConfigRevision','ActiveConfig','ProcessConfigApplication','ConfigAudit'])
schema=json.loads(read(S3,'schemas/campaign-mapping-source.schema.json'));cfg_schema=json.loads(read(S3,'schemas/deployment-config.schema.json'))
assert cfg_schema['dependentRequired']['campaign_mapping_ref']==['campaign_mapping_sha256']
assert cfg_schema['dependentRequired']['campaign_mapping_sha256']==['campaign_mapping_ref']
read(S3,'INTERNAL_PROTOCOLS.json');read(chief,'OPERATIONAL_INVENTORY.json')
read(wip,'SOURCE_INPUT_STORAGE.md');read(wip,'SOURCE_INPUT_INVENTORY.json')
# JCS-compatible witness subset: ASCII keys/strings, finite safe integers, no floats.
def jcs_subset(x):return json.dumps(x,sort_keys=True,ensure_ascii=False,separators=(',',':')).encode()
bundle={'revision':1,'tenant_id':'tenant-test','community_id':'community-test','effective_at':'2026-11-29T12:00:00Z','routes':[{'route_fingerprint':'a'*64,'route_id':'route-test','campaign_id':'campaign-test'}]}
canonical=jcs_subset(bundle);digest=hashlib.sha256(canonical).hexdigest();row={'deployment_id':'deployment-test','tenant_id':'tenant-test','community_id':'community-test','revision':1,'digest':digest,'mapping':bundle,'config_version':1,'created_at':'2026-11-29T12:00:01Z'}
assert set(bundle)==set(schema['$defs']['CampaignMappingBundle']['required'])
assert set(row)==set(schema['$defs']['CampaignMappingRevision']['required'])
ledger={}
def publish(x):
 key=tuple(x[k] for k in ['deployment_id','tenant_id','community_id','revision'])
 if x['tenant_id']!=x['mapping']['tenant_id'] or x['community_id']!=x['mapping']['community_id'] or x['revision']!=x['mapping']['revision']:return 'DENY_BODY_KEY'
 routes=x['mapping']['routes'];fps=[r['route_fingerprint'] for r in routes]
 if len(fps)!=len(set(fps)):return 'DENY_ROUTE_DUPLICATE'
 body=jcs_subset(x['mapping'])
 if len(body)>1048576 or hashlib.sha256(body).hexdigest()!=x['digest']:return 'DENY_DIGEST'
 if key in ledger:
  old=ledger[key]
  return 'UNCHANGED' if old['digest']==x['digest'] and jcs_subset(old['mapping'])==body else 'CONFLICT'
 ledger[key]=copy.deepcopy(x);return 'STAGED'
cases=[]
def check(name,actual,want):
 assert actual==want,(name,actual,want);cases.append({'case':name,'actual':actual,'expected':want})
check('candidate row inert',publish(row),'STAGED')
again=copy.deepcopy(row);again.update(config_version=2,created_at='2026-11-29T12:01:00Z');check('identical content reused by later config',publish(again),'UNCHANGED');check('original publication revision preserved',next(iter(ledger.values()))['config_version'],1)
changed=copy.deepcopy(row);changed['mapping']['routes'][0]['campaign_id']='different';changed['digest']=hashlib.sha256(jcs_subset(changed['mapping'])).hexdigest();check('changed content same key conflicts',publish(changed),'CONFLICT')
wrong=copy.deepcopy(row);wrong['tenant_id']='foreign';check('row/body mismatch',publish(wrong),'DENY_BODY_KEY')
wrong=copy.deepcopy(row);wrong['mapping']['routes'].append(dict(wrong['mapping']['routes'][0],campaign_id='other'));wrong['digest']=hashlib.sha256(jcs_subset(wrong['mapping'])).hexdigest();check('same fingerprint differing route object',publish(wrong),'DENY_ROUTE_DUPLICATE')
current={'deployment':'deployment-test','tenant':'tenant-test','community':'community-test','version':2,'generation':3,'config_status':'ACTIVE','config_digest_ok':True,'mapping_digest':digest,'mapping_ref_ok':True,'process_instance':'process-test','own_instance':'process-test','process_deployment':'deployment-test','applied':2,'readiness':'READY','heartbeat_age':1,'release_matches':True,'mode':'ingress','effective':True,'observed_fingerprint':'a'*64,'restore_open':True,'configured':True}
def admit(c):
 if not c['restore_open'] or c['config_status']!='ACTIVE' or not c['config_digest_ok'] or c['applied']!=c['version'] or c['readiness']!='READY' or c['heartbeat_age']>30 or not c['release_matches'] or c['process_instance']!=c['own_instance'] or c['process_deployment']!=c['deployment'] or c['mode']not in ['ingress','worker','all']:return 'CLOSED'
 if not c['configured']:return 'UNKNOWN'
 if not c['mapping_ref_ok'] or c['mapping_digest']!=row['digest'] or c['deployment']!=row['deployment_id']:return 'CLOSED'
 if c['tenant']!=row['tenant_id'] or c['community']!=row['community_id'] or not c['effective'] or c['observed_fingerprint']!='a'*64:return 'UNKNOWN'
 return 'MATCHED_PAIR'
check('original row selected by current config2',admit(current),'MATCHED_PAIR')
for key,value in [('config_status','PENDING_RESTART'),('applied',1),('readiness','DRAINING'),('heartbeat_age',31),('process_instance','other'),('process_deployment','foreign'),('release_matches',False),('mapping_digest','b'*64),('deployment','other'),('mode','op-auth'),('restore_open',False),('mapping_ref_ok',False)]:
 q=dict(current);q[key]=value;check('deny '+key,admit(q),'CLOSED')
for key,value in [('configured',False),('tenant','other'),('community','other'),('effective',False),('observed_fingerprint','c'*64)]:
 q=dict(current);q[key]=value;check('unknown '+key,admit(q),'UNKNOWN')
# A changed generation invalidates preloaded snapshot; SQL locking itself is not executed.
check('generation changed since preload requires readback',current['generation']==2,False)
for p in ['OPERATIONAL_STORAGE.md','BUILD_RUN_CONFIG.md','14_OPERATIONS.md','evidence/r1/stream-1/RESUME_SOURCE_STORAGE_DISPOSITION.json','evidence/r1/stream-1/resume_checks/check_source_storage.py']:
 b=(root/p).read_bytes();inputs.append({'source_sha':'LOCAL_CHECK_SOURCE','path':'docs/d2/v2/'+p,'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest()})
print(json.dumps({'scope':'ADDRESSED_SOURCE_STORAGE_DOCUMENT_MODEL_ONLY','source_sha':subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip(),'cases':cases,'count':len(cases),'same_four_config_defs':True,'fixture':row,'fixture_scope':'ASCII/integer JCS-compatible subset only; not a complete RFC8785 implementation','inputs':inputs,'dependencies':{'python':sys.version,'libraries':'stdlib json/hashlib/subprocess/copy/pathlib/sys only; fixture and predicates in pinned checker'},'pending':['S3 PublishResult STAGED/inert vs active delta and deployment key wording','S4 physical inventory addition and preserved three private-interface requests','Final integrated source readback'],'runtime':'NOT_RUN','SQL':'NOT_RUN','crypto':'NOT_RUN','independent_acceptance':'NOT_ASSIGNED'},ensure_ascii=False,indent=2))
