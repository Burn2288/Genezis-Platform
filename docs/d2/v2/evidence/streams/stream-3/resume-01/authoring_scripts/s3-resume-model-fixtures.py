from pathlib import Path
import json,copy
O=Path('docs/d2/v2/evidence/streams/stream-3/resume-01');cases=[]
def add(model,name,inputs,expected,source):cases.append({'model':model,'case':name,'input':copy.deepcopy(inputs),'expected':copy.deepcopy(expected),'normative_source':source})
s={'now':500,'access_expiry':900,'hard_expiry':28800,'last_activity':100,'idle':900,'epochs_current':True,'activity':'BUSINESS','version':3}
add('session','business activity changes only DB activity',s,{'allowed':True,'last_activity':500,'version':3,'hard_expiry':28800},'INTERNAL_PROTOCOLS.session_activity_port')
for kind in ['AUTH','STATUS_POLL','REFRESH','LIMITED_REAUTH']:
 t=dict(s,activity=kind);add('session',kind+' does not refresh idle',t,{'allowed':True,'last_activity':100,'version':3,'hard_expiry':28800},'INTERNAL_PROTOCOLS.session_activity_port')
for name,patch in [('idle expired',{'now':1000,'access_expiry':1800}),('hard expired',{'now':28800,'access_expiry':30000,'idle':86400}),('access boundary',{'now':900}),('revoked epoch',{'epochs_current':False})]:
 t=dict(s,**patch);add('session',name,t,{'allowed':False,'last_activity':100,'version':3,'hard_expiry':28800},'Session current private epoch/access/idle/hard guards')
refresh={'now':500,'hard_expiry':28800,'generation':1,'version':3,'epochs_current':True,'hash_current':True,'spent':False,'same_key':False,'idle_expired':False,'actual_fido_proof':False}
add('refresh','rotate exact old generation once',refresh,{'outcome':'ROTATED','generation':2,'version':4,'hard_expiry':28800,'spent_generation':1},'IP-session-refresh-use.write.v1 + IP-session.write.v1')
for same,outcome in [(True,'SAFE_STATUS_NO_SECRET'),(False,'REVOKED_LINEAGE')]:
 add('refresh','spent cookie '+str(same),dict(refresh,spent=True,hash_current=False,same_key=same),{'outcome':outcome,'hard_expiry':28800},'INTERNAL_PROTOCOLS.session_cookie_codec; same key never re-emits secrets')
for proof,outcome in [(False,'STEP_UP_REQUIRED'),(True,'ROTATED')]:
 exp={'outcome':outcome,'hard_expiry':28800}
 if proof:exp.update(generation=2,version=4,spent_generation=1)
 add('refresh','idle proof '+str(proof),dict(refresh,idle_expired=True,actual_fido_proof=proof),exp,'INTERNAL_PROTOCOLS.limited_session_reauth; actual existing own factor required')
add('refresh','hard expiry denies even proof',dict(refresh,now=28800,actual_fido_proof=True),{'outcome':'FRESH_PROVIDER_LOGIN_REQUIRED','hard_expiry':28800},'Original hard bound is never extended')
for raw,expected in [('  Alice\t','alice'),('ALICE','alice'),('Al ice',None),('Аlice',None),('ab',None),('a'*25,None),('Alice'+chr(11),None)]:add('handle','canonical boundary '+repr(raw),{'raw':raw},expected,'CR-16.handle.claim.v1 trim ASCII space/tab/CR/LF then strict canonical3..24')
review={'reviewer':'reviewer1','former':'former1','claimant':'claimant1','registry_current':True,'purpose_exact':True,'active_factor':True,'fresh_proof':True,'generation_current':True,'cooldown_elapsed':True}
add('handle_review','independent current review',review,True,'INTERNAL_PROTOCOLS.handle_review_authority; current trusted registry not OP inheritance')
for key in ['registry_current','purpose_exact','active_factor','fresh_proof','generation_current','cooldown_elapsed']:add('handle_review','deny '+key,dict(review,**{key:False}),False,'CR-16.handle.reissue.review.v1 exact current gates')
add('handle_review','former owner cannot review',dict(review,reviewer='former1'),False,'reviewed_by_identity_id differs former and subsequent claimant')
add('handle_review','reviewer cannot reclaim',dict(review,claimant='reviewer1'),False,'reviewed_by_identity_id differs subsequent claimant')
reentry={'prior_external':'LEFT','current_verified':'PRESENT','local_state':'LEFT','old_generation':1,'policy':'IF_RULES_CHANGED','same_form_rules':True,'prior_submitted':True,'same_owner':True,'main_admitted':False}
add('reentry','no-form reuse is new receipt not grant',reentry,{'generation':2,'new_submission_state':'SUBMITTED','reused':True,'grant_count':0},'IP-onboarding-submission + AttributionTouch episode + independently authorized initial-space reducer')
for key,val in [('current_verified','UNKNOWN'),('prior_external','UNKNOWN'),('local_state','REVOKED')]:add('reentry','deny '+key,dict(reentry,**{key:val}),{'denied':True},'No inferred external authority or invented generation')
add('reentry','EVERY_REENTRY needs form',dict(reentry,policy='EVERY_REENTRY'),{'generation':2,'new_submission_state':'IN_PROGRESS','reused':False,'grant_count':0},'Current OnboardingSubmission schema vocabulary IN_PROGRESS; no synthetic form completion')
# A before-window completion cannot inflate B in-window denominator.
pop=[{'attempt':1,'completion':12,'visible':True},{'attempt':15,'completion':None,'visible':True}]
add('cohort','outside attempt inside completion',{'from':10,'to':20,'as_of':20,'population':pop},{'eligible':1,'answered':0},'CR-05.analytics.read.v1 same known admission cohort [from,to), completion<=as_of')
pop2=pop+[{'attempt':16,'completion':25,'visible':True}]
for cut,n in [(20,0),(30,1)]:add('cohort','frozen completion cut '+str(cut),{'from':10,'to':20,'as_of':cut,'population':pop2},{'eligible':2,'answered':n},'as_of completion cut and current privacy')
pop2[-1]['visible']=False;add('cohort','current erase wins historical cursor',{'from':10,'to':20,'as_of':30,'population':pop2},{'eligible':1,'answered':0},'No reconstruction of erased answer/history')
cur={'actor_current':True,'session_current':True,'scope_current':True,'privacy_current':True,'head_equal':True,'now':100,'expires':900,'filter_equal':True,'suppressed':False}
add('cursor','same snapshot resumes',cur,'PAGE','analytics_projection_head + private AnalyticsSnapshotCursor')
for key in ['actor_current','session_current','scope_current','privacy_current','head_equal','filter_equal']:add('cursor','reject changed '+key,dict(cur,**{key:False}),'DENIED_NEW_SNAPSHOT','Same head/authority/privacy/scope/filter on every page')
add('cursor','process cursor expiry',dict(cur,now=900),'DENIED_NEW_SNAPSHOT','Transient cursor restart/expiry never trusts client supplied data')
add('cursor','suppressed projection never pages',dict(cur,suppressed=True),'SUPPRESSED_NO_CURSOR','Whole small-cell/residual suppression before paging')
for visibility,cap,closed,expected in [('PUBLIC',False,False,True),('STAFF_ONLY',False,False,False),('STAFF_ONLY',True,False,True),('PUBLIC',True,True,False)]:add('ticket','reply '+visibility+str(cap)+str(closed),{'visibility':visibility,'ticket_resolve':cap,'ticket_closed':closed},expected,'CR-11.ticket.reply.v1 visibility; RESOLVED state preserved, CLOSED denied')
for outcome in ['GRANTED','DENIED']:add('grant','record '+outcome,{'outcome':outcome,'main_admitted':True},{'state':'RECORDED','grant_count':int(outcome=='GRANTED'),'home_receipts':1},'AdmissionSpaceGrant outcome record is not membership confirmation')
add('grant','submission alone no grant/receipt',{'outcome':'GRANTED','main_admitted':False},{'state':None,'grant_count':0,'home_receipts':0},'Main admission is independently current before reducer')
for bot,expected in [(True,'TRUE'),(False,'FALSE'),(None,'UNKNOWN')]:add('bot','trusted bot flag '+str(bot),{'trusted':True,'flag':bot},expected,'telegram-bot-observation schema actual signed/verified normalized message source, no content inference')
add('bot','unverified flag ignored',{'trusted':False,'flag':True},'UNKNOWN','Untrusted client bool cannot become ModerationFact')
for status,events in [('MATCH',1),('NO_MATCH',0),('STOPPED',0)]:add('evaluation','terminal witness '+status,{'status':status,'audit_id':'audit1','domain_event_id':'event1'if events else None},{'domain_events':events,'completed_event_id':'event1'if events else'audit1','audit_id':'audit1'},'IP-evaluation-commit local audit completion alias; no extra domain allocation')
ex={'now':100,'expires':400,'receipt_state':'ISSUED','same_session':True,'epochs_current':True,'job_ready':True,'job_version_equal':True,'hash_equal':True,'scope_current':True,'privacy_current':True,'audit_available':True,'cleanup':False}
add('export','consume before stream once',ex,{'state':'REDEEMED','stream_allowed':True,'bytes_delivered_proved':False},'protected_download_transport; no SQL lock spans file/network')
for key in ['same_session','epochs_current','job_ready','job_version_equal','hash_equal','scope_current','privacy_current','audit_available']:add('export','deny '+key,dict(ex,**{key:False}),{'state':'ISSUED','stream_allowed':False,'bytes_delivered_proved':False},'Bound tuple/current authority/hash/audit before consume')
add('export','expired cleanup without user auth',dict(ex,now=400,same_session=False,cleanup=True),{'state':'EXPIRED','stream_allowed':False,'bytes_delivered_proved':False},'Cleanup is deny-only service authority, not an expired user session')
add('export','redeemed never streams twice',dict(ex,receipt_state='REDEEMED'),{'state':'REDEEMED','stream_allowed':False,'bytes_delivered_proved':False},'Lost stream requires new explicit authorized issue')
(O/'PRODUCT_FINITE_CASES.json').write_text(json.dumps({'scope':'SYNTHETIC_FINITE_GUARD_MODELS_NOT_IMPLEMENTATION_OR_PROVIDER_PROOF','cases':cases,'runtime':'NOT_RUN','achieved_level':'NONE'},ensure_ascii=False,indent=2)+'\n');print('finite documentary cases',len(cases))
