"""Actual PG16.8 ACK-loss tool probe. Operator SQL is NOT a UoW/native acceptance."""
import argparse,json,os,selectors,shutil,subprocess,sys,time
from datetime import datetime,timezone
from pathlib import Path

def main(repo,out):
 sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'));from environment import Environment
 env=Environment(out);result={'kind':'ACTUAL_PG_TLS_ACK_LOSS_TOOL_ONLY_NOT_UOW','source':subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD']).decode().strip(),'tree':subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD^{tree}']).decode().strip(),'status':'PARTIAL','native_calls':0,'started_utc':datetime.now(timezone.utc).isoformat()};holder=client=None
 try:
  env.start();env.sql('dev08-schema',(repo/'docs/development/DEV-08/fixtures/schema.sql').read_bytes())
  env.sql('dev08-commit-barrier',"CREATE FUNCTION public.dev08_fixture_commit_barrier() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(81008001); RETURN NEW; END $$;CREATE CONSTRAINT TRIGGER dev08_commit_barrier AFTER INSERT OR UPDATE ON public.dev08_fixture_record DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.dev08_fixture_commit_barrier();")
  control=env.private/'proxy-control';control.mkdir();proxytools=env.private/'proxy-tools';proxytools.mkdir();proxytools.chmod(0o755);control.chmod(0o777);shutil.copyfile(repo/'docs/development/DEV-08/qualification/dev08_ack_proxy.py',proxytools/'proxy.py');(proxytools/'proxy.py').chmod(0o644)
  state=control/'control.json';report=control/'report.json';state.write_text(json.dumps({'epoch':1,'mode':'pass'}));state.chmod(0o644);proxy=env.run_id+'-proxy';env.containers.append(proxy)
  env.run('dev08-start-proxy',['docker','run','-d','--name',proxy,'--network','container:'+env.pg,'--read-only','--cap-drop','ALL','--user','0:0','--mount','type=bind,src='+str(proxytools)+',dst=/tools,readonly','--mount','type=bind,src='+str(control)+',dst=/control','genezis-dev05-s5-tools:bookworm','python3','/tools/proxy.py','--control','/control/control.json','--report','/control/report.json','--seconds','75'])
  def wait(fn,seconds=15):
   until=time.monotonic()+seconds
   while time.monotonic()<until:
    if fn():return
    time.sleep(.025)
   raise RuntimeError('BOUNDED_OBSERVATION_TIMEOUT')
  wait(lambda:report.exists()and json.loads(report.read_bytes())['status']=='LISTENING')
  holder=subprocess.Popen(['docker','exec','-i',env.pg,'psql','-X','--no-psqlrc','-U','postgres','-d','synthetic','-At'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  holder.stdin.write("BEGIN;SELECT pg_advisory_xact_lock(81008001);\n\\echo LOCK_HELD\n");holder.stdin.flush();selector=selectors.DefaultSelector();selector.register(holder.stdout,selectors.EVENT_READ);seen=[];until=time.monotonic()+15
  # Read non-buffered kernel bytes; TextIO.readline can hide subsequent lines from select.
  raw=b''
  while b'LOCK_HELD'not in raw:
   assert time.monotonic()<until
   if selector.select(.1):raw+=os.read(holder.stdout.fileno(),4096)
  env.guard.persist(env.out/'holder-start.stdout.txt',raw)
  argv=['docker','exec','-i',env.pg,'sh','-c','export PGPASSWORD PGAPPNAME; PGPASSWORD=$(cat /private/admin-password); PGAPPNAME=dev08-proxy-smoke; exec psql -X --no-psqlrc -v ON_ERROR_STOP=1 -v VERBOSITY=sqlstate -U postgres "host=dev07-s1-db port=6543 dbname=synthetic sslmode=verify-full sslrootcert=/private/ca.pem" -At']
  client=subprocess.Popen(argv,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
  client.stdin.write(b"BEGIN;\nINSERT INTO public.dev08_fixture_record(scope_kind,scope_id,record_id,version,payload_sha256) VALUES('TENANT','fixture-tenant-a','proxy-probe',1,repeat('a',64));\nCOMMIT;\n");client.stdin.close()
  observations=[]
  def waiting():
   p=subprocess.run(['docker','exec',env.pg,'psql','-X','-U','postgres','-d','synthetic','-At','-c',"SELECT pid,wait_event,state,query='COMMIT;' FROM pg_stat_activity WHERE application_name='dev08-proxy-smoke';"],capture_output=True);observations.append({'exit':p.returncode,'stdout':p.stdout.decode()});return p.returncode==0 and b'|advisory|active|t'in p.stdout
  wait(waiting);assert client.poll()is None
  state.write_text(json.dumps({'epoch':2,'mode':'hold'}));wait(lambda:json.loads(report.read_bytes())['control_epoch']==2)
  env.guard.persist(env.out/'proxy-held-before-release.json',report.read_bytes())
  holder.stdin.write('COMMIT;\n\\q\n');holder.stdin.flush();holder.stdin.close();holder.wait(timeout=10);assert holder.returncode==0
  env.guard.persist(env.out/'holder-finish.stdout.txt',holder.stdout.read().encode());env.guard.persist(env.out/'holder.stderr.txt',holder.stderr.read().encode())
  durable=env.sql('dev08-durable-after-release',"SELECT scope_kind,scope_id,record_id,version,payload_sha256 FROM public.dev08_fixture_record;");assert durable.strip()==b'TENANT|fixture-tenant-a|proxy-probe|1|'+b'a'*64
  wait(lambda:json.loads(report.read_bytes())['held_bytes']>0);assert client.poll()is None
  env.guard.persist(env.out/'proxy-held-after-durable.json',report.read_bytes());state.write_text(json.dumps({'epoch':3,'mode':'drop'}));client.wait(timeout=10);stdout=client.stdout.read();stderr=client.stderr.read();env.guard.persist(env.out/'client.stdout.txt',stdout);env.guard.persist(env.out/'client.stderr.txt',stderr);assert client.returncode!=0 and b'COMMIT\n'not in stdout
  after=env.sql('dev08-durable-after-client-error',"SELECT scope_kind,scope_id,record_id,version,payload_sha256 FROM public.dev08_fixture_record;");assert after==durable
  state.write_text(json.dumps({'epoch':4,'mode':'stop'}));wait(lambda:json.loads(report.read_bytes())['status']=='STOPPED');env.guard.persist(env.out/'PROXY_REPORT.json',report.read_bytes());env.guard.persist(env.out/'BARRIER_OBSERVATIONS.json',(json.dumps(observations,indent=2)+'\n').encode());result.update(status='REAL_COMMIT_ACK_WITHHELD_DURABLE_ROW_CLIENT_FAILED',client_actual_exit=client.returncode,client_argv=argv,durable_commit_observed_before_drop=True)
 except Exception:
  if 'proxy'in locals():env.run('dev08-proxy-failure-log',['docker','logs',proxy],expected=(0,))
  raise
 finally:
  for process in [holder,client]:
   if process is not None and process.poll()is None:process.kill();process.wait(timeout=10)
  try:env.cleanup()
  finally:result.update(steps=env.steps,finished_utc=datetime.now(timezone.utc).isoformat());env.guard.persist(env.out/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode())
 print(result['status']);return result['status']!='REAL_COMMIT_ACK_WITHHELD_DURABLE_ROW_CLIENT_FAILED'
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();raise SystemExit(main(a.repo.resolve(),a.output))
