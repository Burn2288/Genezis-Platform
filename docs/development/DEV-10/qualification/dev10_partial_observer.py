"""S5 operation-specific observer for published establish facades ONLY.
Compares actual complete same-primary rows/wire privately. No full A-S validator.
"""
import sys;sys.dont_write_bytecode=True
from datetime import datetime
import re
from reporting import require
from dev10_private_snapshot import TABLES,compare_private
CASES={'bootstrap-establish':None,'application-establish':None,'bootstrap-extra-uid':'InvalidRequest','application-extra-audience':'InvalidRequest','application-duplicate-key':'InvalidRequest','application-version-mismatch':'NotFound','application-bootstrap-selector':'Forbidden','bootstrap-application-selector':'Forbidden','application-revoked-source':'TemporarilyUnavailable'}
STAGES=['Received','Bounded','Selected','Validated','Admitted','ExecutionEntered','OutputChecked','Released']
class ObservationRejected(ValueError):
 def __init__(self,check):self.check=check;super().__init__('OPERATION_OBSERVER_REJECTED')

def utc(value):
 require(type(value)is str,'NATIVE_TIME');v=datetime.fromisoformat(value.replace('Z','+00:00'));require(v.tzinfo is not None and v.utcoffset().total_seconds()==0,'NATIVE_TIME');return v

def observe_private(case,before,after,driver,wire):
 require(case in CASES,'PARTIAL_CASE');require(driver['runtime_uid']==10001,'RUNTIME_UID');comparison=compare_private(before,after)
 require(all(not before[t]for t in TABLES),'NATIVE_DATABASE_NOT_EMPTY')
 require(driver['case']==case,'NATIVE_CASE_SUBJECT');checks=[]
 def check(name,value):
  if not value:raise ObservationRejected(name)
  checks.append(name)
 if CASES[case]is not None:
  check('DENIAL_CLASS',driver['outcome']=='DENIED'and driver['code']==CASES[case])
  check('NO_HANDLER_COMMIT_DELIVERY',driver['handler_calls']==0 and driver['commit']=='NotAttempted'and driver['delivery_count']==0)
  check('NO_EXECUTION_STAGE','ExecutionEntered'not in driver['stages']and 'OutputChecked'not in driver['stages'])
  check('COMPLETE_PRIVATE_SNAPSHOT_UNCHANGED',comparison['all_tables_equal'])
  check('NO_PRIVATE_WIRE',wire is None)
 else:
  bootstrap=case=='bootstrap-establish'
  check('REGISTRY_CONFIRMED',driver['outcome']=='CONFIRMED'and driver['commit']=='Confirmed'and driver['handler_calls']==1 and driver['code']is None)
  check('SAME_PIPELINE_STAGE_ORDER',driver['stages']==STAGES)
  check('PRIVATE_DELIVERY_PREREQUISITES',driver['delivery_count']==1 and driver['cookie_attributes_checked']is True)
  expected={t:1 for t in TABLES};expected.update(session_refresh_use=0,bootstrap_consume=1 if bootstrap else 0)
  check('EXACT_DURABLE_COUNTS',{t:len(after[t])for t in TABLES}==expected)
  ident=after['internal_identity'][0];binding=after['provider_binding'][0];session=after['session'][0];reservation=after['identity_reservation'][0];receipt=after['session_receipt'][0];audit=after['session_audit'][0]
  check('IDENTITY_ESTABLISHED',ident['state']=='ESTABLISHED'and ident['version']==1 and ident['identity_epoch']==1)
  check('VERIFIED_PROVIDER_JOIN',binding['state']=='VERIFIED'and binding['identity_id']==ident['id']and binding['version']==1 and bool(binding['provider_subject']))
  check('EXACT_RESERVATION_JOIN',reservation['identity_id']==ident['id']and reservation['provider_subject']==binding['provider_subject']and reservation['provider']==binding['provider']and reservation['audience']==binding['audience']and reservation['provenance']=='DEV10_ISOLATED_NONPRODUCTION')
  check('SESSION_IDENTITY_PRIVACY_JOIN',session['subject_id']==ident['id']and session['audience']==binding['audience']and session['identity_epoch']==session['privacy_epoch']==ident['identity_epoch']and session['session_epoch']==session['version']==session['refresh_generation']==1)
  check('NONEMPTY_DISTINCT_PRIVATE_VERIFIERS',bool(session['access_token_hash'])and bool(session['refresh_token_hash'])and session['access_token_hash']!=session['refresh_token_hash']and session['credential_hash_key_version']==1)
  check('BOOTSTRAP_OR_MEMBER_BOUNDARY',(session['state'],session['purpose'],session['authority_class'],session['scope_kind'])==(('BOOTSTRAP','BOOTSTRAP_RESTRICTED','BOOTSTRAP','GLOBAL_OWNER')if bootstrap else('ACTIVE','STANDARD','MEMBER','TENANT')))
  check('SCOPE_JOIN',session['tenant_id']is None and session['global_owner_id']==ident['id']if bootstrap else session['tenant_id']=='dev10.fixture.tenant.a'and session['global_owner_id']is None)
  check('AUDIENCE_CURRENT_LINEAGE',(session['audience_source_kind']=='INDEPENDENT_BOOTSTRAP'and session['audience_binding_id']is None and session['binding_epoch']is None)if bootstrap else(session['audience_source_kind']=='BOT_BINDING'and bool(session['audience_binding_id'])and type(session['binding_epoch'])is int and session['binding_epoch']>0))
  created=utc(session['created_at']);hard=utc(session['hard_expires_at']);activity=utc(session['last_activity_at']);expires=utc(session['expires_at'])
  check('FROZEN_LIFETIMES',(hard-created).total_seconds()==(28800 if bootstrap else 604800)and session['inactivity_seconds']==(900 if bootstrap else 86400)and activity==created and(expires-created).total_seconds()==900 and utc(session['updated_at'])==created)
  operation='dev10.fixture.bootstrap.consume.v1'if bootstrap else'dev10.fixture.session.establish.v1'
  check('RECEIPT_ACTUAL_ROW_JOIN',receipt['operation']==operation and receipt['actor_id']==ident['id']and receipt['session_id']==session['id']and receipt['session_version']==session['version']and receipt['generation']==session['refresh_generation']and receipt['identity_epoch']==ident['identity_epoch'])
  check('RECEIPT_EXACT_RESULT',receipt['result']==dict(session_id=session['id'],version=session['version'],generation=session['refresh_generation']))
  check('MANDATORY_AUDIT_SAME_COMMITTED_ROWS',audit['receipt_id']==receipt['id']and audit['operation']==operation and audit['actor_id']==ident['id']and audit['session_id']==session['id']and audit['session_version']==session['version']and audit['generation']==session['refresh_generation']and audit['event_type']=='dev10.session.mutated.v1')
  check('WIRE_ACTUAL_RECEIPT_SESSION_JOIN',type(wire)is dict and set(wire)=={'request_id','scope_id','result'}and wire['request_id']=='s5-native'and wire['scope_id']==(ident['id']if bootstrap else'dev10.fixture.tenant.a')and wire['result']==dict(receipt_id=receipt['id'],session_id=session['id'],version=session['version']))
  if bootstrap:
   consume=after['bootstrap_consume'][0]
   check('BOOTSTRAP_FINAL_CONSUMPTION_JOIN',consume['identity_id']==ident['id']and consume['identity_epoch']==ident['identity_epoch']and consume['session_id']==session['id']and consume['receipt_id']==receipt['id']and consume['nomination_id']==session['bootstrap_nomination_id']and consume['context_id']==reservation['source_context']and consume['provenance']=='DEV10_ISOLATED_NONPRODUCTION'and re.fullmatch('[0-9a-f]{64}',consume['final_receipt_digest'])is not None)
  else:check('NO_BOOTSTRAP_PROMOTION',session['bootstrap_nomination_id']is None and not after['bootstrap_consume'])
 # Finite fields only. No raw wire, row, ID, subject, verifier, key, credential.
 return dict(schema='DEV10_PARTIAL_NATIVE_FACTS_V2',case=case,status='AVAILABLE_OPERATION_OBSERVED_NOT_FULL_QUALIFICATION',checks=checks,tables=comparison['tables'],criteria_status='NOT_RUN_PENDING_COMPLETE_NATIVE_CONTRACT',production_ready=False,achieved_level='NONE')
