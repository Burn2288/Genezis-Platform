"""Exact additional accepted DTO branches, using the reviewed synthetic value helper."""
from pathlib import Path
import json,copy
R=Path('docs/d2/v2');F=R/'evidence/streams/stream-3';helper=F/'resume-01/build_security_fixtures.py';namespace={};exec(helper.read_text().split('records=[];vectors=[]')[0],namespace);gen=namespace['gen'];rows=[]
cat=json.loads((R/'COMMAND_CATALOG.json').read_text());ops={o['id']:o for o in cat['operations']}
def add(cid,phase,value,label):rows.append({'operation_id':cid,'case':label,'type':phase,'value':value,'expected_schema_valid':True,'runtime':'NOT_RUN'})
for cid,phase,indexes in [('CR-01.settings.update.v1','request',[2]),('CR-01.settings.update.v1','result',[1]),('CR-01.settings.read.v1','request',[2]),('CR-01.settings.read.v1','result',[2]),('CR-01.resource.read.v1','request',[2]),('CR-01.resource.read.v1','result',[1]),('CR-03.home.read.v1','result',[0,1]),('CR-04.onboarding.start.v1','result',[1]),('CR-16.handle.availability.v1','request',[1]),('CR-16.handle.availability.v1','result',[1])]:
 o=ops[cid];ref=o[phase+'_schema'];file=ref.partition('#')[0];value=gen(ref);prop='input'if phase=='request'else'result'
 for index in indexes:
  v=copy.deepcopy(value);v[prop]=gen(file+'#/$defs/'+phase+'/properties/'+prop+'/oneOf/'+str(index))
  if cid=='CR-01.settings.update.v1'and phase=='request':v[prop]['exceptions']=[{'kind':'SUBJECT','subject_id':'subject1'},{'kind':'ROLE','required_capability':'request.decide'},{'kind':'DOMAIN','domain':'example.invalid'}]
  if cid=='CR-03.home.read.v1':
   v[prop]['permitted_actions']=[]
   if index==0:
    v[prop]['publication_state']='PUBLISHED';v[prop]['rules']=gen(file+'#/$defs/result/properties/result/oneOf/0/properties/rules')
  if cid=='CR-04.onboarding.start.v1':v[prop].update(submission_id='reused-submission2',entry_generation=2,reused_from_submission_id='original-submission1')
  add(cid,phase,v,'exact optional/tagged branch '+str(index))
for visibility in ['PUBLIC','STAFF_ONLY']:
 cid='CR-11.ticket.reply.v1';v=gen(ops[cid]['request_schema']);v['input']['visibility']=visibility;add(cid,'request',v,'explicit visibility '+visibility)
# Fresh read metadata is shown in full; historical optional receipts are retained in original corpus.
for cid,fields in [('CR-05.analytics.read.v1',['population','snapshot_watermark','source_groups','next_cursor','coverage_complete','read_at']),('CR-13.export.read.v1',['version','artifact_expires_at','failure_code','download_available']),('CR-04.form.preview.v1',['rules_i18n','locale','locale_fallback']),('CR-04.form.read.v1',['locale','locale_fallback'])]:
 ref=ops[cid]['result_schema'];file=ref.partition('#')[0];v=gen(ref)
 for field in fields:v['result'][field]=gen(file+'#/$defs/result/properties/result/properties/'+field)
 if cid=='CR-05.analytics.read.v1':v['result'].update(eligible_count=10,answered_count=5,unknown_count=5,suppressed=False,coverage_complete=True)
 add(cid,'result',v,'fresh source/read metadata explicitly present')
# Complete denied admission receipt has RECORDED state and no AccessGrant/Operation.
full=json.loads((F/'FULL_STATE_RECORD_VALIDATION.json').read_text());v=copy.deepcopy(next(x['fixture']for x in full['entity_cases']if x['entity']=='admission_space_grant'));v.update(state='RECORDED',outcome_code='DENIED',access_grant_id=None);v['denial_reason']=gen('schemas/admission_space_grant.entity.schema.json#/properties/denial_reason/anyOf/0');rows.append({'case_id':'denied initial-space outcome complete record','schema':'schemas/admission_space_grant.entity.schema.json','value':v,'expected_schema_valid':True,'runtime':'NOT_RUN'})
(F/'R1_REMAINING_BRANCH_VECTORS.json').write_text(json.dumps({'source':'Current actual accepted product branches, S4 exact673a987 joins separate SECURITY vectors','boundary':'Documentary full shapes only; actual capabilities/producers/atomic/read relations constrained separately by protocols and finite source models','vectors':rows,'runtime':'NOT_RUN'},ensure_ascii=False,indent=2)+'\n');print('remaining branch witnesses',len(rows))
