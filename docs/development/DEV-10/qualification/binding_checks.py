"""Synthetic controls for actual private binding observer APIs, no product bodies."""
import sys;sys.dont_write_bytecode=True
import copy,json
from reporting import require
from dev10_binding_observer import observe_binding,SUBJECT_CASES
from partial_observer_checks import member_fixture

def check():
 before,setup,sf,sw=member_fixture();checks=[]
 for case in sorted(SUBJECT_CASES):
  result=observe_binding(case,before,before,dict(case=case,runtime_uid=10001,gate='ACTUAL_S2_SUBJECT_PRODUCER',rejected=True),None,{})
  require('DEV10_PRIVATE_'not in json.dumps(result),'PRIVATE_EXPORT');checks.append('actual-'+case+'-observer-api')
 after=copy.deepcopy(setup);second=copy.deepcopy(setup['session'][0]);second['id']='session2';after['session'].append(second)
 r=copy.deepcopy(setup['session_receipt'][0]);r.update(id='receipt2',session_id='session2',result=dict(session_id='session2',version=1,generation=1));after['session_receipt'].append(r)
 z=copy.deepcopy(setup['session_audit'][0]);z.update(receipt_id='receipt2',session_id='session2');after['session_audit'].append(z)
 wire=dict(sw,result=dict(receipt_id='receipt2',session_id='session2',version=1));driver=dict(case='identity-exact-reuse',runtime_uid=10001,setup=sf,operation=sf);phases=dict(setup=dict(snapshot=setup,wire=sw,operation_baseline=setup))
 result=observe_binding('identity-exact-reuse',before,after,driver,wire,phases);require('DEV10_PRIVATE_'not in json.dumps(result),'PRIVATE_EXPORT');checks.append('actual-identity-exact-reuse-api')
 for table,field,value in [('provider_binding','version',2),('provider_binding','identity_id','foreign'),('internal_identity','identity_epoch',2),('identity_reservation','identity_id','foreign'),('session','subject_id','foreign')]:
  bad=copy.deepcopy(after);bad[table][-1][field]=value
  try:observe_binding('identity-exact-reuse',before,bad,driver,wire,phases)
  except ValueError:checks.append('reject-'+table+'-'+field)
  else:raise ValueError('ACCEPTED_BINDING_CORRUPTION')
 return dict(status='DEV10_BINDING_OBSERVER_SYNTHETIC_PREFLIGHT_VERIFIED',checks=checks,body_processes_executed=0,native_db_execution=False,criteria='NOT_RUN',achieved_level='NONE',production_ready=False)
if __name__=='__main__':print(json.dumps(check(),indent=2))
