"""Affected documentary readback; exact source imports, no handlers/runtime."""
import csv,hashlib,json,subprocess,posixpath
from pathlib import Path
R=Path('docs/d2/v2');E=R/'evidence/streams/stream-2';O=E/'resume'
SHA='fa09ddae28765d35133a52ce5e535752a380c003';PRIOR='96337d9dfe0e271dc41a0bc6d360ff8882dc77cf';WIP='e0777cfa792a884062cfe9397a687d69dad029dd'
inputs={};cache={}
def blob(sha,p):
 key=sha+':'+p
 if key not in cache:
  b=subprocess.check_output(['git','show',key],stderr=subprocess.DEVNULL);cache[key]=b;inputs[key]=hashlib.sha256(b).hexdigest()
 return cache[key]
def obj(sha,p):return json.loads(blob(sha,p))
def definition(ref,sha=SHA,relative='docs/d2/v2'):
 f,ptr=ref.split('#');p=posixpath.normpath(relative+'/'+f) if f else relative
 v=obj(sha,p)
 for bit in ptr.strip('/').split('/'):
  if bit:v=v[bit.replace('~1','/').replace('~0','~')]
 return p,v
def read(p):return list(csv.DictReader(p.open()))
def write(p,rows):
 with p.open('w') as f:w=csv.DictWriter(f,fieldnames=list(rows[0]),lineterminator='\n');w.writeheader();w.writerows(rows)
for p in ['UX_ACTIONS.csv','SCREEN_CATALOG.csv','evidence/streams/stream-2/PERSONAL_105_GAP_DISPOSITIONS.csv','evidence/streams/stream-2/JOURNEY_REVIEW_105.csv']:
 blob(PRIOR,'docs/d2/v2/'+p)
ops=obj(SHA,'docs/d2/v2/COMMAND_CATALOG.json')['operations'];am={x['operation_id']:x for x in read(R/'UX_ACTIONS.csv')};preview=json.loads(blob(PRIOR,str(O/'API_PREVIEW.json')));pm={x['operation_id']:x for x in preview['actions']}
# Recursive local action-schema refs: missing private targets remain explicit, never substituted.
visited=set();unresolved=[]
def refs(file,node):
 if isinstance(node,dict):
  if '$ref' in node:
   ref=node['$ref'];key=(file,ref)
   if key not in visited:
    visited.add(key)
    if ':' in ref.split('#')[0]:unresolved.append({'from':file,'ref':ref,'reason':'NONLOCAL_REF_NOT_RESOLVED_BY_THIS_CHECK'})
    else:
     try:p,v=definition(posixpath.basename(file)+ref if ref.startswith('#') else (ref if '#' in ref else ref+'#'),relative=posixpath.dirname(file));refs(p,v)
     except (subprocess.CalledProcessError,KeyError) as ex:unresolved.append({'from':file,'ref':ref,'reason':'MISSING_FILE_OR_DEFINITION'})
  for x in node.values():refs(file,x)
 elif isinstance(node,list):
  for x in node:refs(file,x)
rows=[];bindings=[]
for o in ops:
 id=o['id'];old=am.get(id,am['CR-10.diagnostics.read.v1']);row=dict(old);row.update(action_id='UX.'+id,operation_id=id)
 if id not in am:row['screen_id']='ONBOARD' if 'export.' in id else 'OP_CASE_NATIVE'
 lane=o.get('transport',{}).get('lane')
 if lane=='OP_CASE':row['screen_id']='OP_CASE_NATIVE';row['ui_entry']='NATIVE_OP_CASE_PRIVATE_SESSION';row['ui_current_action_rule']='Common OP_CASE interface only; target tenant is a selector, current OpSession/assigned case supplies actor. Private S4 definitions/readback pending.'
 for kind,col in [('request','request_fields'),('result','result_fields'),('error',None)]:
  file,v=definition(o[kind+'_schema']);refs(file,v)
  if col:row[col]=json.dumps(v,separators=(',',':'))
  row[kind+'_schema']='https://github.com/Burn2288/Genezis-Platform/blob/'+SHA+'/docs/d2/v2/'+o[kind+'_schema']
 row.update(authority=o['capability']+'; '+o['assurance'],concurrency=o.get('transaction',old['concurrency']),visible_success=o.get('semantics',old['visible_success']),errors='|'.join(o.get('errors',old['errors'].split('|'))),status='SOURCE_DEFINED_'+SHA[:7])
 if id in pm:
  p=dict(pm[id])
  if id=='CR-02.session.read.v1':p['screen_input']='Read exact subject_id/audience_bot_id/expires_at/capability_version/version only; private activity/idle fields are not returned';p['status_read']='Same own-session read or fresh verified login as allowed; polling never resets idle'
  row['ui_current_action_rule']=p['actor_rights']+'; '+p['screen_input']+'; '+p['status_read']
  same={k:definition(o[k+'_schema'])[1]==p[k] for k in ['request','result','error']}
  bindings.append(dict(operation_id=id,source=SHA,request_ref=o['request_schema'],result_ref=o['result_schema'],error_ref=o['error_schema'],unchanged_from_exact_wip_target=same,actor_rights=p['actor_rights'],screen_input=p['screen_input'],status_read=p['status_read'],status='BOUND_TO_ACTUAL_COMMON_SOURCE_NOT_RUNTIME_ACCEPTANCE'))
 if id=='CR-13.export.download.issue.v1':row['ui_entry']='EXPLICIT_DOWNLOAD_INTENT';row['waiting']='ISSUED receipt only; separate protected POST consumes gate';row['unknown']='Lost stream never auto-redeems; explicit new issue after current auth';row['cancel']='Leaving screen does not undo redemption or already delivered bytes'
 if id in ['CR-14.assurance.jit.read.v1','CR-10.op.case.diagnostics.read.v1']:
  row['status']='COMMON_WRAPPER_PRIVATE_S4_DEFINITIONS_PENDING';row['waiting']='Read-only current OP case projection; missing private source is a documentary blocker, no fabricated status';row['unknown']='Reauthorize same bounded read, no mutation replay or proof consumption';row['cancel']='Leave read screen; no state transition or grant revocation'
 rows.append(row)
write(R/'UX_ACTIONS.csv',rows)
screens=read(R/'SCREEN_CATALOG.csv')
if not any(x['screen_id']=='OP_CASE_NATIVE' for x in screens):
 x=dict(next(x for x in screens if x['screen_id']=='OP_NATIVE'));x.update(screen_id='OP_CASE_NATIVE',visible_to='Current separate OP identity assigned exact MOD07 case',title='Native tenant-case JIT status and diagnostics',input_fields='Exact common OP_CASE request; private OpSession, target-only scope',read_projection='Bounded redacted current JitGrant status or exact authorized diagnostics; full S4 private definitions pending',states='REQUESTED|ACTIVE|REJECTED|CLOSED|REVOKED|EXPIRED');screens.append(x)
for x in screens:
 x['operations']=';'.join(y['operation_id'] for y in rows if y['screen_id']==x['screen_id'] and y['ui_entry']!='INTERNAL_ONLY')
 if x['screen_id']=='OP_CASE_NATIVE':x['status']='COMMON_INTERFACE_BOUND_PRIVATE_S4_PENDING'
 elif x['screen_id']!='COLD_NATIVE':x['status']='SOURCE_DEFINED_'+SHA[:7]
write(R/'SCREEN_CATALOG.csv',screens)
# Inputs substantiate semantic readback as well as exact DTO extraction.
for name in ['ALL105_SOURCE_RECONCILIATION.md','INTERNAL_PROTOCOLS.json','SEMANTIC_SOURCE_CORRECTIONS.md','RESOURCE_ADMISSION.md','SEMANTIC_STORAGE.sql.md','OP_INTEGRATION.md','evidence/streams/stream-3/resume-01/CHECKPOINT.md']:
 blob(SHA,'docs/d2/v2/'+name)
notes={}
def note(ids,status,text):
 for id in ids.split():notes['FC-'+id]=(status,text)
note('ENTRY-HOME','BOUND_ACTUAL_COMMON_SOURCE','home.read.result.rules supplies authorized current published rules body before submission; locale/fallback derives current presentation preference. No preseed submission. Hidden context safe denial.')
note('FORM-CONFIG','BOUND_ACTUAL_COMMON_SOURCE','form.draft.save/publish optional rules_i18n and choice.label_i18n {ru,en?}; ru equals scalar fallback, missing en explicitly ru. Editor2..12 is supported subset of cap50, KNOWN/OTHER/UNKNOWN stable IDs. preview/read frozen FormVersion; no object stringification.')
note('FORM-RESUME','BOUND_ACTUAL_COMMON_SOURCE','INT-ONB-SOURCE-SUBMIT-v1 maps input.answer to StoredSubmissionAnswers.source with rules_accepted and exact episode self_report in one admitted transaction. Frozen choice/rules validate; no universal missing producer.')
note('ATTR-CAPTURE','BOUND_ACTUAL_COMMON_SOURCE','AttributionTouch created by actual initial/reentry admission UOW, unique membership/entry_generation; input.answer updates only validated self_report. acceptedAt=immutable created_at and evidenceId=id, order(created_at,id); provider observed_at separate. Current verified config mapping pins campaign_id/revision, never reinterprets old touches.')
note('ATTR-REENTRY','BOUND_ACTUAL_COMMON_SOURCE','Real prior LEFT/ABSENT plus current PRESENT creates new generation; ordinary app open/resume/UNKNOWN does not. IF_RULES_CHANGED unchanged valid prior consent creates new SUBMITTED receipt with reused_from_submission_id and distinct touch; REUSED_FORM result not fresh answer or automatic main grant.')
note('ATTR-METRIC','BOUND_ACTUAL_COMMON_SOURCE','analytics.read population FIRST_ADMISSION_ATTEMPT_COHORT; from<to<=as_of, default fixed DB cut, same population starts in window/completed by cut. A-before-window submission excluded; B-in-window unfinished denominator. Current privacy/head vector fences cursor, suppression no exact counts/groups/cursor; coverage_start/coverage_complete bound known population.')
note('ACCESS-QUEUE','BOUND_ACTUAL_COMMON_SOURCE','access.list item.allowed_actions is current own/reviewer PDP preflight, not role label. Command repeats authority/proof/CAS, VERSION_CONFLICT re-read; no menu grants.')
note('SPACE-STARTER','BOUND_ACTUAL_COMMON_SOURCE','resource.read tagged OWNER_CANDIDATES with exact tenant-wide config/binding.read lists authorized hidden same-Community names/types/eligibility. AdmissionSpaceGrant RECORDED GRANTED/DENIED, nullable grant on skip, safe reason and unique submission/resource; own home.onboarding.initial_space_results current read with hidden resource redaction. Immutable policy alone is not catalog.')
note('SPACE-INTEREST','BOUND_ACTUAL_COMMON_SOURCE','CommunityPreferences virtual missing revision1; interests.update expected1 locks Community/subject and inserts stored2 under unique key, unlike presentation stored1. Concurrent different key conflicts; same key no duplicate increment. Read/restart exact values, no grant.')
note('SUPPORT-REPLY','BOUND_ACTUAL_COMMON_SOURCE','ticket.reply explicit visibility PUBLIC/STAFF_ONLY, legacy omitted PUBLIC. STAFF_ONLY requires current reply+scoped resolve authority through protected staff grant, list_messages repeats same filter. Create/reopen PUBLIC. OPEN/ASSIGNED/IN_REVIEW/RESOLVED retains state; CLOSED refuses. Fresh UI sends explicit selected variant, no author-role inference.')
note('PROFILE-CREATE','BOUND_ACTUAL_COMMON_SOURCE','Exact InternalIdentity owner row lock before absence plus partial unique owner where state<>DELETED; DELETION_PENDING blocks duplicate. Current opt-in/same-key readback; concurrent absent create cannot both succeed.')
note('AUTH-SESSION','BOUND_COMMON_SOURCE_PRIVATE_SECURITY_READBACK_PENDING','Actual Session last_activity_at/hard expiry and SessionRefreshUse generation/hash/version ledger now selected. BUSINESS normal admission only activity; polling/refresh no touch. Single-flight refresh and safe lost-response status, no secret reemission; changed-key old-cookie reuse revokes lineage. Limited idle own-factor reauth versus hard-expiry provider login exact. S4 private codec/bootstrap/restore final readback remains pending, no claim those private definitions complete.')
note('HANDLE-AVAILABILITY','BOUND_ACTUAL_COMMON_SOURCE','Actual raw wire allows bounded edge ASCII whitespace before server trim/lowercase canonical3..24; internal whitespace/Unicode reject. Do not impose former raw pattern. OWN_STATUS/REVIEW_QUEUE tagged availability branch takes view/page, returns reservation_id/normalized_handle/generation/version/state/eligible_at/review_state; generic public availability stays neutral.')
note('HANDLE-CLAIM HANDLE-RELEASE','BOUND_ACTUAL_COMMON_SOURCE','Actual current claim/release returns own locator/generation/version/state/cooldown fields as schema; OWN_STATUS supports restart. Old d8 DTO restriction is historical, not current. No countdown from guessed eligible_at or secret ownership disclosure.')
note('HANDLE-REISSUE','BOUND_COMMON_SOURCE_PRIVATE_SECURITY_READBACK_PENDING','REVIEW_QUEUE actual locator supports exact foreign cooled reservation target under own GLOBAL_OWNER reviewer identity. Current TrustedReviewerRegistry Approver/HANDLE_REISSUE plus current platform factor, independent proof, former-owner and later claimant inequality; no OP roster/tenant ownership alone. Current ConfigApply source is named; full private enrollment/config security readback pending, real reviewer identities future launch values.')
note('DATA-EXPORT','BOUND_ACTUAL_COMMON_SOURCE','READY Job actual artifact/digest/version/fixed24h, failure FAILED. export.read pure current status/download_available; explicit download.issue returns own receipt ID/expiry/redeem_path. CSRF same-origin POST /v2/exports/download validates same session/job/version/hash/privacy then consumes gate before stream. <=64MiB/<=1MiB chunks, no raw URL/GET/Range; lost stream explicit new issue only. Artifact purge scan60s, receipt<=300s, redacted90d+refs, encrypted backup30d separate.')
note('MOD-RULE MOD-ANTI-SPAM','BOUND_ACTUAL_COMMON_SOURCE','priority0..1000 remains deterministic. settings.read/update DETECTOR_EXCEPTIONS is exact producer, not RuleSpec draft: SUBJECT scoped visible identity, ROLE exact current PDP capability predicate, DOMAIN canonical lowercase IDNA. Strong config+rule.publish/CAS/proof/approval; no capability grant/sanction lift, revoked role ceases exception.')
note('MOD-SIGNALS','BOUND_ACTUAL_COMMON_SOURCE','Authenticated MOD03 Telegram ingress exact message.from.is_bot -> telegram-bot-observation -> immutable source-event ModerationFact TELEGRAM_BOT_FLAG -> subject.isBot. Missing from/flag/unresolved identity UNKNOWN; FALSE not proof human. diagnostics.read MODERATION_FACT/event_id independently authorized safe TRUE/FALSE/UNKNOWN, no raw provider IDs or message.')
note('RULE-ATOMIC-PLAN','BOUND_ACTUAL_COMMON_SOURCE','NO_MATCH/STOPPED completed_event_id is LOCAL_AUDIT_COMPLETION alias exact same-TX AuditEvent.id=audit_event_id; zero domain event/outbox. MATCH uses actual budgeted EventRecord. No causal reset or inference of emission from field name.')
note('BYOB-BIND BYOB-RESOURCE BYOB-CUSTODY BYOB-TRANSFER CORE-ARCH','BOUND_RESOURCE_COMMON_BOOTSTRAP_PRIVATE_PENDING','Resource register/control/read same-tenant exact common admission preserved; independent verified Telegram bootstrap ProviderBinding source now frozen RS256 signed profile.id/nonce and common bootstrap_receipt, but full VerifiedTelegramBootstrapReceipt/private store+single consumption UOW S4 definitions pending. No seed, clientUID, token/getMe identity inference. Preserve selected custody and separate transfers; not end-to-end first-resource completion yet.')
note('OP-JIT OPS-LAUNCH-GATES SUPPORT-HOURS DATA-RESTORE','BOUND_COMMON_OP_CASE_PRIVATE_PENDING','Existing deployment OP_AUTH and cold walkthrough preserved. Common six OP_CASE operations now separated; status actual assigned case does not require ACTIVE JIT, diagnostics additionally exact active product grant/independent approval/resource-operation/privacy. New common wrappers reference missing full S4 op-case-reader definitions. Bootstrap/cold genesis/private session restore also pending exact final security readback; real operator/staff/provider launch values remain unfilled.')
ledger=read(E/'PERSONAL_105_GAP_DISPOSITIONS.csv')
for x in ledger:
 st,tx=notes.get(x['feature_id'],('PRESERVED_EXISTING_DOCUMENTARY_DISPOSITION',x['current_binding_or_required_dependency']))
 x['resume_disposition']=st;x['actual_source']=SHA;x['actual_source_readback']=tx;x['remaining_readback']='Affected S4 private accepted definitions/source; then targeted final readback' if 'PENDING' in st else 'No new product producer claimed missing at this common source; source/fixture qualification and final chief acceptance remain separate'
write(E/'PERSONAL_105_GAP_DISPOSITIONS.csv',ledger)
# Preserve unaffected journeys byte-for-byte in content; affected rows receive exact current binding/status only.
journeys=read(E/'JOURNEY_REVIEW_105.csv');byid={x['operation_id']:x for x in rows}
extra={'FC-ENTRY-HOME':['CR-03.home.read.v1'],'FC-FORM-CONFIG':['CR-04.form.draft.save.v1','CR-04.form.preview.v1','CR-04.form.publish.v1'],'FC-ATTR-METRIC':['CR-05.analytics.read.v1'],'FC-SPACE-STARTER':['CR-01.resource.read.v1','CR-03.home.read.v1'],'FC-HANDLE-REISSUE':['CR-16.handle.availability.v1'],'FC-DATA-EXPORT':['CR-13.export.download.issue.v1','CR-13.export.read.v1'],'FC-OP-JIT':['CR-14.assurance.jit.read.v1','CR-10.op.case.diagnostics.read.v1']}
for x in journeys:
 if x['feature_id'] not in notes:continue
 ids=list(dict.fromkeys([s.strip() for s in x['operation_ids'].split(';') if s.strip()]+extra.get(x['feature_id'],[])));x['operation_ids']=';'.join(ids)
 x['ux_authority_by_operation']=' | '.join(id+'='+byid[id]['authority'] for id in ids if id in byid)
 x['review_status'],x['gap']=notes[x['feature_id']];x['current_schema_source']=SHA;x['operation_resolution']='Actual common catalog IDs resolved; private refs bounded separately';x['exact_definition_review']='Exact actual action targets and recursive refs read; missing S4 targets recorded, no inferred private definition or runtime acceptance'
write(E/'JOURNEY_REVIEW_105.csv',journeys)
(O/'API_BINDINGS_CURRENT.json').write_text(json.dumps(dict(source_sha=SHA,status='ACTUAL_COMMON_BINDING_PRIVATE_S4_PENDING',bindings=bindings,unresolved_schema_refs=unresolved,runtime='NONE',independent_acceptance='NOT_ASSIGNED'),ensure_ascii=False,indent=2)+'\n')
inputs['working:'+str(O/'current_prose.py')]=hashlib.sha256((O/'current_prose.py').read_bytes()).hexdigest()
inputs['working:'+str(Path(__file__))]=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
(O/'CURRENT_INPUTS.json').write_text(json.dumps(dict(source_sha=SHA,prior_delivery_sha=PRIOR,inputs=inputs,dependencies={'python':'stdlib','scope':'Exact schema target extraction, recursive reference closure, source equality and individual documentary disposition; no product execution'}),indent=2)+'\n')
print('operations',len(rows),'bindings',len(bindings),'all20 targets unchanged',all(all(x['unchanged_from_exact_wip_target'].values()) for x in bindings),'unresolved refs',len(unresolved),'dispositions',len(ledger),'journeys',len(journeys))
for x in unresolved:print(x)
