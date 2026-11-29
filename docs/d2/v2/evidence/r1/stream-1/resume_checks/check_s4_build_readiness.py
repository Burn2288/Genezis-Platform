"""Finite documentary readiness/actual-source checks; no product, SQL, provider or signature execution."""
from pathlib import Path
import json,hashlib,subprocess,sys
root=Path(__file__).resolve().parents[4];repo=root.parents[2]
DOC='41bf4b678613ebe764b8507af6bf57a8914f2726';S4='673a987ed51926452e4e9a107049bc1e5fb7e191';CHIEF='c3fcc0ad0f7948e18e37687aa47dc6db93fd25bc'
inputs=[]
def read(sha,p):
 path='docs/d2/v2/'+p;b=subprocess.check_output(['git','show',sha+':'+path],cwd=repo);inputs.append({'source_sha':sha,'path':path,'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest()});return b
source={p:read(S4,p) for p in ['OP_S3_DELTA.md','12_AUTH_PRIVACY.md','COLD_RESTORE.md','schemas/bootstrap-telegram-identity-source.schema.json','OP_INTERNAL_PORTS.json','OP_INVENTORY.json','OP_SECURITY.md','OPERATIONAL_INVENTORY.json','schemas/op-security.schema.json','RELEASE_TRUST.md']}
texts={p:read(DOC,p).decode() for p in ['BUILD_RUN_CONFIG.md','14_OPERATIONS.md','OPERATIONAL_STORAGE.md','03_ARCHITECTURE.md','evidence/r1/stream-1/RESUME_S4_ACTUAL_READBACK.json']}
for p,t in texts.items():assert (root/p).read_text()==t,('local documentary input changed',p)
policy=json.loads(source['schemas/bootstrap-telegram-identity-source.schema.json'])['$defs']['BootstrapTelegramPolicy']
assert policy['additionalProperties']is False
for k,v in [('jwt_algorithm','RS256'),('provider_issuer','https://oauth.telegram.org'),('jwks_uri','https://oauth.telegram.org/.well-known/jwks.json'),('provider_scopes',['profile']),('context_seconds',300),('jwt_max_age_seconds',300),('jwks_cache_seconds',60),('nomination_authorization','CURRENT_SCOPED_INSTALLED_NOMINATION_ISSUER')]:assert policy['properties'][k]['const']==v
for name in ['bootstrap_telegram_policy_ref','bootstrap_telegram_policy_sha256']:
 assert all(name in texts[p] for p in ['BUILD_RUN_CONFIG.md','14_OPERATIONS.md','OPERATIONAL_STORAGE.md'])
assert 'SHA256(RFC8785 exact closed policy JSON)'in texts['BUILD_RUN_CONFIG.md']
for p in ['BUILD_RUN_CONFIG.md','14_OPERATIONS.md','OPERATIONAL_STORAGE.md']:
 assert 'Genesis: NORMAL AND fence=0 AND case_id=NULL AND lease_id=NULL'in texts[p]
 assert 'Post-cold: NORMAL AND fence>=1 AND retained COMPLETED case/exact restored target'in texts[p]
 assert 'RESTORE_LOCKED/REOPEN_PENDING deny even with an old ACK'in texts[p]
assert len(json.loads(source['OP_INTERNAL_PORTS.json'])['bootstrap_namespace']['ports'])==8
assert 'STAGED'in json.loads(read(CHIEF,'schemas/campaign-mapping-source.schema.json'))['$defs']['PublishResult']['properties']['state']['enum']
# Explicit finite model of the owned S4 predicate; not a claim that any runtime gate implements it.
common=['roots_current','policy_profile_current','generation_matches','clock_safe','installed','config_valid','release_valid','schema_valid','key_privacy_audit_current','barriers_clear','history_consistent']
post=['completed_case','target_matches','ack_signature_current','ack_generation_matches','final_receipt_fence_matches','privacy_consumer_key_unknown_op_evidence_current']
g={k:True for k in common+post};g.update(state='NORMAL',fence=0,case=None,lease=None)
def ready(x):
 if x['state']!='NORMAL' or not all(x[k] for k in common):return False
 if x['fence']==0:return x['case']is None and x['lease']is None
 if not isinstance(x['fence'],int) or x['fence']<1:return False
 return x['case']is not None and all(x[k] for k in post)
cases=[]
def check(name,x,want):
 actual=ready(x);assert actual==want,(name,actual,want);cases.append({'case':name,'input':x,'expected_ready':want,'actual_ready':actual})
noack=dict(g,ack_signature_current=False,ack_generation_matches=False,completed_case=False,target_matches=False,final_receipt_fence_matches=False,privacy_consumer_key_unknown_op_evidence_current=False)
check('Valid genesis has no restore ACK',noack,True)
for k in common:
 x=dict(noack);x[k]=False;check('Genesis still requires '+k,x,False)
for changes in [{'case':'orphan'},{'lease':'orphan'},{'fence':-1},{'state':'RESTORE_LOCKED'},{'state':'REOPEN_PENDING'}]:check('Invalid genesis '+str(changes),dict(g,**changes),False)
p=dict(g,fence=1,case='completed-case',lease='completed-lease');check('Current post-cold target and evidence',p,True)
for k in common+post:
 x=dict(p);x[k]=False;check('Post-cold missing '+k,x,False)
for changes in [{'case':None},{'state':'RESTORE_LOCKED'},{'state':'REOPEN_PENDING'}]:check('Post-cold forbidden combination '+str(changes),dict(p,**changes),False)
# Exact unresolved interfaces checked against actual supplied source, not old assumptions.
fd=json.loads(source['schemas/op-security.schema.json'])['$defs']['OpAuthFdEnvelope'];assert fd['properties']['command']=={'const':'ConfigMigrate'}
mode=next(f['type']['enum']for r in json.loads(source['OPERATIONAL_INVENTORY.json'])['records']if r['record']=='ProcessConfigApplication'for f in r['fields']if f['name']=='mode');assert mode==['ingress','worker','all']
script=Path(__file__).read_bytes();inputs.append({'source_sha':subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip(),'path':str(Path(__file__).relative_to(repo)),'bytes':len(script),'sha256':hashlib.sha256(script).hexdigest()})
print(json.dumps({'scope':'TARGETED_S4_BOOTSTRAP_POLICY_AND_SHARED_ORDINARY_READINESS_DOCUMENT_CHECK','document_source_sha':DOC,'checker_source_sha':subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip(),'S4_source_sha':S4,'chief_source_sha':CHIEF,'count':len(cases),'cases':cases,'exact_source_checks':['Closed S4 policy constants/purposes and8 private producer ports','Both required policy ref/hash names in all3 owned docs; type/source/validation/absence table and canonical hash','Same genesis/post-cold prose in all3 owned startup/runbook/storage contracts','Chief campaign STAGED enum observed; not old unintegrated assumption','Actual S4 ConfigMigrate-only FD and stale inventory op-auth projection preserved as open'],'inputs':inputs,'dependencies':{'python':sys.version,'libraries':'stdlib pathlib/json/hashlib/subprocess/sys only; finite fixtures/model in this checker'},'required_next':['S4 reverse readback of actual build/readiness source41bf4b6','S3 accepted common bootstrap/OP_CASE/readiness joins on integrated SHA','S4 exact CONFIG-AUTH, PROCESS-MODE, RELEASE-SWITCH interface correction'],'limitations':'No schema-wide validation, browser/provider/JWKS/RS256/SQL/crypto concurrency or actual readiness execution. Model values/signature booleans are assumed documentary witnesses, not user authority or setters. No independent PASS.','runtime':'NOT_RUN','achieved_level':'NONE'},ensure_ascii=False,indent=2))
