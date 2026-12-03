"""Synthetic LostACK observer controls; opaque relay H9 bytes checked separately."""
import sys;sys.dont_write_bytecode=True
import copy,json
from reporting import require
from dev10_ack_fault import observe_ack_loss
from partial_observer_checks import member_fixture

def check():
 before,setup,sf,sw=member_fixture();after=copy.deepcopy(setup);after['session'][0].update(state='REVOKED',version=2,session_epoch=2,updated_at='2026-01-01T00:00:01Z')
 r=copy.deepcopy(setup['session_receipt'][0]);r.update(id='r2',operation='dev10.fixture.session.revoke.v1',session_version=2);after['session_receipt'].append(r)
 z=copy.deepcopy(setup['session_audit'][0]);z.update(receipt_id='r2',operation='dev10.fixture.session.revoke.v1',session_version=2);after['session_audit'].append(z)
 class SyntheticAck:
  durable=after
  def facts(self):return dict(server_durable_before_drop=True,probe_live_before_drop=True,relay=dict(held_bytes=32))
 driver=dict(case='revoke-lost-ack',runtime_uid=10001,setup=sf,operation=dict(outcome='DENIED',code='TemporarilyUnavailable',handler_calls=1,commit='NotConfirmed',delivery_count=0))
 phases=dict(setup=dict(snapshot=setup,wire=sw,operation_baseline=setup));checks=[]
 value=observe_ack_loss('revoke-lost-ack',before,after,driver,None,phases,SyntheticAck());require('DEV10_PRIVATE_'not in json.dumps(value),'PRIVATE_EXPORT');checks.append('actual-uncertain-durable-private-observer-api')
 for field,v in [('commit','NotAttempted'),('delivery_count',1),('handler_calls',0)]:
  bad=copy.deepcopy(driver);bad['operation'][field]=v
  try:observe_ack_loss('revoke-lost-ack',before,after,bad,None,phases,SyntheticAck())
  except ValueError:checks.append('reject-uncertain-'+field)
  else:raise ValueError('ACK_FALSE_CLASSIFICATION_ACCEPTED')
 bad=copy.deepcopy(after);bad['session_audit'][-1]['receipt_id']='foreign'
 class BadAck(SyntheticAck):durable=bad
 try:observe_ack_loss('revoke-lost-ack',before,bad,driver,None,phases,BadAck())
 except ValueError:checks.append('reject-durable-receipt-audit-mismatch')
 else:raise ValueError('ACK_FALSE_DURABILITY_ACCEPTED')
 return dict(status='DEV10_LOST_ACK_OBSERVER_SYNTHETIC_PREFLIGHT_VERIFIED',checks=checks,body_processes_executed=0,native_db_execution=False,criteria='NOT_RUN',achieved_level='NONE',production_ready=False)
if __name__=='__main__':print(json.dumps(check(),indent=2))
