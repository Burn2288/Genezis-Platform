"""Affected-only document/schema/finite models. No handlers, SQL, provider or host execution."""
from pathlib import Path
import json,hashlib,subprocess,copy,sys,importlib.metadata as md
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
from jsonschema import Draft202012Validator,FormatChecker
root=Path(__file__).resolve().parents[4];repo=root.parents[2]
S4='f8db843d0c9ea8fe8ac428f5db8c6772b2e8f84d';OLD='673a987ed51926452e4e9a107049bc1e5fb7e191';S3='110ad669ccc18c992d1ff87a97052574f197bb06';DOC='f7f49dd51487bd89c9efd2e808bb4e9a7ead641a';inputs={}
def read(sha,p):
 path='docs/d2/v2/'+p;b=subprocess.check_output(['git','show',sha+':'+path],cwd=repo);inputs[(sha,path)]={'source_sha':sha,'path':path,'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest()};return b
load=lambda sha,p:json.loads(read(sha,p))
native=load(S4,'schemas/op-config-native.schema.json');ops=load(S4,'schemas/op-security.schema.json');old=load(OLD,'schemas/op-security.schema.json')
assert ops['$defs']['ConfigMigrateFdEnvelope']==old['$defs']['OpAuthFdEnvelope']
assert len(ops['$defs']['OpAuthFdEnvelope']['oneOf'])==3
base='file:///fixed-source/schemas/'
reg=Registry()
for name,obj in [('op-config-native.schema.json',native),('op-security.schema.json',ops)]:
 q=copy.deepcopy(obj);q['$id']=base+name;reg=reg.with_resource(base+name,Resource.from_contents(q,default_specification=DRAFT202012))
cases=[]
def check(name,actual,expected=True):
 assert actual==expected,(name,actual,expected);cases.append({'case':name,'actual':actual,'expected':expected})
def valid(name,x):return not list(Draft202012Validator({'$ref':base+'op-config-native.schema.json#/$defs/'+name},registry=reg,format_checker=FormatChecker()).iter_errors(x))
target={'release_manifest_sha256':'a'*64,'release_authorization_sha256':'b'*64,'migration_plan_sha256':'c'*64,'migration_from':1,'migration_target':2,'config_digest':'d'*64,'config_version':2}
request={'version':1,'request_id':'test-request','deployment_id':'test-deployment','command':'ConfigApply','phase':'APPLY','case_id':'test-case','case_version':1,'jit_id':'test-jit','target':target,'expected_parent':1,'current_config_digest':'e'*64,'candidate_config_digest':'d'*64,'candidate_config_version':2,'expected_schema_version':1,'original_request_id':None}
fd={'version':1,'request_id':'test-request','deployment_id':'test-deployment','op_session_id':'test-session','op_session_secret':'A'*43,'case_id':'test-case','case_version':1,'jit_id':'test-jit','approval_id':'test-approval','proof_id':'test-proof','command':'ConfigApply','phase':'APPLY','intent_digest':'1'*64,'request_sha256':'2'*64}
for phase,cmd in [('READ','ConfigRead'),('PROPOSE','ConfigPropose'),('APPLY','ConfigApply'),('ACTIVATE','ConfigApply'),('STATUS','ConfigRead')]:
 x=copy.deepcopy(request);x.update(phase=phase,command=cmd,original_request_id='test-original' if phase in ['STATUS','ACTIVATE']else None)
 f=dict(fd,phase=phase,command=cmd);check('complete native request '+phase,valid('ConfigNativeRequest',x));check('complete native FD '+phase,valid('ConfigNativeFdEnvelope',f))
 bad=dict(x,command='ConfigMigrate');check('wrong command arm '+phase,valid('ConfigNativeRequest',bad),False)
for name,change in [('APPLY missing candidate',{'candidate_config_version':None}),('ACTIVATE missing original',{'phase':'ACTIVATE'}),('extra selector',{'sql':'forbidden'})]:
 x=dict(request,**change);check(name,valid('ConfigNativeRequest',x),False)
q=dict(fd,op_session_secret='A'*42+'B');check('noncanonical secret encoding',valid('ConfigNativeFdEnvelope',q),False)
# Normative integer/ASCII JCS-compatible digest witnesses, not general RFC8785 implementation.
enc=lambda x:json.dumps(x,sort_keys=True,separators=(',',':')).encode()
digest=lambda domain,x:hashlib.sha256(domain.encode()+b'\0'+enc({k:v for k,v in x.items()if k!='request_id'})).hexdigest()
check('transport retry id excluded from config intent',digest('CONFIG_NATIVE_V1',request)==digest('CONFIG_NATIVE_V1',dict(request,request_id='retry')))
check('original target locator remains config intent-bound',digest('CONFIG_NATIVE_V1',dict(request,phase='STATUS',original_request_id='one'))==digest('CONFIG_NATIVE_V1',dict(request,phase='STATUS',original_request_id='two')),False)
check('candidate substitution changes config intent',digest('CONFIG_NATIVE_V1',request)==digest('CONFIG_NATIVE_V1',dict(request,candidate_config_digest='f'*64)),False)
# Selected authority/state witnesses, not the actual OP/config controller.
def config_effect(phase,*,fresh=True,current=True,static=False,pending=False,original=False,matched=True,receipt=False):
 if not current or not matched:return 'DENIED'
 if receipt:return 'REPLAY_NO_EFFECT'
 if not fresh:return 'DENIED'
 if phase in ['READ','PROPOSE','STATUS']:return 'READ_ONLY'
 if phase=='ACTIVATE':return 'ACTIVATED' if pending and original else 'DENIED'
 return 'PENDING_RESTART' if static else 'HOT_CAS'
for name,phase,kw,want in [('STATIC apply','APPLY',{'static':True},'PENDING_RESTART'),('Startup cannot activate','ACTIVATE',{'pending':True,'original':True,'fresh':False},'DENIED'),('Fresh static ACTIVATE','ACTIVATE',{'pending':True,'original':True},'ACTIVATED'),('Different original denied','ACTIVATE',{'pending':True,'original':False},'DENIED'),('Lost reply expired bound proof read','APPLY',{'receipt':True,'fresh':False},'REPLAY_NO_EFFECT'),('Changed request replay denied','APPLY',{'receipt':True,'matched':False},'DENIED'),('Revoked visibility denies replay','APPLY',{'receipt':True,'current':False},'DENIED'),('STATUS never resumes','STATUS',{},'READ_ONLY')]:check(name,config_effect(phase,**kw),want)
release={'version':1,'request_id':'test-switch','deployment_id':'test-deployment','host_id':'test-host','case_id':'test-case','case_version':1,'jit_id':'test-jit','action':'ConfigApply','phase':'RELEASE_SWITCH','target':target,'old_release_manifest_sha256':'3'*64,'old_release_authorization_sha256':'4'*64,'old_config_version':1,'old_config_digest':'e'*64,'new_config_version':2,'new_config_digest':'d'*64,'expected_schema_version':1,'expected_host_generation':5,'direction':'UPGRADE','original_request_id':None}
check('Complete release request',valid('ReleaseSwitchRequest',release));check('Release status locator required',valid('ReleaseSwitchRequest',dict(release,phase='RELEASE_STATUS')),False)
check('Complete release status',valid('ReleaseSwitchRequest',dict(release,phase='RELEASE_STATUS',original_request_id='test-switch')))
check('No shell/path field',valid('ReleaseSwitchRequest',dict(release,path='/arbitrary')),False)
check('Release/config intent domains distinct',digest('RELEASE_SWITCH_V1',request)==digest('CONFIG_NATIVE_V1',request),False)
def host_result(*,terminal=False,current=True,deadline=True,unresolved_other=False,journal=False,new=False,old=False,matching=True):
 if terminal:return 'NO_EXECUTE'
 if journal and new and matching:return 'CONFIRMED_EVIDENCE_ONLY'
 if journal or new or not matching:return 'UNKNOWN'
 if old:return 'NOT_SWITCHED'
 if not current or not deadline or unresolved_other:return 'NO_EXECUTE'
 return 'MAY_EXECUTE_ONCE'
for name,kw,want in [('Fresh bounded host action',{},'MAY_EXECUTE_ONCE'),('Expired no new action',{'deadline':False},'NO_EXECUTE'),('Revoked no new action',{'current':False},'NO_EXECUTE'),('UNKNOWN blocks next reservation',{'unresolved_other':True},'NO_EXECUTE'),('Post-pointer SQL confirm after expiry',{'journal':True,'new':True,'deadline':False},'CONFIRMED_EVIDENCE_ONLY'),('New pointer no journal',{'new':True},'UNKNOWN'),('Journal ambiguous pointer',{'journal':True},'UNKNOWN'),('Wrong generation',{'journal':True,'new':True,'matching':False},'UNKNOWN'),('Conclusive old pointer',{'old':True},'NOT_SWITCHED'),('Terminal never reexecutes',{'terminal':True},'NO_EXECUTE')]:check(name,host_result(**kw),want)
compatible=lambda old,new,s:old[0]<=s<=old[1]and new[0]<=s<=new[1]
for name,a,b,s,want in [('Direct A to C after migration',(1,1),(2,2),2,False),('A to bridge before migration',(1,1),(1,2),1,True),('Bridge to C after migration',(1,2),(2,2),2,True),('Rollback C to bridge',(2,2),(1,2),2,True),('Rollback C to A',(2,2),(1,1),2,False)]:check(name,compatible(a,b,s),want)
ports=load(S4,'OP_INTERNAL_PORTS.json')['native_config_namespace'];check('Five exact config ports',len(ports['ports']),5);check('Three fixed release ports',len(ports['release_ports']),3)
inv=load(S4,'OPERATIONAL_INVENTORY.json');check('op-auth inventory source closed','op-auth'in next(f['type']['enum']for x in inv['records']if x['record']=='ProcessConfigApplication'for f in x['fields']if f['name']=='mode'));check('Campaign mapping inventory present',any(x['record']=='CampaignMappingRevision'for x in inv['records']))
for p in ['OP_SECURITY.md','RELEASE_TRUST.md','OP_STORAGE.md','OP_S3_DELTA.md','OP_INVENTORY.json']:read(S4,p)
cfg=load(S3,'schemas/deployment-config.schema.json');build=read(DOC,'BUILD_RUN_CONFIG.md').decode();classes={}
for l in build.splitlines():
 if l.startswith('| HOT |')or l.startswith('| STATIC |'):classes[l.split('|')[1].strip()]=l.split('|')[2].split(';')[0].strip().split(', ')
flat=classes['HOT']+classes['STATIC']+['audit_required','operations_profile','config_version'];check('Actual common config keys classified once',len(flat)==len(set(flat))and set(flat)==set(cfg['properties']))
# Affected common source semantic joins, not complete graph/schema qualification.
ip=load(S3,'INTERNAL_PROTOCOLS.json');pb=next(p for p in ip['protocols']if p['entity']=='provider_binding');check('Bootstrap actual root in provider writer','CR-02.bootstrap.session.establish.v1'in pb['coordinator']['root_commands']);check('Independent Telegram provider audience arm',any(w['field']=='audience'and'INDEPENDENT_TELEGRAM_BOOTSTRAP'in w['assignment']for w in pb['writes']))
cat=load(S3,'COMMAND_CATALOG.json');ids={x['id']for x in cat['operations']};check('Two actual OP_CASE readers',{'CR-14.assurance.jit.read.v1','CR-10.op.case.diagnostics.read.v1'}<=ids)
# Prior38 readiness-model cases not re-executed. Compare only unchanged actual semantic subinputs.
preserved=[]
for p in ['COLD_RESTORE.md','schemas/bootstrap-telegram-identity-source.schema.json']:
 oldb=read(OLD,p);newb=read(S4,p);assert oldb==newb;pReserved={'path':p,'old_source':OLD,'new_source':S4,'sha256':hashlib.sha256(newb).hexdigest()};preserved.append(pReserved)
heading='## DOC-P04 — exact ordinary readiness from S4 673a987'
for p in ['BUILD_RUN_CONFIG.md','14_OPERATIONS.md','OPERATIONAL_STORAGE.md']:
 oldt=read('41bf4b678613ebe764b8507af6bf57a8914f2726',p).decode();newt=read(DOC,p).decode();section=lambda t:t.split(heading,1)[1].split('\n## ',1)[0].strip();assert section(oldt)==section(newt);preserved.append({'path':p,'unit':heading,'old_source':'41bf4b678613ebe764b8507af6bf57a8914f2726','new_source':DOC,'section_utf8_sha256':hashlib.sha256(section(newt).encode()).hexdigest()})
read(DOC,'03_ARCHITECTURE.md');read(DOC,'evidence/r1/stream-1/RESUME_NATIVE_READBACK.json')
script=Path(__file__).read_bytes();checker_sha=subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip();inputs[(checker_sha,str(Path(__file__).relative_to(repo)))]={'source_sha':checker_sha,'path':str(Path(__file__).relative_to(repo)),'bytes':len(script),'sha256':hashlib.sha256(script).hexdigest()}
deps=[]
for name in ['jsonschema','referencing','jsonschema-specifications','attrs','rpds-py']:
 dist=md.distribution(name);files=[]
 for p in dist.files or []:
  if str(p).endswith(('.py','.so','.json')):
   f=dist.locate_file(p)
   if f.is_file():files.append({'path':str(p),'sha256':hashlib.sha256(f.read_bytes()).hexdigest()})
 deps.append({'distribution':name,'version':dist.version,'files':files,'file_inventory_sha256':hashlib.sha256(enc(files)).hexdigest()})
print(json.dumps({'scope':'AFFECTED_NATIVE_CONFIG_RELEASE_BUILD_COMMON_SOURCE_CHECKS_ONLY','document_source_sha':DOC,'checker_source_sha':checker_sha,'S4_source_sha':S4,'S3_common_source_sha':S3,'cases':cases,'count':len(cases),'fixtures':{'native_request':request,'native_fd':fd,'release_request':release},'preserved_readiness_subinputs':preserved,'old38_disposition':'Not rerun. Original full report remains scoped to original source; unchanged predicate/policy subinputs are byte/section-hash evidenced. Old unresolved-interface assertions are superseded, not carried as current PASS.','inputs':list(inputs.values()),'dependencies':{'python':sys.version,'python_executable_sha256':hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest(),'package_source_inventories':deps},'limitations':'Schema shape + explicit finite documentary predicates only. Synthetic source booleans are model assumptions, not DTO authority. No actual OP/JIT/SQL/host/signature/JWKS concurrency execution or independent PASS. JCS digest examples use integer/ASCII subset.','completion':'S1 actual integration/readback complete in this scope; reverse S4 and S3 full fixture/overall packaging verdict remain separate','runtime':'NOT_RUN','achieved_level':'NONE'},ensure_ascii=False,indent=2))
