"""Private complete-state observer for actual published refresh/replay/reuse facades."""
import sys;sys.dont_write_bytecode=True
from datetime import timedelta
from dev10_private_snapshot import TABLES,compare_private
from dev10_partial_observer import observe_private,ObservationRejected,STAGES,utc
from dev10_lifecycle import FAULTS
REFRESH={c:None for c in ('refresh-rotate','refresh-replay','refresh-reuse','refresh-expired-access-reuse','refresh-forged-old','refresh-expired-access-forged-old','refresh-old-access-denied','refresh-new-access-audit-rollback')}
REFRESH.update({'refresh-access-purpose':'TemporarilyUnavailable','refresh-forged-current':'TemporarilyUnavailable','refresh-wrong-cookie-name':'TemporarilyUnavailable','refresh-bootstrap-denied':'TemporarilyUnavailable','refresh-schema-extra':'InvalidRequest','refresh-audit-failure':'AuditUnavailable','refresh-commit-rejected':'TemporarilyUnavailable','refresh-terminal-row-fence':'TemporarilyUnavailable'})
INITIAL_ENTERED={'refresh-audit-failure','refresh-commit-rejected','refresh-terminal-row-fence'}
REFRESH_FAULTS={name:sql.replace('dev10.fixture.session.revoke.v1','dev10.fixture.session.refresh.v1')for name,sql in FAULTS.items()if name in {'revoke-audit-failure','revoke-commit-rejected','revoke-terminal-row-fence'}}
REFRESH_FAULTS={k.replace('revoke-','refresh-'):v for k,v in REFRESH_FAULTS.items()}

def observe_refresh(case,before,after,driver,wire,phases):
 checks=[]
 def check(name,value):
  if not value:raise ObservationRejected(name)
  checks.append(name)
 check('REFRESH_EXECUTION_SUBJECT',driver['case']==case and driver['runtime_uid']==10001)
 setup=phases['setup']['snapshot'];setup_kind='bootstrap-establish'if case=='refresh-bootstrap-denied'else'application-establish'
 setup_fact=observe_private(setup_kind,before,setup,driver['setup'],phases['setup']['wire'])
 def denial(op,baseline,code,calls=0,commit='NotAttempted'):
  check('REFUSAL_COMMIT_HANDLER',op['outcome']=='DENIED'and op['code']==code and op['handler_calls']==calls and op['commit']==commit and op['delivery_count']==0)
  check('COMPLETE_PRIVATE_NO_WRITE_OR_ROLLBACK',baseline==after)
  check('NO_SECRET_OR_RESULT_OUTPUT',wire is None)
 def positive(op,outcome,commit,cookies):
  check('CHECKED_SHARED_REFRESH_PIPELINE',op['outcome']=='CONFIRMED'and op['commit']==commit and op['handler_calls']==1 and op['stages']==STAGES)
  check('ACTUAL_COOKIE_DISPOSITION',op['delivery_count']==cookies and op['delivery_return']is bool(cookies)and op['cookie_attributes_checked']is bool(cookies))
 def new_receipt(base,target,operation,result_wire,outcome):
  for table in ('session_receipt','session_audit'):check('SINGLE_NEW_'+table,len(target[table])==len(base[table])+1 and all(r in target[table]for r in base[table]))
  rs=[r for r in target['session_receipt']if r not in base['session_receipt']];zs=[r for r in target['session_audit']if r not in base['session_audit']];check('SINGLE_NEW_RECEIPT_AUDIT',len(rs)==len(zs)==1);r,z=rs[0],zs[0];s=target['session'][0]
  check('RECEIPT_EXACT_CURRENT_ROW',r['operation']==operation and r['actor_id']==s['subject_id']and r['session_id']==s['id']and r['session_version']==s['version']and r['generation']==s['refresh_generation']and r['identity_epoch']==s['identity_epoch']and r['result']==dict(session_id=s['id'],version=s['version'],generation=s['refresh_generation']))
  check('AUDIT_EXACT_RECEIPT',z['receipt_id']==r['id']and all(z[k]==r[k]for k in ('operation','actor_id','session_id','session_version','generation'))and z['event_type']=='dev10.session.mutated.v1')
  check('SAFE_CHECKED_WIRE_EXACT_ROWS',result_wire==dict(request_id='s5-refresh',scope_id=s['tenant_id'],result=dict(receipt_id=r['id'],session_id=s['id'],version=s['version'],generation=s['refresh_generation'],outcome=outcome)))
  return r
 if REFRESH[case]is not None:
  denial(driver['operation'],setup,REFRESH[case],int(case in INITIAL_ENTERED),'Rejected'if case=='refresh-commit-rejected'else'NotAttempted')
 else:
  rotated=after if case=='refresh-rotate'else phases['refreshed']['snapshot'];first_wire=wire if case=='refresh-rotate'else phases['refreshed']['wire'];positive(driver['first'],'ROTATED','Confirmed',1)
  for table in ('internal_identity','provider_binding','identity_reservation','bootstrap_consume'):check('ROTATE_UNCHANGED_'+table,setup[table]==rotated[table])
  a,b=setup['session'][0],rotated['session'][0];allowed={'version','updated_at','expires_at','refresh_generation','access_token_hash','refresh_token_hash'}
  check('ROTATION_EXACT_FIELDS',len(rotated['session'])==1 and set(a)==set(b)and all(a[k]==b[k]for k in a if k not in allowed)and b['version']==a['version']+1 and b['refresh_generation']==a['refresh_generation']+1 and utc(b['updated_at'])>=utc(a['updated_at']))
  check('BOTH_PRIVATE_CREDENTIALS_ROTATED',bool(b['access_token_hash'])and bool(b['refresh_token_hash'])and b['access_token_hash']!=a['access_token_hash']and b['refresh_token_hash']!=a['refresh_token_hash']and b['access_token_hash']!=b['refresh_token_hash'])
  check('ORIGINAL_HARD_IDLE_AND_NEW_ACCESS_BOUND',utc(b['expires_at'])==min(utc(b['updated_at'])+timedelta(seconds=900),utc(a['hard_expires_at']),utc(a['last_activity_at'])+timedelta(seconds=a['inactivity_seconds'])))
  check('SINGLE_CONSUMED_LEDGER',not setup['session_refresh_use']and len(rotated['session_refresh_use'])==1);ledger=rotated['session_refresh_use'][0]
  check('ACTUAL_CONSUMED_PRIVATE_HASH_AND_GENERATIONS',ledger['session_id']==a['id']and ledger['generation']==a['refresh_generation']and ledger['result_generation']==b['refresh_generation']and ledger['token_hash']==a['refresh_token_hash']and ledger['hash_key_version']==a['credential_hash_key_version']and ledger['scope_kind']==a['scope_kind']and ledger['tenant_id']==a['tenant_id']and ledger['global_owner_id']==a['global_owner_id'])
  check('LEDGER_CANONICAL_LIFECYCLE',ledger['version']==1 and utc(ledger['created_at'])==utc(ledger['updated_at'])==utc(ledger['used_at'])==utc(b['updated_at']))
  check('ORIGINAL_REPLAY_RETENTION_HORIZON',utc(ledger['expires_at'])==utc(a['hard_expires_at'])+timedelta(days=7))
  first_receipt=new_receipt(setup,rotated,'dev10.fixture.session.refresh.v1',first_wire,'ROTATED')
  check('LEDGER_RECEIPT_KEY_PAYLOAD_JOIN',ledger['request_key_digest']==first_receipt['key_digest']and ledger['request_payload_digest']==first_receipt['payload_digest'])
  if case!='refresh-rotate':
   base=phases['refreshed']['operation_baseline'];op=driver['operation']
   if case in {'refresh-expired-access-reuse','refresh-expired-access-forged-old'}:
    for t in TABLES:
     if t!='session':check('EXPIRY_UNCHANGED_'+t,base[t]==rotated[t])
    p,q=rotated['session'][0],base['session'][0];clock=utc(phases['refreshed']['expiry_clock'])
    check('ACCESS_EXPIRED_HARD_IDLE_STILL_VALID',set(p)==set(q)and all(p[k]==q[k]for k in p if k!='expires_at')and utc(q['created_at'])<utc(q['expires_at'])<clock<utc(q['hard_expires_at'])and(clock-utc(q['last_activity_at'])).total_seconds()<q['inactivity_seconds'])
   else:check('NO_AUTHORITY_FIXTURE_OVERRIDE',base==rotated)
   if case=='refresh-replay':
    positive(op,'REPLAY','NotAttempted',0);check('EXACT_REPLAY_NO_DURABLE_MUTATION',after==base)
    expected=dict(first_wire);expected['result']=dict(first_wire['result'],outcome='REPLAY');check('ORIGINAL_SAFE_REPLAY_RESULT',wire==expected)
   elif case in {'refresh-forged-old','refresh-expired-access-forged-old','refresh-old-access-denied','refresh-new-access-audit-rollback'}:
    denial(op,base,'AuditUnavailable'if case=='refresh-new-access-audit-rollback'else'TemporarilyUnavailable',int(case=='refresh-new-access-audit-rollback'))
    check('VICTIM_STAYS_ACTIVE',after['session'][0]['state']=='ACTIVE'and after['session'][0]['version']==2 and after['session'][0]['refresh_generation']==2)
   else:
    positive(op,'REVOKED','Confirmed',0)
    for t in ('internal_identity','provider_binding','identity_reservation','session_refresh_use','bootstrap_consume'):check('REUSE_UNCHANGED_'+t,base[t]==after[t])
    p,q=base['session'][0],after['session'][0];check('GENUINE_REUSE_REVOKES_WITHOUT_AUTHORITY_EXTENSION',set(p)==set(q)and all(p[k]==q[k]for k in p if k not in {'version','session_epoch','state','updated_at'})and q['state']=='REVOKED'and q['version']==p['version']+1 and q['session_epoch']==p['session_epoch']+1 and utc(q['updated_at'])>=utc(p['updated_at']))
    new_receipt(base,after,'dev10.fixture.session.revoke.v1',wire,'REVOKED')
 comparison=compare_private(setup,after)
 return dict(schema='DEV10_REFRESH_PRIVATE_OBSERVATIONS_V1',case=case,status='AVAILABLE_REFRESH_OBSERVED_NOT_FULL_QUALIFICATION',runtime_uid=driver['runtime_uid'],setup_checks=setup_fact['checks'],checks=checks,tables=comparison['tables'],criteria='NOT_RUN_PENDING_COMPLETE_NATIVE_CONTRACT',production_ready=False,achieved_level='NONE')
