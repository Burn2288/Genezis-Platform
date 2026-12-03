"""Synthetic preflight of actual lifecycle observer API; no process/DB bodies."""
import sys;sys.dont_write_bytecode=True
import copy,json
from reporting import require
from dev10_lifecycle import observe_lifecycle,STAGES
from partial_observer_checks import member_fixture

def check():
 before,setup,setup_driver,setup_wire=member_fixture();checks=[]
 phase=dict(setup=dict(snapshot=setup,wire=setup_wire,operation_baseline=setup))
 op=dict(outcome='DENIED',code='TemporarilyUnavailable',commit='NotAttempted',handler_calls=0,stages=STAGES[:4],delivery_count=0)
 driver=dict(case='revoke-forged-secret',runtime_uid=10001,setup=setup_driver,operation=op)
 result=observe_lifecycle(driver['case'],before,setup,driver,None,phase);require('DEV10_PRIVATE_'not in json.dumps(result),'PRIVATE_EXPORT');checks.append('actual-negative-private-lifecycle-api')
 def reject(name,after=setup,d=driver,w=None,p=phase):
  try:observe_lifecycle(d['case'],before,after,d,w,p)
  except (ValueError,KeyError):checks.append(name)
  else:raise ValueError('ACCEPTED_LIFECYCLE_CORRUPTION')
 bad=copy.deepcopy(setup);bad['session_audit'].append(dict(private='DEV10_PRIVATE_forbidden'));reject('negative-durable-write',after=bad)
 for field,value in [('handler_calls',1),('commit','Confirmed'),('delivery_count',1)]:
  bad=copy.deepcopy(driver);bad['operation'][field]=value;reject('negative-'+field,d=bad)
 after=copy.deepcopy(setup);s=after['session'][0];s.update(state='REVOKED',version=2,session_epoch=2,updated_at='2026-01-01T00:00:01Z')
 r=copy.deepcopy(setup['session_receipt'][0]);r.update(id='receipt2',operation='dev10.fixture.session.revoke.v1',session_version=2,result=dict(session_id='session',version=2,generation=1));after['session_receipt'].append(r)
 a=copy.deepcopy(setup['session_audit'][0]);a.update(receipt_id='receipt2',operation='dev10.fixture.session.revoke.v1',session_version=2);after['session_audit'].append(a)
 wire=dict(request_id='s5-revoke',scope_id='dev10.fixture.tenant.a',result=dict(receipt_id='receipt2',session_id='session',version=2))
 positive=dict(case='revoke-confirmed',runtime_uid=10001,setup=setup_driver,operation=dict(outcome='CONFIRMED',commit='Confirmed',handler_calls=1,stages=STAGES,delivery_count=0))
 result=observe_lifecycle('revoke-confirmed',before,after,positive,wire,phase);require('DEV10_PRIVATE_'not in json.dumps(result),'PRIVATE_EXPORT');checks.append('actual-revoke-private-joins-api')
 for table,field,value in [('session','refresh_token_hash','DEV10_PRIVATE_changed'),('session','hard_expires_at','2026-01-09T00:00:00Z'),('session_receipt','actor_id','foreign'),('session_audit','session_version',3)]:
  bad=copy.deepcopy(after);bad[table][-1][field]=value;reject('positive-'+table+'-'+field,after=bad,d=positive,w=wire)
 for case,commit,code in [('revoke-terminal-row-fence','NotAttempted','TemporarilyUnavailable'),('revoke-audit-failure','NotAttempted','AuditUnavailable'),('revoke-commit-rejected','Rejected','TemporarilyUnavailable')]:
  d=dict(case=case,runtime_uid=10001,setup=setup_driver,operation=dict(outcome='DENIED',code=code,commit=commit,handler_calls=1,delivery_count=0))
  observe_lifecycle(case,before,setup,d,None,phase);checks.append('actual-'+case+'-observer-api')
 return dict(status='DEV10_LIFECYCLE_OBSERVER_SYNTHETIC_PREFLIGHT_VERIFIED',checks=checks,body_processes_executed=0,native_db_execution=False,criteria='NOT_RUN',achieved_level='NONE',production_ready=False)
if __name__=='__main__':print(json.dumps(check(),indent=2))
