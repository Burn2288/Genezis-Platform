"""New finite post-COMMIT revoke barrier: real durable commit, then release ACK. No old callable replacement."""
import sys;sys.dont_write_bytecode=True
import json,os,selectors,shutil,subprocess,time
from pathlib import Path
from dev08_observer import snapshot_sql,decode
class ConfirmedFault:
 def __init__(self,env,tools,image,folder):
  self.env=env;self.folder=folder;self.tools=tools;self.holder=None;self.proxy=env.run_id+'-confirmed-proxy';self.control=env.private/'confirmed-control';self.control.mkdir();self.control.chmod(0o777);self.state=self.control/'control.json';self.report=self.control/'report.json';self.state.write_text(json.dumps({'epoch':1,'mode':'pass'}));self.state.chmod(0o644)
  env.sql('confirmed-install-barrier',"CREATE OR REPLACE FUNCTION public.dev08_fixture_commit_barrier() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(81008001); RETURN NEW; END $$;CREATE CONSTRAINT TRIGGER dev08_commit_barrier AFTER INSERT OR UPDATE ON public.dev08_fixture_record DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.dev08_fixture_commit_barrier();")
  env.containers.append(self.proxy);env.run('confirmed-start-proxy',['docker','run','-d','--name',self.proxy,'--network','container:'+env.pg,'--read-only','--cap-drop','ALL','--user','0:0','--mount','type=bind,src='+str(tools)+',dst=/tools,readonly','--mount','type=bind,src='+str(self.control)+',dst=/control',image,'python3','/tools/ack_proxy.py','--control','/control/control.json','--report','/control/report.json','--seconds','75']);self.wait(lambda:self.report.exists()and self.read()['status']=='LISTENING')
  self.holder=subprocess.Popen(['docker','exec','-i',env.pg,'psql','-X','--no-psqlrc','-U','postgres','-d','synthetic','-At'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
  self.holder.stdin.write(b"BEGIN;SELECT pg_advisory_xact_lock(81008001);\n\\echo LOCK_HELD\n");self.holder.stdin.flush();s=selectors.DefaultSelector();s.register(self.holder.stdout,selectors.EVENT_READ);raw=b'';until=time.monotonic()+15
  while b'LOCK_HELD'not in raw:
   assert time.monotonic()<until
   if s.select(.05):raw+=os.read(self.holder.stdout.fileno(),4096)
  env.guard.persist(folder/'ack-lock-held.txt',raw)
 def wait(self,fn):
  until=time.monotonic()+20
  while time.monotonic()<until:
   if fn():return
   time.sleep(.025)
  raise RuntimeError('BOUNDED_ACK_FAULT_TIMEOUT')
 def read(self):return json.loads(self.report.read_bytes())
 def finish(self,native):
  env=self.env;observations=[]
  argv=['docker','exec',env.pg,'psql','-X','-U','postgres','-d','synthetic','-At','-c',"SELECT pid,wait_event,state,btrim(query)='COMMIT' FROM pg_stat_activity WHERE application_name='genezis-core' AND wait_event='advisory';"]
  def waiting():
   p=subprocess.run(argv,capture_output=True);observations.append({'argv':argv,'actual_exit':p.returncode,'stdout':p.stdout.decode()});return p.returncode==0 and b'|advisory|active|t'in p.stdout
  self.wait(waiting);assert native.poll()is None
  self.state.write_text(json.dumps({'epoch':2,'mode':'hold'}));self.wait(lambda:self.read()['control_epoch']==2);env.guard.persist(self.folder/'ack-held-before-release.json',self.report.read_bytes())
  self.holder.stdin.write(b'COMMIT;\n\\q\n');self.holder.stdin.flush();self.holder.stdin.close();self.holder.wait(timeout=10);assert self.holder.returncode==0
  env.guard.persist(self.folder/'ack-holder.stdout.txt',self.holder.stdout.read());env.guard.persist(self.folder/'ack-holder.stderr.txt',self.holder.stderr.read())
  raw=env.sql('confirmed-durable-before-release',snapshot_sql());snap=decode(raw);assert len(snap['tables']['idempotency_record'])==1 and snap['tables']['idempotency_record'][0]['state']=='COMMITTED'
  env.guard.persist(self.folder/'ack-durable-before-release.json',raw);self.wait(lambda:self.read()['held_bytes']>0);assert native.poll()is None
  env.guard.persist(self.folder/'ack-held-after-durable.json',self.report.read_bytes());env.guard.persist(self.folder/'ack-barrier-observations.json',(json.dumps(observations,indent=2)+'\n').encode());revoke=self.tools/'control/revoke';revoke.write_text('REVOKE\n');revoke.chmod(0o644)
  name=native.args[native.args.index('--name')+1];ready=self.control/'revoked.ready'
  def revoked():
   p=subprocess.run(['docker','cp',name+':/evidence/revoked.ready',str(ready)],capture_output=True)
   return p.returncode==0 and ready.read_bytes()==b'REVOKED\n'
  self.wait(revoked);assert native.poll()is None
  env.guard.persist(self.folder/'source-revoked-before-ack.txt',ready.read_bytes())
  self.state.write_text(json.dumps({'epoch':3,'mode':'pass'}));self.wait(lambda:self.read()['control_epoch']==3)
  env.guard.persist(self.folder/'ack-released-after-source-revoke.json',self.report.read_bytes())
 def close(self):
  if self.holder is not None and self.holder.poll()is None:self.holder.kill();self.holder.wait(timeout=10)
  if self.report.exists():
   self.state.write_text(json.dumps({'epoch':4,'mode':'stop'}));self.wait(lambda:self.read()['status']=='STOPPED');self.env.guard.persist(self.folder/'ack-proxy-report.json',self.report.read_bytes())
  self.env.run('confirmed-remove-proxy',['docker','rm','-f',self.proxy]);self.env.containers.remove(self.proxy)
