"""Available sealed lifecycle cases; private phase snapshots, no full A-S claim."""
import sys;sys.dont_write_bytecode=True
from reporting import require
from dev10_private_snapshot import TABLES,compare_private
from dev10_partial_observer import observe_private,ObservationRejected,STAGES,utc
LIFECYCLE={
 'revoke-confirmed':None,'revoke-already-revoked':None,
 'revoke-wrong-purpose':'TemporarilyUnavailable','revoke-forged-secret':'TemporarilyUnavailable',
 'revoke-wrong-cookie-name':'TemporarilyUnavailable','revoke-schema-extra':'InvalidRequest',
 'revoke-version-mismatch':'NotFound','revoke-foreign-selector':'TemporarilyUnavailable',
 'revoke-expired-access':'TemporarilyUnavailable','revoke-source-revoked':'TemporarilyUnavailable',
 'revoke-audit-failure':'AuditUnavailable','revoke-terminal-row-fence':'TemporarilyUnavailable',
 'revoke-identity-epoch-fence':'TemporarilyUnavailable','revoke-commit-rejected':'TemporarilyUnavailable',
}
ENTERED={'revoke-audit-failure','revoke-terminal-row-fence','revoke-identity-epoch-fence','revoke-commit-rejected'}
EXPIRED_SQL="UPDATE dev10_identity.session SET expires_at=created_at+interval '1 microsecond' RETURNING clock_timestamp()::text;"
FAULTS={
 'revoke-audit-failure':"ALTER TABLE dev10_identity.session_audit ADD CONSTRAINT s5_audit_fault CHECK(operation <> 'dev10.fixture.session.revoke.v1');",
 'revoke-terminal-row-fence':"CREATE FUNCTION dev10_identity.s5_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.operation='dev10.fixture.session.revoke.v1' THEN UPDATE dev10_identity.session SET expires_at=created_at+interval '1 microsecond' WHERE id=NEW.session_id; END IF; RETURN NEW; END $$; CREATE TRIGGER s5_fault BEFORE INSERT ON dev10_identity.session_receipt FOR EACH ROW EXECUTE FUNCTION dev10_identity.s5_fault();",
 'revoke-identity-epoch-fence':"CREATE FUNCTION dev10_identity.s5_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.operation='dev10.fixture.session.revoke.v1' THEN UPDATE dev10_identity.internal_identity SET identity_epoch=identity_epoch+1 WHERE id=NEW.actor_id; END IF; RETURN NEW; END $$; CREATE TRIGGER s5_fault BEFORE INSERT ON dev10_identity.session_receipt FOR EACH ROW EXECUTE FUNCTION dev10_identity.s5_fault();",
 'revoke-commit-rejected':"CREATE FUNCTION dev10_identity.s5_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.operation='dev10.fixture.session.revoke.v1' THEN RAISE EXCEPTION 'S5_FIXED_DEFERRED_REJECTION' USING ERRCODE='23514'; END IF; RETURN NEW; END $$; CREATE CONSTRAINT TRIGGER s5_fault AFTER INSERT ON dev10_identity.session_audit DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION dev10_identity.s5_fault();",
}

def observe_lifecycle(case,before,after,driver,wire,phases):
 require(case in LIFECYCLE and driver['case']==case,'LIFECYCLE_CASE');require(driver['runtime_uid']==10001,'RUNTIME_UID')
 setup=phases['setup']['snapshot'];setup_wire=phases['setup']['wire'];base=phases['setup']['operation_baseline']
 setup_fact=observe_private('application-establish',before,setup,driver['setup'],setup_wire);checks=[]
 def check(name,value):
  if not value:raise ObservationRejected(name)
  checks.append(name)
 if case=='revoke-expired-access':
  for table in TABLES:
   if table!='session':check('EXPIRY_SETUP_OTHER_TABLE_'+table,base[table]==setup[table])
  a,b=setup['session'][0],base['session'][0]
  check('EXPIRY_FIXTURE_ONLY_SHORTENS_ACCESS',set(a)==set(b)and all(a[k]==b[k]for k in a if k!='expires_at')and utc(a['created_at'])<utc(b['expires_at'])<utc(phases['setup']['expiry_clock'])<utc(b['hard_expires_at']))
  check('IDLE_STILL_LIVE',(utc(phases['setup']['expiry_clock'])-utc(b['last_activity_at'])).total_seconds()<b['inactivity_seconds'])
 else:check('NO_AUTHORITY_OR_DATA_FIXTURE_OVERRIDE',base==setup)
 op=driver['operation'];expected=LIFECYCLE[case];comparison=compare_private(base,after)
 check('NO_LIFECYCLE_COOKIE_DELIVERY',op['delivery_count']==0)
 if expected is not None:
  check('ACTUAL_REFUSAL_CLASS',op['outcome']=='DENIED'and op['code']==expected)
  check('ACTUAL_HANDLER_ADMISSION',op['handler_calls']==int(case in ENTERED))
  check('ACTUAL_COMMIT_KNOWLEDGE',op['commit']==('Rejected'if case=='revoke-commit-rejected'else'NotAttempted'))
  check('FULL_PRIVATE_ROLLBACK_OR_NO_WRITE',comparison['all_tables_equal'])
  check('NO_RESPONSE_OR_SECRET_OUTPUT',wire is None)
 else:
  check('REVOKE_SHARED_PIPELINE',op['outcome']=='CONFIRMED'and op['commit']=='Confirmed'and op['handler_calls']==1 and op['stages']==STAGES)
  for table in ('internal_identity','provider_binding','identity_reservation','bootstrap_consume','session_refresh_use'):check('UNCHANGED_'+table,base[table]==after[table])
  a,b=base['session'][0],after['session'][0]
  check('EXACT_REVOKED_ROW',len(after['session'])==1 and b['state']=='REVOKED'and b['version']==a['version']+1 and b['session_epoch']==a['session_epoch']+1 and utc(b['updated_at'])>=utc(a['updated_at'])and set(a)==set(b)and all(a[k]==b[k]for k in a if k not in {'version','session_epoch','state','updated_at'}))
  check('EXACT_NEW_RECEIPT_AUDIT_COUNTS',len(after['session_receipt'])==len(after['session_audit'])==2 and all(r in after['session_receipt']for r in base['session_receipt'])and all(r in after['session_audit']for r in base['session_audit']))
  receipts=[r for r in after['session_receipt']if r not in base['session_receipt']];audits=[r for r in after['session_audit']if r not in base['session_audit']];check('SINGLE_NEW_RECORDS',len(receipts)==len(audits)==1);r,z=receipts[0],audits[0]
  check('ACTUAL_REVOKE_RECEIPT_JOIN',r['operation']=='dev10.fixture.session.revoke.v1'and r['actor_id']==b['subject_id']and r['session_id']==b['id']and r['session_version']==b['version']and r['generation']==b['refresh_generation']and r['identity_epoch']==b['identity_epoch'])
  check('ACTUAL_REVOKE_AUDIT_JOIN',z['receipt_id']==r['id']and all(z[k]==r[k]for k in ('operation','actor_id','session_id','session_version','generation'))and z['event_type']=='dev10.session.mutated.v1')
  check('ACTUAL_SAFE_RESULT_AND_WIRE',r['result']==dict(session_id=b['id'],version=b['version'],generation=b['refresh_generation'])and wire==dict(request_id='s5-revoke',scope_id=b['tenant_id'],result=dict(receipt_id=r['id'],session_id=b['id'],version=b['version'])))
  if case=='revoke-already-revoked':check('REVOKED_CREDENTIAL_NO_HANDLER_OR_WRITE',phases['revoked']['snapshot']==after and op['again']==dict(code='TemporarilyUnavailable',handler_calls=0,commit='NotAttempted'))
 return dict(schema='DEV10_LIFECYCLE_PRIVATE_OBSERVATIONS_V1',case=case,status='AVAILABLE_LIFECYCLE_OBSERVED_NOT_FULL_QUALIFICATION',runtime_uid=driver['runtime_uid'],setup_checks=setup_fact['checks'],checks=checks,tables=comparison['tables'],criteria='NOT_RUN_PENDING_COMPLETE_NATIVE_CONTRACT',production_ready=False,achieved_level='NONE')
