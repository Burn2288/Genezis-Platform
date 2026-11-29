"""Documentary preview only; no contract promotion or product execution."""
import csv,hashlib,json,subprocess
from pathlib import Path
ROOT=Path('docs/d2/v2'); OUT=ROOT/'evidence/streams/stream-2/resume'
BASE='7000614147ee37b1b3ea297880a5f8a4b232acf3'; WIP='e0777cfa792a884062cfe9397a687d69dad029dd'
inputs={}
def get(sha,path):
 b=subprocess.check_output(['git','show',sha+':'+path]);inputs[sha+':'+path]=hashlib.sha256(b).hexdigest();return b
for path in ['docs/d2/v2/evidence/streams/stream-2/PERSONAL_105_GAP_DISPOSITIONS.csv','docs/d2/v2/evidence/streams/stream-2/JOURNEY_REVIEW_105.csv','docs/d2/v2/schemas/CR-06.migration.plan.v1.schema.json','docs/d2/v2/schemas/CR-06.migration.start.v1.schema.json','docs/d2/v2/schemas/CR-06.migration.read.v1.schema.json']:
 get(BASE,path)
catalog=json.loads(get(WIP,'docs/d2/v2/COMMAND_CATALOG.json'))
def load(ref):
 p,ptr=ref.split('#');v=json.loads(get(WIP,'docs/d2/v2/'+p))
 for part in ptr.strip('/').split('/'):v=v[part.replace('~1','/').replace('~0','~')]
 return v
selected={
'CR-03.home.read.v1':('HOME','Current community/session visibility; personal projection only current owner','Read pre-start rules and own initial-space outcomes; no submission selector required','Same home.read; no receipt manufactured before reducer'),
'CR-04.form.draft.save.v1':('ONBOARD','Current owner/admin form authority and exact CAS/strong proof','Editor2..12 subset, stable IDs, scalar ru fallback plus rules_i18n/label_i18n','form.preview/form.read frozen version; publish separate'),
'CR-04.form.publish.v1':('ONBOARD','Current authorized publisher, fresh intent/proof and draft CAS','Explicit ru/en preview and confirmation; no silent translation loss','form.read exact published form and frozen snapshot'),
'CR-04.form.read.v1':('ONBOARD','Own submission/current owner view under exact scope','Frozen form/locale/fallback, no current-config reinterpretation','Same read with current visibility'),
'CR-04.onboarding.start.v1':('ONBOARD','Current verified scoped identity and real entry-generation guard','INITIAL or confirmed reentry; REUSED_FORM is new admission receipt, no claimed new consent','home.read and own submission resume; no automatic membership/grant'),
'CR-05.source.submit.v1':('ONBOARD','Own current IN_PROGRESS frozen submission/version','Nested input.answer -> source answer/self_report; evidence independent','source.read/home.read exact current receipt'),
'CR-05.analytics.read.v1':('ONBOARD','Scoped analytics capability/privacy barrier','FIRST_ADMISSION_ATTEMPT_COHORT, from/to/as_of, own snapshot cursor; suppressed values are not zero facts','Same frozen cursor/as_of; invalidate on privacy barrier'),
'CR-06.access.list.v1':('REQUESTS','Own/reviewer current PDP within tenant/resource','Per-row allowed_actions advisory; mutation independently reauthorizes','access.list after conflict; do not infer permission from role'),
'CR-01.resource.read.v1':('SETUP','OWNER_CANDIDATES requires exact tenant-wide config authority plus binding.read','Tagged owner candidate list distinct from own attempt lookup','Same tagged branch with current authority; member spaces.list is separate'),
'CR-11.ticket.reply.v1':('SUPPORT','PUBLIC own/staff reply; STAFF_ONLY adds current scoped ticket.resolve','Fresh editor sends explicit visibility; no private message from author role alone','ticket.read/list_messages current filtering; RESOLVED remains RESOLVED'),
'CR-15.profile.create.v1':('PROFILE','Authenticated InternalIdentity owner, explicit opt-in','Identity lock+absence/active unique owner; pending deletion blocks create','profile.read and same-key recovery; no duplicate profile'),
'CR-02.session.read.v1':('HOME','Own current session; no OP inheritance','Read activity/idle/hard expiry; polling does not reset idle','Same read; business-admission activity only'),
'CR-02.session.refresh.v1':('HOME','Own exact current refresh credential; restricted idle step-up if eligible','Single-flight refresh; generation rotation; lost-response retry never promises secret re-emission','session.read or fresh verified login; old-cookie changed-key reuse revokes lineage'),
'CR-16.handle.availability.v1':('PROFILE','Public generic availability versus authorized OWN_STATUS/REVIEW_QUEUE branches','Use actual discriminant; queue requires independent configured reviewer+factor','Own status or scoped reviewer queue, no guessed reservation ID'),
'CR-16.handle.claim.v1':('PROFILE','Current own handle authority/CAS/generation','Candidate raw bounded ASCII edge whitespace then server trim/canonical; internal whitespace/Unicode invalid','OWN_STATUS current own reservation, no old-link redirect'),
'CR-16.handle.release.v1':('PROFILE','Current own reservation/generation/version','Release shows actual locator/cooldown fields only from candidate DTO','OWN_STATUS; elapsed cooldown alone is insufficient for reissue'),
'CR-16.handle.reissue.review.v1':('PROFILE','Exact HANDLE_REISSUE TrustedReviewerRegistry identity/current factor/proof; never former owner','Queue supplies reservation locator/version/generation; APPROVE only review','Own authorized review queue/status; later claimant differs from reviewer'),
'CR-13.export.request.v1':('ONBOARD','Current scoped own/authorized export capability and privacy barrier','Request actual job; no artifact link before READY','export.read job locator; FAILED is actual terminal outcome'),
'CR-13.export.read.v1':('ONBOARD','Current same-owner/scope/session privacy checks','Pure read; show expiry/failure/download_available; no receipt creation by polling','Same job read; explicit download.issue next'),
'CR-13.export.download.issue.v1':('ONBOARD','Current own READY Job and exact version/session/policy','Explicit issue receipt, then protected CSRF same-origin POST; no public URL/GET','export.read; lost stream requires explicit new issue/current auth, never auto-redeem'),
}
rows=[]
for o in catalog['operations']:
 if o['id'] not in selected:continue
 screen,actor,flow,readback=selected[o['id']]
 rows.append(dict(operation_id=o['id'],screen=screen,actor_rights=actor,screen_input=flow,status_read=readback,request_ref=o['request_schema'],result_ref=o['result_schema'],error_ref=o['error_schema'],request=load(o['request_schema']),result=load(o['result_schema']),error=load(o['error_schema']),capability=o['capability'],assurance=o['assurance'],transport=o.get('transport'),status='PROVISIONAL_WIP_NOT_ACCEPTED'))
for name in ['ALL105_SOURCE_RECONCILIATION.md','SOURCE_INPUT_STORAGE.md','INTERNAL_PROTOCOLS.json','schemas/common.schema.json','schemas/export-download-transport.schema.json','schemas/session-activity.schema.json','schemas/session-cookie-private.schema.json']:
 get(WIP,'docs/d2/v2/'+name)
path=ROOT/'evidence/streams/stream-2/PERSONAL_105_GAP_DISPOSITIONS.csv'
rs=list(csv.DictReader(path.open()));old=list(rs[0]);assert len(rs)==59
bindings={
'ENTRY-HOME':['CR-03.home.read.v1'],'FORM-CONFIG':['CR-04.form.draft.save.v1','CR-04.form.publish.v1','CR-04.form.read.v1'],
'FORM-RESUME':['CR-05.source.submit.v1'],'ATTR-CAPTURE':['CR-05.source.submit.v1','CR-04.onboarding.start.v1'],'ATTR-REENTRY':['CR-04.onboarding.start.v1'],'ATTR-METRIC':['CR-05.analytics.read.v1'],
'ACCESS-QUEUE':['CR-06.access.list.v1'],'SPACE-STARTER':['CR-01.resource.read.v1','CR-03.home.read.v1'],'SPACE-INTEREST':['CR-03.interests.update.v1'],
'SUPPORT-REPLY':['CR-11.ticket.reply.v1'],'PROFILE-CREATE':['CR-15.profile.create.v1'],'AUTH-SESSION':['CR-02.session.read.v1','CR-02.session.refresh.v1'],
'HANDLE-AVAILABILITY':['CR-16.handle.availability.v1'],'HANDLE-CLAIM':['CR-16.handle.claim.v1','CR-16.handle.availability.v1'],'HANDLE-RELEASE':['CR-16.handle.release.v1','CR-16.handle.availability.v1'],'HANDLE-REISSUE':['CR-16.handle.reissue.review.v1','CR-16.handle.availability.v1'],'DATA-EXPORT':['CR-13.export.request.v1','CR-13.export.read.v1','CR-13.export.download.issue.v1'],
'MOD-RULE':['CR-01.settings.read.v1','CR-01.settings.update.v1'],'MOD-ANTI-SPAM':['CR-01.settings.read.v1','CR-01.settings.update.v1'],'MOD-SIGNALS':['CR-10.diagnostics.read.v1'],
'RULE-ATOMIC-PLAN':['IP-evaluation-commit.write.v1'],
}
for x in rs:
 x['resume_registry']='DOC-P05; upstream DOC-P01/P02/P03/P04 as applicable';key=x['feature_id'][3:];ids=bindings.get(key,[])
 x['resume_disposition']='PROVISIONAL_CANDIDATE_REQUIRES_ACCEPTED_SOURCE_READBACK' if ids else 'PRESERVE_PRIOR_DISPOSITION_NOT_REOPENED'
 x['preview_source']=WIP if ids else ''
 x['preview_binding']=';'.join(ids)
 x['closure_requirement']='S3/S4 accepted exact source SHA, integrated catalog/schemas/procedures/storage/fixtures and targeted S5 readback; WIP prose alone is insufficient' if ids else 'Existing bounded source evidence retained; future real launch inputs remain unfilled where stated'
with path.open('w') as f:w=csv.DictWriter(f,fieldnames=list(rs[0]),lineterminator='\n');w.writeheader();w.writerows(rs)
(OUT/'API_PREVIEW.json').write_text(json.dumps(dict(status='PARTIAL_PREVIEW_INPUT_REQUIRED',registry='DOC-P05',chief_base=BASE,provisional_source=WIP,actions=rows,implementation_levels='NONE',independent_acceptance='NOT_ASSIGNED'),ensure_ascii=False,indent=2)+'\n')
# Record all executable/source inputs, without self-referential result hashes.
inputs['working:'+str(Path(__file__))]=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
(OUT/'INPUTS.json').write_text(json.dumps(dict(base=BASE,wip=WIP,inputs=inputs,dependencies={'python':'stdlib only; schema pointer extraction is not semantic/instance validation'},unchanged_acceptance_scope={'journeys':105,'gap_items':59,'criteria':315,'initial_routes':15,'later_traces':19},runtime='NONE'),indent=2)+'\n')
print('preview actions',len(rows),'preserved gap rows',len(rs))
