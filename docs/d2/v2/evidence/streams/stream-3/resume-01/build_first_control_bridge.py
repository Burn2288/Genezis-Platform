"""Join new bootstrap tuple to preserved first-resource flow; all actors synthetic."""
from pathlib import Path
import json,copy,hashlib
R=Path('docs/d2/v2');F=R/'evidence/streams/stream-3';O=F/'resume-01';b=json.loads((O/'SECURITY_CROSS_RECORD_FIXTURE.json').read_text())['bootstrap'];first=copy.deepcopy(json.loads((F/'PERSONAL_RESOURCE_ADMISSION_TRACES.json').read_text())['first_resource']);tenant=b['source']['nomination']['prospective_project_id']
def substitute(x):
 if isinstance(x,dict):return {k:substitute(v)for k,v in x.items()}
 if isinstance(x,list):return [substitute(v)for v in x]
 if x=='tenant1':return tenant
 if x=='owner1':return b['identity']['id']
 if isinstance(x,str)and x.startswith('2026-11-29T12:00:'):return x.replace('T12:00:','T12:01:')
 return x
first=substitute(first)
for key in ['T0_attempt','T1_attempt','T1_evidence']:
 row=first[key]
 for field,val in [('actor_id',b['identity']['id']),('provider_binding_id',b['binding']['id']),('provider_binding_version',b['binding']['version']),('actor_provider_id',b['binding']['provider_subject']),('session_id',b['session']['id']),('session_epoch',2)]:
  if field in row:row[field]=val
 if 'provider_bot_id'in row:row['provider_bot_id']='5001'
first['community'].update(created_at='2026-11-29T12:00:15Z',updated_at='2026-11-29T12:00:15Z');first['initial_resource'].update(created_at='2026-11-29T12:00:15Z',updated_at='2026-11-29T12:00:15Z')
first['T1_resource']['created_at']=first['initial_resource']['created_at']
session=copy.deepcopy(b['session']);session.update(version=2,session_epoch=2,scope_kind='TENANT',tenant_id=tenant,global_owner_id=None,purpose='STANDARD',state='ACTIVE',authority_class='PRIVILEGED',last_activity_at='2026-11-29T12:00:40Z',expires_at='2026-11-29T12:15:40Z',updated_at='2026-11-29T12:00:40Z')
full={v['entity']:v['fixture']for v in json.loads((F/'FULL_STATE_RECORD_VALIDATION.json').read_text())['entity_cases']};t=copy.deepcopy(full['tenant']);t.update(id=tenant,state='ACTIVE',owner_subject_id=b['identity']['id'],version=2,created_at='2026-11-29T12:00:15Z',updated_at='2026-11-29T12:00:40Z');grant=copy.deepcopy(full['capability_grant']);grant.update(created_at='2026-11-29T12:00:40Z',updated_at='2026-11-29T12:00:40Z',id='owner-binding-manage1',tenant_id=tenant,subject_id=b['identity']['id'],resource_id=None,action='binding.manage',state='ACTIVE');factor=copy.deepcopy(full['factor_registration']);factor.update(created_at='2026-11-29T12:00:25Z',updated_at='2026-11-29T12:00:25Z',enrolled_at='2026-11-29T12:00:25Z',id='owner-factor1',subject_id=b['identity']['id'],state='ACTIVE')
proofpaths=['evidence/streams/stream-3/R1_AUTH02_VECTORS.json','evidence/streams/stream-3/POSTB_PROOF_SNAPSHOT_VECTORS.json']
bridge={'source':'Actual S4 bootstrap673a987 plus accepted existing first-factor/FIRST_OWNER/resource/custody source; no producer shortcut','boundary':'Synthetic poststates. Promoted Session/Tenant/capability/factor exist ONLY after actual independently reviewed permit/verified enrollment/fresh FIRST_OWNER proof+approval in existing coordinator; not produced by initial nomination or mere context. No live actor/factor/provider provisioned.','bootstrap_binding':b['binding'],'restricted_session':b['session'],'after_accepted_first_owner':{'tenant':t,'session':session,'capability_grant':grant,'factor_registration':factor},'provider_observation':{'provider_bot_id':'5001','selected_chat_id':first['T0_attempt']['selected_chat_id'],'actor_member_user_id':b['binding']['provider_subject'],'actor_rights':['creator'],'bot_rights':['administrator'],'actual_verified_adapter':'MOD03 control verifier after real read-only getMe/getChat/getChatMember; source fields are model observations, NOT_RUN'},'first_resource':first,'preserved_prerequisite_fixtures':[{'path':p,'sha256':hashlib.sha256((R/p).read_bytes()).hexdigest()}for p in proofpaths],'runtime':'NOT_RUN','provider_IO':'NOT_RUN','SQL':'NOT_RUN'}
(O/'FIRST_CONTROL_BOOTSTRAP_BRIDGE.json').write_text(json.dumps(bridge,indent=2)+'\n')
vectors=[]
for entity,value in [('provider_binding',b['binding']),('session',session),('tenant',t),('capability_grant',grant),('factor_registration',factor),('community',first['community']),('resource',first['initial_resource']),('resource_control_attempt',first['T0_attempt']),('resource_control_attempt',first['T1_attempt']),('resource_control_evidence',first['T1_evidence']),('resource',first['T1_resource'])]:vectors.append({'case_id':'actual bootstrap first-control bridge '+entity+str(len(vectors)),'schema':'schemas/'+entity+'.entity.schema.json','value':value,'expected_schema_valid':True,'runtime':'NOT_RUN'})
(F/'R1_FIRST_CONTROL_BRIDGE_VECTORS.json').write_text(json.dumps({'source':'FIRST_CONTROL_BOOTSTRAP_BRIDGE.json','vectors':vectors,'runtime':'NOT_RUN'},indent=2)+'\n');print('first-control actual bootstrap tuple bridge records',len(vectors))
