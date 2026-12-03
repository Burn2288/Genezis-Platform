"""Real deferred COMMIT barrier + byte-identical H9 opaque TLS relay dependency.
No fake transaction errors, TLS termination, SQL/credential/packet persistence.
"""
import sys;sys.dont_write_bytecode=True
import json,os,selectors,subprocess,time
from reporting import require,encoded,digest,regular_bytes
from dev10_source import git,H9
from dev10_private_snapshot import capture
ACK_CASES={'revoke-lost-ack','refresh-lost-ack'}
IMAGE='genezis-dev05-s5-tools:bookworm'
DEPENDENCY='docs/development/DEV-08/qualification/dev08_ack_proxy.py'

class AckFault:
 def __init__(self,repo,pg,private,containers,command,case):
  self.pg=pg;self.command=command;self.released=False;self.done=False;self.durable=None;self.holder=None;self.proxy=pg+'-ack';self.folder=private/'ack-control';self.folder.mkdir();self.folder.chmod(0o777);self.state=self.folder/'control.json';self.report=self.folder/'report.json';self.set_state(1,'pass')
  raw=regular_bytes(repo,DEPENDENCY);require(raw==git(repo,'show',H9+':'+DEPENDENCY),'CHANGED_ACK_DEPENDENCY');script=private/'ack-proxy.py';script.write_bytes(raw);script.chmod(0o644);self.dependency_sha256=digest(raw)
  self.psql=['docker','exec','-i',pg,'psql','-h','127.0.0.1','-X','-U','postgres','-At','-v','ON_ERROR_STOP=1']
  operation='dev10.fixture.session.refresh.v1'if case=='refresh-lost-ack'else'dev10.fixture.session.revoke.v1'
  sql="CREATE FUNCTION dev10_identity.s5_ack_barrier() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.operation='"+operation+"' THEN PERFORM pg_advisory_xact_lock(91010001); END IF; RETURN NEW; END $$;CREATE CONSTRAINT TRIGGER s5_ack_barrier AFTER INSERT ON dev10_identity.session_audit DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION dev10_identity.s5_ack_barrier();"
  command('ack-install-real-deferred-barrier',self.psql,sql.encode())
  containers.append(self.proxy);command('ack-start-opaque-relay',['docker','run','-d','--name',self.proxy,'--network','container:'+pg,'--read-only','--cap-drop','ALL','--user','0:0','--mount','type=bind,src='+str(script)+',dst=/tools/proxy.py,readonly','--mount','type=bind,src='+str(self.folder)+',dst=/control',IMAGE,'python3','/tools/proxy.py','--control','/control/control.json','--report','/control/report.json','--seconds','75'])
  self.wait(lambda:self.report.exists()and self.read()['status']=='LISTENING')
  self.holder=subprocess.Popen(self.psql,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
  self.holder.stdin.write(b'BEGIN;SELECT pg_advisory_xact_lock(91010001);\n\\echo LOCK_HELD\n');self.holder.stdin.flush()
  sel=selectors.DefaultSelector();sel.register(self.holder.stdout,selectors.EVENT_READ);seen=b'';until=time.monotonic()+15
  try:
   while b'LOCK_HELD'not in seen:
    require(time.monotonic()<until,'ACK_HOLDER_TIMEOUT')
    if sel.select(.05):seen+=os.read(self.holder.stdout.fileno(),4096)
  finally:sel.close()
  self.holder_confirmed=True
 def set_state(self,epoch,mode):
  temp=self.folder/'state.tmp';temp.write_bytes(encoded(dict(epoch=epoch,mode=mode)));temp.chmod(0o644);temp.replace(self.state)
 def read(self):require(self.report.stat().st_size<8192,'ACK_REPORT_BUDGET');return json.loads(self.report.read_bytes())
 def wait(self,fn):
  until=time.monotonic()+15
  while not fn():require(time.monotonic()<until,'ACK_BOUNDED_TIMEOUT');time.sleep(.025)
 def tick(self,process):
  if self.done:return
  query=b"SELECT count(*) FROM pg_stat_activity WHERE application_name='genezis-core' AND wait_event='advisory' AND state='active' AND btrim(query) IN ('COMMIT','COMMIT;');"
  p=self.command('ack-observe-real-waiting-commit',self.psql,query)
  if p.stdout.strip()!=b'1':return
  require(process.poll()is None,'ACK_PROBE_EXITED_EARLY');self.waiting_commit=True
  self.set_state(2,'hold');self.wait(lambda:self.read()['control_epoch']==2 and self.read()['mode']=='hold')
  self.holder.stdin.write(b'COMMIT;\n\\q\n');self.holder.stdin.flush();self.holder.stdin.close();self.holder.wait(timeout=10);require(self.holder.returncode==0,'ACK_BARRIER_RELEASE');self.released=True
  def durable():
   snapshot=capture(self.pg)
   if len(snapshot['session'])==1 and snapshot['session'][0]['version']==2 and len(snapshot['session_receipt'])==2 and len(snapshot['session_audit'])==2:self.durable=snapshot;return True
   return False
  self.wait(durable);self.wait(lambda:self.read()['held_bytes']>0);require(process.poll()is None,'ACK_NOT_HELD_UNTIL_DURABLE');self.before_drop=self.read();self.set_state(3,'drop');self.done=True
 def facts(self):
  require(self.done and self.durable is not None,'ACK_NOT_OBSERVED')
  return dict(kind='REAL_SESSION_COMMIT_ACK_WITHHELD_AFTER_DURABILITY',dependency=DEPENDENCY,dependency_sha256=self.dependency_sha256,actual_commit_advisory_wait=True,holder_released=self.released,server_durable_before_drop=True,probe_live_before_drop=True,opaque_tls=True,packet_buffers_persisted=False,relay=self.before_drop)
 def close(self):
  if self.holder is not None:
   if self.holder.poll()is None:
    try:self.holder.stdin.write(b'ROLLBACK;\n\\q\n');self.holder.stdin.flush();self.holder.stdin.close();self.holder.wait(timeout=5)
    except Exception:self.holder.kill();self.holder.wait(timeout=5)
  if self.report.exists():self.set_state(4,'stop');self.wait(lambda:self.read()['status']=='STOPPED')

def observe_ack_loss(case,before,after,driver,wire,phases,ack):
 from dev10_partial_observer import observe_private,ObservationRejected,utc
 from dev10_private_snapshot import TABLES,compare_private
 checks=[]
 def check(name,value):
  if not value:raise ObservationRejected(name)
  checks.append(name)
 check('ACTUAL_UID_CASE',driver['case']==case and driver['runtime_uid']==10001)
 setup=phases['setup']['snapshot'];setup_fact=observe_private('application-establish',before,setup,driver['setup'],phases['setup']['wire']);op=driver['operation']
 check('ACTUAL_UNCERTAIN_NO_DELIVERY',op['outcome']=='DENIED'and op['code']=='TemporarilyUnavailable'and op['handler_calls']==1 and op['commit']=='NotConfirmed'and op['delivery_count']==0 and wire is None)
 evidence=ack.facts();check('REAL_COMMIT_DURABILITY_BEFORE_ACK_DROP',evidence['server_durable_before_drop']and evidence['probe_live_before_drop']and evidence['relay']['held_bytes']>0 and ack.durable==after)
 for table in ('internal_identity','provider_binding','identity_reservation','bootstrap_consume'):check('NO_UNRELATED_MUTATION_'+table,setup[table]==after[table])
 a,b=setup['session'][0],after['session'][0];refresh=case=='refresh-lost-ack';allowed={'version','updated_at','expires_at','refresh_generation','access_token_hash','refresh_token_hash'}if refresh else{'version','session_epoch','state','updated_at'}
 check('ATOMIC_ACTUAL_SESSION_CHANGE',b['version']==2 and set(a)==set(b)and all(a[k]==b[k]for k in a if k not in allowed))
 if refresh:
  from datetime import timedelta
  check('ACTUAL_ROTATED_WITHOUT_DELIVERY',b['state']=='ACTIVE'and b['refresh_generation']==2 and b['access_token_hash']!=a['access_token_hash']and b['refresh_token_hash']!=a['refresh_token_hash']and utc(b['expires_at'])==min(utc(b['updated_at'])+timedelta(seconds=900),utc(b['hard_expires_at']),utc(b['last_activity_at'])+timedelta(seconds=b['inactivity_seconds']))and len(after['session_refresh_use'])==1)
  h=after['session_refresh_use'][0];check('ACTUAL_CONSUMED_LEDGER',h['generation']==1 and h['result_generation']==2 and h['session_id']==b['id']and h['token_hash']==a['refresh_token_hash']and utc(h['expires_at'])==utc(a['hard_expires_at'])+timedelta(days=7))
 else:check('ACTUAL_REVOKED_WITHOUT_ROLLBACK_CLAIM',b['state']=='REVOKED'and b['session_epoch']==2 and after['session_refresh_use']==setup['session_refresh_use'])
 for table in ('session_receipt','session_audit'):check('EXACT_NEW_'+table,len(after[table])==2 and all(r in after[table]for r in setup[table]))
 r=[r for r in after['session_receipt']if r not in setup['session_receipt']][0];z=[r for r in after['session_audit']if r not in setup['session_audit']][0];operation='dev10.fixture.session.refresh.v1'if refresh else'dev10.fixture.session.revoke.v1'
 check('ACTUAL_DURABLE_RECEIPT_AUDIT_JOIN',r['operation']==operation and r['actor_id']==b['subject_id']and r['session_id']==b['id']and r['session_version']==2 and r['generation']==b['refresh_generation']and r['identity_epoch']==b['identity_epoch']and z['receipt_id']==r['id']and all(z[k]==r[k]for k in ('operation','actor_id','session_id','session_version','generation'))and z['event_type']=='dev10.session.mutated.v1')
 return dict(schema='DEV10_ACTUAL_LOST_ACK_OBSERVATIONS_V1',case=case,status='ACTUAL_DURABLE_SESSION_WITH_UNCONFIRMED_CLIENT_NO_DELIVERY',checks=checks,setup_checks=setup_fact['checks'],tables=compare_private(setup,after)['tables'],criteria='NOT_RUN_PENDING_COMPLETE_NATIVE_CONTRACT',achieved_level='NONE',production_ready=False)
