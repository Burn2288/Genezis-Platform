"""Synthetic negative qualification of the new partial observer, no product bodies."""
import sys;sys.dont_write_bytecode=True
import copy,json
from reporting import require
from dev10_private_snapshot import TABLES
from dev10_partial_observer import observe_private,STAGES

def member_fixture():
 before={t:[]for t in TABLES};a=copy.deepcopy(before)
 a.update(internal_identity=[dict(id='identity',state='ESTABLISHED',version=1,identity_epoch=1)],provider_binding=[dict(identity_id='identity',state='VERIFIED',version=1,provider='SYNTHETIC',provider_subject='DEV10_PRIVATE_subject',audience='synthetic')],identity_reservation=[dict(identity_id='identity',provider='SYNTHETIC',provider_subject='DEV10_PRIVATE_subject',audience='synthetic',provenance='DEV10_ISOLATED_NONPRODUCTION')],session=[dict(id='session',subject_id='identity',audience='synthetic',identity_epoch=1,privacy_epoch=1,session_epoch=1,version=1,refresh_generation=1,access_token_hash='DEV10_PRIVATE_access',refresh_token_hash='DEV10_PRIVATE_refresh',credential_hash_key_version=1,state='ACTIVE',purpose='STANDARD',authority_class='MEMBER',scope_kind='TENANT',tenant_id='dev10.fixture.tenant.a',global_owner_id=None,audience_source_kind='BOT_BINDING',audience_binding_id='binding',binding_epoch=1,created_at='2026-01-01T00:00:00Z',updated_at='2026-01-01T00:00:00Z',last_activity_at='2026-01-01T00:00:00Z',hard_expires_at='2026-01-08T00:00:00Z',expires_at='2026-01-01T00:15:00Z',inactivity_seconds=86400,bootstrap_nomination_id=None)],session_receipt=[dict(id='receipt',operation='dev10.fixture.session.establish.v1',actor_id='identity',session_id='session',session_version=1,generation=1,identity_epoch=1,result=dict(session_id='session',version=1,generation=1))],session_audit=[dict(receipt_id='receipt',operation='dev10.fixture.session.establish.v1',actor_id='identity',session_id='session',session_version=1,generation=1,event_type='dev10.session.mutated.v1')])
 d=dict(runtime_uid=10001,case='application-establish',outcome='CONFIRMED',commit='Confirmed',handler_calls=1,code=None,stages=STAGES,delivery_count=1,cookie_attributes_checked=True)
 wire=dict(request_id='s5-native',scope_id='dev10.fixture.tenant.a',result=dict(receipt_id='receipt',session_id='session',version=1))
 return before,a,d,wire

def check():
 before,a,d,wire=member_fixture()
 facts=observe_private('application-establish',before,a,d,wire);require('DEV10_PRIVATE_'not in json.dumps(facts),'LEAK');checks=['actual-partial-observer-private-positive-shape-no-export']
 for table,field,value in [('session','privacy_epoch',2),('session','purpose','BOOTSTRAP_RESTRICTED'),('session','hard_expires_at','2026-01-09T00:00:00Z'),('session','refresh_token_hash','DEV10_PRIVATE_access'),('provider_binding','identity_id','foreign'),('session_receipt','actor_id','foreign'),('session_audit','receipt_id','foreign')]:
  bad=copy.deepcopy(a);bad[table][0][field]=value
  try:observe_private('application-establish',before,bad,d,wire)
  except ValueError:checks.append('reject-'+table+'-'+field)
  else:raise ValueError('ACCEPTED_NATIVE_CORRUPTION')
 negative=dict(runtime_uid=10001,case='application-extra-audience',outcome='DENIED',code='InvalidRequest',handler_calls=0,commit='NotAttempted',delivery_count=0,stages=['Received','Bounded','Selected'])
 observe_private(negative['case'],before,before,negative,None);checks.append('actual-negative-full-private-snapshot-equality')
 bad=copy.deepcopy(before);bad['session_audit']=[dict(private='DEV10_PRIVATE_unexpected')]
 try:observe_private(negative['case'],before,bad,negative,None)
 except ValueError:checks.append('reject-negative-unexpected-durable-write')
 else:raise ValueError('ACCEPTED_NEGATIVE_WRITE')
 return dict(status='DEV10_PARTIAL_OBSERVER_SYNTHETIC_CONTROLS_VERIFIED',checks=checks,body_processes_executed=0,native_db_execution=False,criteria='NOT_RUN',achieved_level='NONE',production_ready=False)
if __name__=='__main__':print(json.dumps(check(),indent=2))
