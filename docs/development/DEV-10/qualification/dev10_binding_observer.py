"""Private provider/identity binding observations through genuine S2/S4 public APIs."""
import sys;sys.dont_write_bytecode=True
from reporting import require
from dev10_private_snapshot import TABLES,compare_private
from dev10_partial_observer import observe_private,ObservationRejected
BINDING_CASES={'identity-exact-reuse','bootstrap-binding-conflict'}
SUBJECT_CASES={'subject-unverified-signature','subject-wrong-audience','subject-wrong-issuer','subject-wrong-nonce','subject-expired','subject-op-realm','subject-missing-producer','subject-wrong-purpose','production-subject-unavailable'}

def observe_binding(case,before,after,driver,wire,phases):
 checks=[]
 def check(name,value):
  if not value:raise ObservationRejected(name)
  checks.append(name)
 check('ACTUAL_UID_CASE',driver['case']==case and driver['runtime_uid']==10001)
 if case in SUBJECT_CASES:
  check('ACTUAL_SEALED_SOURCE_GATE_REJECTED',driver['gate']=='ACTUAL_S2_SUBJECT_PRODUCER'and driver['rejected']is True)
  check('COMPLETE_STATE_STAYS_EMPTY',all(not before[t]and not after[t]for t in TABLES))
  check('NO_SESSION_OR_BEARER_RESULT',wire is None)
 else:
  setup=phases['setup']['snapshot'];kind='bootstrap-establish'if case=='bootstrap-binding-conflict'else'application-establish'
  setup_fact=observe_private(kind,before,setup,driver['setup'],phases['setup']['wire']);checks.extend('SETUP_'+name for name in setup_fact['checks'])
  if case=='bootstrap-binding-conflict':
   op=driver['operation'];check('GENUINE_FINAL_CONFLICT_DENIED',op['outcome']=='DENIED'and op['code']=='TemporarilyUnavailable'and op['handler_calls']==1 and op['commit']=='NotAttempted'and op['delivery_count']==0)
   check('NO_IMPLICIT_RELINK_OR_FINAL_CONSUMPTION',setup==after and wire is None)
  else:
   for table in ('internal_identity','provider_binding','identity_reservation','bootstrap_consume','session_refresh_use'):check('EXACT_REUSE_UNCHANGED_'+table,setup[table]==after[table])
   for table in ('session','session_receipt','session_audit'):check('ONE_NEW_'+table,len(after[table])==2 and all(r in after[table]for r in setup[table]))
   projected={t:after[t]for t in TABLES}
   for table in ('session','session_receipt','session_audit'):
    projected[table]=[r for r in after[table]if r not in setup[table]];check('ONE_NEW_PRIVATE_ROW_'+table,len(projected[table])==1)
   # Actual full rows only: no synthetic replacement, field deletion or fallback.
   new=observe_private('application-establish',before,projected,driver['operation'],wire);checks.extend('REUSE_'+name for name in new['checks'])
 return dict(schema='DEV10_PROVIDER_BINDING_PRIVATE_OBSERVATIONS_V1',case=case,status='AVAILABLE_BINDING_GATE_OBSERVED_NOT_FULL_QUALIFICATION',runtime_uid=driver['runtime_uid'],checks=checks,tables=compare_private(before,after)['tables'],criteria='NOT_RUN_PENDING_COMPLETE_NATIVE_CONTRACT',production_ready=False,achieved_level='NONE')
