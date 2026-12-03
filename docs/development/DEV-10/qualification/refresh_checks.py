"""Synthetic controls for actual private refresh observer API; no DB/product bodies."""
import sys;sys.dont_write_bytecode=True
import copy,json
from reporting import require
from dev10_refresh import observe_refresh,STAGES
from partial_observer_checks import member_fixture

def fixture():
 before,setup,sf,sw=member_fixture();after=copy.deepcopy(setup);s=after['session'][0]
 s.update(version=2,refresh_generation=2,updated_at='2026-01-01T00:00:01Z',expires_at='2026-01-01T00:15:01Z',access_token_hash='DEV10_PRIVATE_new_access',refresh_token_hash='DEV10_PRIVATE_new_refresh')
 r=copy.deepcopy(setup['session_receipt'][0]);r.update(id='receipt2',operation='dev10.fixture.session.refresh.v1',session_version=2,generation=2,key_digest='a'*64,payload_digest='b'*64,result=dict(session_id='session',version=2,generation=2));after['session_receipt'].append(r)
 z=copy.deepcopy(setup['session_audit'][0]);z.update(receipt_id='receipt2',operation='dev10.fixture.session.refresh.v1',session_version=2,generation=2);after['session_audit'].append(z)
 after['session_refresh_use']=[dict(session_id='session',generation=1,result_generation=2,token_hash=setup['session'][0]['refresh_token_hash'],hash_key_version=1,scope_kind='TENANT',tenant_id='dev10.fixture.tenant.a',global_owner_id=None,expires_at='2026-01-15T00:00:00Z',request_key_digest='a'*64,request_payload_digest='b'*64,version=1,created_at='2026-01-01T00:00:01Z',updated_at='2026-01-01T00:00:01Z',used_at='2026-01-01T00:00:01Z')]
 ff=dict(outcome='CONFIRMED',commit='Confirmed',handler_calls=1,stages=STAGES,delivery_count=1,delivery_return=True,cookie_attributes_checked=True)
 wire=dict(request_id='s5-refresh',scope_id='dev10.fixture.tenant.a',result=dict(receipt_id='receipt2',session_id='session',version=2,generation=2,outcome='ROTATED'))
 phases=dict(setup=dict(snapshot=setup,wire=sw,operation_baseline=setup),refreshed=dict(snapshot=after,wire=wire,operation_baseline=after))
 driver=dict(case='refresh-rotate',runtime_uid=10001,setup=sf,first=ff)
 return before,setup,after,driver,wire,phases

def check():
 before,setup,after,driver,wire,phases=fixture();checks=[]
 result=observe_refresh('refresh-rotate',before,after,driver,wire,phases);require('DEV10_PRIVATE_'not in json.dumps(result),'PRIVATE_EXPORT');checks.append('actual-private-rotation-api')
 for table,field,value in [('session','refresh_generation',3),('session','hard_expires_at','2026-01-09T00:00:00Z'),('session','access_token_hash',setup['session'][0]['access_token_hash']),('session_refresh_use','generation',2),('session_refresh_use','expires_at','2026-01-14T00:00:00Z'),('session_audit','generation',1)]:
  bad=copy.deepcopy(after);bad[table][-1][field]=value
  try:observe_refresh('refresh-rotate',before,bad,driver,wire,phases)
  except ValueError:checks.append('reject-'+table+'-'+field)
  else:raise ValueError('ACCEPTED_REFRESH_CORRUPTION')
 d=copy.deepcopy(driver);d['case']='refresh-replay';d['operation']=dict(driver['first'],commit='NotAttempted',delivery_count=0,delivery_return=False,cookie_attributes_checked=False);w=copy.deepcopy(wire);w['result']['outcome']='REPLAY'
 observe_refresh('refresh-replay',before,after,d,w,phases);checks.append('actual-exact-replay-api')
 bad=copy.deepcopy(d);bad['operation']['delivery_count']=1
 try:observe_refresh('refresh-replay',before,after,bad,w,phases)
 except ValueError:checks.append('reject-replay-cookie-delivery')
 else:raise ValueError('ACCEPTED_REPLAY_COOKIE')
 d=copy.deepcopy(driver);d['case']='refresh-forged-old';d['operation']=dict(outcome='DENIED',code='TemporarilyUnavailable',commit='NotAttempted',handler_calls=0,delivery_count=0)
 observe_refresh('refresh-forged-old',before,after,d,None,phases);checks.append('actual-forged-old-victim-stays-active-api')
 revoked=copy.deepcopy(after);revoked['session'][0].update(state='REVOKED',version=3,session_epoch=2,updated_at='2026-01-01T00:00:02Z')
 r=copy.deepcopy(after['session_receipt'][-1]);r.update(id='receipt3',operation='dev10.fixture.session.revoke.v1',session_version=3,result=dict(session_id='session',version=3,generation=2));revoked['session_receipt'].append(r)
 z=copy.deepcopy(after['session_audit'][-1]);z.update(receipt_id='receipt3',operation='dev10.fixture.session.revoke.v1',session_version=3);revoked['session_audit'].append(z)
 d=copy.deepcopy(driver);d['case']='refresh-reuse';d['operation']=dict(driver['first'],delivery_count=0,delivery_return=False,cookie_attributes_checked=False);w=dict(wire,result=dict(receipt_id='receipt3',session_id='session',version=3,generation=2,outcome='REVOKED'))
 result=observe_refresh('refresh-reuse',before,revoked,d,w,phases);require('DEV10_PRIVATE_'not in json.dumps(result),'PRIVATE_EXPORT');checks.append('actual-genuine-reuse-revocation-api')
 return dict(status='DEV10_REFRESH_OBSERVER_SYNTHETIC_PREFLIGHT_VERIFIED',checks=checks,body_processes_executed=0,native_db_execution=False,criteria='NOT_RUN',achieved_level='NONE',production_ready=False)
if __name__=='__main__':print(json.dumps(check(),indent=2))
