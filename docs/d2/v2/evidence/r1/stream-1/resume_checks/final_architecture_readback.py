"""Final bounded source readback only. No old tests, handlers, SQL or host execution."""
from pathlib import Path
import json,csv,io,hashlib,subprocess,sys
root=Path(__file__).resolve().parents[4];repo=root.parents[2]
X='8afbbc84083a47d86b623e39a0220dfff5d1dcf3';OWN='d0d1db8a843bd4c3a7f50c82147278d5b3f2979b';NATIVE='f8db843d0c9ea8fe8ac428f5db8c6772b2e8f84d';LOCK='3473285f40152fa8d718f02ba48c5e27cd08451e'
inputs={};checks=[]
def read(s,p):
 path='docs/d2/v2/'+p;b=subprocess.check_output(['git','show',s+':'+path],cwd=repo);inputs[(s,path)]={'source_sha':s,'path':path,'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest()};return b
load=lambda s,p:json.loads(read(s,p))
def check(n,c):assert c,n;checks.append(n)
check('Unified tree exact',subprocess.check_output(['git','rev-parse',X+'^{tree}'],cwd=repo,text=True).strip()=='e6babdbf22299655984b255000bb21a313a33edc')
for p in ['BUILD_RUN_CONFIG.md','14_OPERATIONS.md','OPERATIONAL_STORAGE.md','03_ARCHITECTURE.md','SOURCE_REGISTER.md']:
 check('S1 own document unchanged: '+p,read(X,p)==read(OWN,p))
for p in ['schemas/op-config-native.schema.json','COLD_RESTORE.md','schemas/bootstrap-telegram-identity-source.schema.json']:
 check('Previously reviewed native/cold/policy bytes unchanged: '+p,read(X,p)==read(NATIVE,p))
px=load(X,'OP_INTERNAL_PORTS.json');pn=load(NATIVE,'OP_INTERNAL_PORTS.json');check('Native port/codec mappings unchanged',px['native_config_namespace']==pn['native_config_namespace'])
ox=load(X,'schemas/op-security.schema.json')['$defs'];on=load(NATIVE,'schemas/op-security.schema.json')['$defs']
for name in ['OpAuthFdEnvelope','ConfigMigrateFdEnvelope','ActionBinding']:check('Native FD/action unit unchanged: '+name,ox[name]==on[name])
check('Latest shared host lock norm present',read(LOCK,'RELEASE_TRUST.md').decode().strip().split('\n\n')[-1] in read(X,'BUILD_RUN_CONFIG.md').decode())
ops=load(X,'COMMAND_CATALOG.json')['operations'];cap=list(csv.DictReader(io.StringIO(read(X,'CAPABILITY_MATRIX.csv').decode())));by={o['id']:o for o in ops}
check('Actual146 catalog/capability IDs match',len(ops)==len(cap)==146 and {r['operation_id']for r in cap}==set(by))
check('Actual capability/schema/owner/assurance mapping matches',all(all((r[k].split(';')[0] if k=='capability' else r[k])==by[r['operation_id']][k] for k in ['owner','capability','assurance','request_schema','result_schema','error_schema'])for r in cap))
extra=[r for r in cap if ';'in r['capability']];check('Conditional capability note has exact actual branch source',len(extra)==1 and extra[0]['operation_id']=='CR-01.settings.update.v1' and 'DETECTOR_EXCEPTIONS additionally rule.publish' in extra[0]['capability'] and 'settings.configure AND rule.publish'in by['CR-01.settings.update.v1']['all105_source_semantics'])
ip=load(X,'INTERNAL_PROTOCOLS.json');p={r['entity']:r for r in ip['protocols']}
st=list(csv.DictReader(io.StringIO(read(X,'STATE_TRANSITIONS.csv').decode())));st={r['transition_id']:r for r in st}
events=load(X,'EVENT_CATALOG.json');evlist=events.get('events',[]);eventids={v.get('id',v.get('event_id'))for v in evlist}
for id,fr,to,event in [('ST-277','ABSENT','PENDING','OpCaseApprovalRequested.v1'),('ST-278','PENDING','APPROVED|DECLINED','OpCaseApprovalDecided.v1')]:
 r=st[id];check('Actual private Approval edge/event/UOW '+id,r['machine']=='Approval'and r['from_state']==fr and r['to_state']==to and r['event_id']==event and event in eventids and r['external_effect']=='none' and id in p['approval']['state_transitions'])
check('Approval writer excludes own-close/revoke roots',p['approval']['coordinator']['root_commands']==['CR-14.assurance.jit.request.v1','CR-14.assurance.jit.decide.v1'])
check('Approval realm fence actual',all(s in p['approval']['guard'] for s in ['Realm fence','ordinary CR-14.assurance.approve','close/revoke reads/preserves Approval']))
pb=p['provider_binding'];check('Independent bootstrap subject/audience and actual root', 'CR-02.bootstrap.session.establish.v1'in pb['coordinator']['root_commands'] and any(w['field']=='provider_subject'and'profile.id'in w['assignment']for w in pb['writes'])and any(w['field']=='audience'and'INDEPENDENT_TELEGRAM_BOOTSTRAP'in w['assignment']for w in pb['writes']))
b=load(X,'evidence/streams/stream-3/resume-01/FIRST_CONTROL_BOOTSTRAP_BRIDGE.json');a=b['after_accepted_first_owner'];check('Corrected bootstrap bridge preserves conditional owner/promotion lineage',b['restricted_session']['state']=='BOOTSTRAP' and b['restricted_session']['purpose']=='BOOTSTRAP_RESTRICTED'and b['restricted_session']['tenant_id']is None and a['session']['id']==b['restricted_session']['id']and a['session']['audience']==b['bootstrap_binding']['audience']and a['session']['hard_expires_at']==b['restricted_session']['hard_expires_at']and a['capability_grant']['resource_id']is None and b['provider_observation']['actor_member_user_id']==b['bootstrap_binding']['provider_subject'])
check('Private OP_CASE reader names retained',{'CR-14.assurance.jit.read.v1','CR-10.op.case.diagnostics.read.v1'}<=set(by))
inv=load(X,'OPERATIONAL_INVENTORY.json');campaign=next(r for r in inv['records']if r['record']=='CampaignMappingRevision');check('Campaign same composite deployment source key',campaign.get('primary_key')==['deployment_id','tenant_id','community_id','revision'])
check('Config process op-auth inventory retained','op-auth'in next(f['type']['enum']for r in inv['records']if r['record']=='ProcessConfigApplication'for f in r['fields']if f['name']=='mode'))
cm=load(X,'schemas/campaign-mapping-source.schema.json');check('Campaign inert prepublication explicit','STAGED'in cm['$defs']['PublishResult']['properties']['state']['enum'])
disp=load(X,'evidence/streams/stream-3/resume-01/SESSION_TYPE_DISPOSITIONS.json')
for row in disp['types']:
 path=row['path'].removeprefix('docs/d2/v2/');check('Actual owned Session codec hash '+path,hashlib.sha256(read(X,path)).hexdigest()==row['sha256'])
session=p['session'];fields={w['field']:w['assignment']for w in session['writes']};check('Session activity/refresh source wiring retained','BUSINESS'in fields['last_activity_at']and'SessionRefreshUse'in fields['refresh_generation'])
read(X,'08_CONTRACTS.md');read(X,'10_DELIVERY_STATES.md');read(X,'RESOURCE_ADMISSION.md');read(X,'OP_SECURITY.md')
sha=subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip();b=Path(__file__).read_bytes();inputs[(sha,str(Path(__file__).relative_to(repo)))]={'source_sha':sha,'path':str(Path(__file__).relative_to(repo)),'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest()}
print(json.dumps({'status':'OWN_SCOPE_COMPLETE','source_sha':X,'source_tree':'e6babdbf22299655984b255000bb21a313a33edc','checker_source_sha':sha,'scope':'Final bounded architecture route readback only, no normative edits/review105/repeated38or58','checks':checks,'check_count':len(checks),'route_dispositions':{'native_config_release':'Unchanged own build/ops/architecture plus exact private schema/ports/legacy FD/action units and current shared-lock source; prior source reports not relabelled.','normal_cold_bootstrap':'Owned readiness route/cold/policy source unchanged; actual common bootstrap writer and conditional first-owner bridge coherent.','OP_CASE':'Actual Approval request/decision control transitions/events and realm fence support existing private reader route; no own-close Approval writer or external effect.','campaign_session':'Operational composite mapping/current config route retained; STAGED inert publication and current owned Session codec hashes/activity/refresh wiring confirmed.','capabilities':'Actual146 source IDs and owner/capability/assurance/schema bindings align; count is observed, not scope target.'},'inputs':list(inputs.values()),'dependencies':{'python':sys.version,'libraries':'stdlib pathlib/json/csv/io/hashlib/subprocess/sys; no external fixtures beyond exact pinned consumed source files'},'limitations':'This is S1 architecture source coherence/readback, not S3/S4 six counterexample resolution or S5 full frozen-X validation. No runtime/live/SQL/crypto/host/deploy/main, no overall READY/independent PASS. Previous38/58 source results remain historical; unchanged dependencies proved rather than reexecuted.','stop':'Known S1 bounded remainder complete; stop editing pending a separate concrete owner/chief instruction.','achieved_level':'NONE'},ensure_ascii=False,indent=2))
