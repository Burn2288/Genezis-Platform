"""Explicit finite S5 PG execution for AVAILABLE facades, never full qualification.
Private provisioning values, complete snapshots and raw response stay outside output.
"""
import sys;sys.dont_write_bytecode=True
import argparse,json,os,re,secrets,shutil,subprocess,tempfile,time,uuid,hashlib
from pathlib import Path
from reporting import require,encoded,Guard,digest,regular_bytes
from dev10_source import clean,head,tree,ROOT
from dev10_private_snapshot import TABLES,capture,compare_private
from dev10_partial_observer import CASES,observe_private,ObservationRejected
from dev10_lifecycle import LIFECYCLE,FAULTS,EXPIRED_SQL,observe_lifecycle
from dev10_refresh import REFRESH,REFRESH_FAULTS,observe_refresh
from dev10_binding_observer import BINDING_CASES,SUBJECT_CASES,observe_binding
from dev10_ack_fault import ACK_CASES,AckFault,IMAGE as ACK_IMAGE,DEPENDENCY as ACK_DEPENDENCY,observe_ack_loss
ALL_CASES=set(CASES)|set(LIFECYCLE)|set(REFRESH)|BINDING_CASES|SUBJECT_CASES|ACK_CASES
PG_IMAGE='postgres:16.8-alpine'
PROBE_IMAGE='debian:trixie-slim'

def run(repo,binary,build_record,case,output):
 require(case in ALL_CASES,'PARTIAL_CASE');source=head(repo);clean(repo,source)
 schema=regular_bytes(repo,ROOT+'migrations/001_isolated_identity_session.sql');require(set(re.findall(rb'CREATE TABLE dev10_identity\.([a-z_]+)',schema))=={t.encode()for t in TABLES},'SNAPSHOT_INCOMPLETE_SCHEMA')
 build=json.loads(build_record.read_bytes());require(build['actual_exit']==0,'BUILD_FAILED')
 actual_binary=digest(binary.read_bytes());require(any(v['sha256']==actual_binary for v in build['binaries']),'BINARY_CHANGED')
 for p,h in build['pins'].items():require(digest(regular_bytes(repo,p))==h,'BUILD_INPUT_CHANGED')
 for p in ('Cargo.toml','Cargo.lock'):
  old=subprocess.check_output(['git','-C',str(repo),'show',build['source']+':'+p]);require(regular_bytes(repo,p)==old,'BUILD_METADATA_CHANGED')
 require(not output.exists()and not output.is_symlink(),'OUTPUT_EXISTS');output.mkdir(parents=True)
 guard=Guard();records=[];containers=[];net=None;failed=None;primary_exit=None;current='preflight';ack=None
 private=tempfile.TemporaryDirectory(prefix='s5-dev10-private-');cp=Path(private.name);suffix=uuid.uuid4().hex[:8];pg='s5-dev10-pg-'+suffix;probe='s5-dev10-probe-'+suffix
 def persist(p,value):guard.persist(output/p,encoded(value))
 def command(step,argv,data=None,check=True,public=False):
  nonlocal current
  current=step
  p=subprocess.run(argv,input=data,capture_output=True,timeout=180)
  records.append(dict(step=step,argv=argv,actual_exit=p.returncode,stdout_sha256=digest(p.stdout),stderr_sha256=digest(p.stderr)))
  if public:
   guard.persist(output/(step+'.stdout.txt'),p.stdout);guard.persist(output/(step+'.stderr.txt'),p.stderr)
  if check:require(p.returncode==0,'NATIVE_COMMAND_FAILED')
  return p
 try:
  images={name:command('image-pin',['docker','image','inspect',name,'--format','{{.Id}}']).stdout.decode().strip()for name in((PG_IMAGE,PROBE_IMAGE,ACK_IMAGE)if case in ACK_CASES else(PG_IMAGE,PROBE_IMAGE))}
  persist('SUBJECT.json',dict(schema='DEV10_PARTIAL_NATIVE_SUBJECT_V1',case=case,execution_source=source,execution_tree=tree(repo,source),binary_sha256=actual_binary,binary_build_source=build['source'],binary_build_tree=build['tree'],build_record_sha256=digest(build_record.read_bytes()),rust_input_pins_verified=len(build['pins']),images=images,program_sha256={p.name:digest(p.read_bytes())for p in Path(__file__).parent.glob('*.py')},schema_sha256=digest(regular_bytes(repo,ROOT+'migrations/001_isolated_identity_session.sql')),native_contract='PARTIAL_NOT_FROZEN',achieved_level='NONE',production_ready=False))
  command('ca-generate',['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(cp/'ca.key'),'-out',str(cp/'ca.crt'),'-days','1','-subj','/CN=S5 synthetic CA'])
  command('leaf-generate',['openssl','req','-newkey','rsa:2048','-nodes','-keyout',str(cp/'server.key'),'-out',str(cp/'server.csr'),'-subj','/CN=dev10-s4-db'])
  (cp/'ext').write_text('subjectAltName=DNS:dev10-s4-db\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n')
  command('leaf-sign',['openssl','x509','-req','-in',str(cp/'server.csr'),'-CA',str(cp/'ca.crt'),'-CAkey',str(cp/'ca.key'),'-CAcreateserial','-out',str(cp/'server.crt'),'-days','1','-extfile',str(cp/'ext')])
  net='s5-dev10-'+suffix;command('network-create',['docker','network','create','--internal',net])
  containers.append(pg);command('pg-create',['docker','create','--name',pg,'--network',net,'--network-alias','dev10-s4-db','--tmpfs','/var/lib/postgresql/data','-e','POSTGRES_HOST_AUTH_METHOD=trust',PG_IMAGE,'sh','-c','chown postgres:postgres /tmp/server.key /tmp/server.crt; chmod 600 /tmp/server.key; exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key'])
  for name in ('server.key','server.crt'):command('pg-copy-'+name,['docker','cp',str(cp/name),pg+':/tmp/'+name])
  command('pg-start',['docker','start',pg])
  until=time.monotonic()+30
  while True:
   p=command('tcp-ready',['docker','exec',pg,'pg_isready','-h','127.0.0.1','-U','postgres'],check=False)
   if p.returncode==0:break
   require(time.monotonic()<until,'PG_NOT_READY');time.sleep(.2)
  command('schema',['docker','exec','-i',pg,'psql','-h','127.0.0.1','-U','postgres','-X','-v','ON_ERROR_STOP=1','-At'],regular_bytes(repo,ROOT+'migrations/001_isolated_identity_session.sql'))
  before=capture(pg)
  # Actual ephemeral values only in private files, never public argv/record/stdout.
  secretroot=cp/'secrets';(secretroot/'database').mkdir(parents=True);(secretroot/'dev10_session_mac').mkdir()
  (secretroot/'database/1').write_text('postgresql://postgres:'+secrets.token_urlsafe(24)+'@dev10-s4-db:5432/postgres')
  (secretroot/'database_proxy').mkdir();(secretroot/'database_proxy/1').write_text('postgresql://postgres:'+secrets.token_urlsafe(24)+'@dev10-s4-db:6543/postgres')
  import base64
  (secretroot/'dev10_session_mac/1').write_bytes(base64.urlsafe_b64encode(secrets.token_bytes(32)).rstrip(b'='))
  for name in ('database','database_proxy','dev10_session_mac'):guard.register((secretroot/name/'1').read_bytes())
  # Start with stdin attached so provisioning happens AFTER tmpfs mount. The
  # private script bytes (with ephemeral values) never appear in public argv.
  script="mkdir -p /run/dev10-secrets/database /run/dev10-secrets/database_proxy /run/dev10-secrets/dev10_session_mac; "
  for name in ('database','database_proxy','dev10_session_mac'):
   value=(secretroot/name/'1').read_text();require("'"not in value,'PRIVATE_CODEC')
   script+="printf %s '"+value+"' > /run/dev10-secrets/"+name+"/1; "
  script+='chown -R 10001:10001 /run/dev10-secrets /private; chmod 755 /run/dev10-secrets; chmod 700 /run/dev10-secrets/database /run/dev10-secrets/database_proxy /run/dev10-secrets/dev10_session_mac /private; chmod 600 /run/dev10-secrets/database/1 /run/dev10-secrets/database_proxy/1 /run/dev10-secrets/dev10_session_mac/1; chmod 644 /ca.crt'
  containers.append(probe);command('probe-create',['docker','create','-i','--name',probe,'--network',net,'--tmpfs','/run/dev10-secrets','--tmpfs','/private:mode=0700','-e','DEV10_CASE='+case,PROBE_IMAGE,'sh','-c','sleep 300'])
  command('binary-copy',['docker','cp',str(binary),probe+':/probe']);command('ca-copy',['docker','cp',str(cp/'ca.crt'),probe+':/ca.crt'])
  command('probe-start',['docker','start',probe])
  command('private-provision',['docker','exec','-i',probe,'sh','-s'],data=script.encode())
  argv=['docker','exec','--user','10001:10001',probe,'/probe','--exact','dev10_identity_real','--ignored','--nocapture','--test-threads=1']
  phases={};seen=set();process=subprocess.Popen(argv,stdout=subprocess.PIPE,stderr=subprocess.PIPE);deadline=time.monotonic()+120
  probe_error=None
  try:
   while process.poll()is None:
    require(time.monotonic()<deadline,'PROBE_TIMEOUT')
    phase=command('private-phase-read',['docker','exec',probe,'cat','/private/phase'],check=False)
    if phase.returncode==0:
     name=phase.stdout.decode();require(name in {'setup','revoked','refreshed'},'UNKNOWN_PHASE')
     if name not in seen:
      seen.add(name);snap=capture(pg);wire=json.loads(command('private-phase-wire-read',['docker','exec',probe,'cat','/private/'+name+'-wire.json']).stdout)
      phases[name]=dict(snapshot=snap,wire=wire,operation_baseline=snap)
      psql=['docker','exec','-i',pg,'psql','-h','127.0.0.1','-U','postgres','-X','-v','ON_ERROR_STOP=1','-At']
      if(name=='setup'and case=='revoke-expired-access')or(name=='refreshed'and case in {'refresh-expired-access-reuse','refresh-expired-access-forged-old'}):
       clock_rows=command('shorten-access-private-fixture',psql,EXPIRED_SQL.encode()).stdout.decode().splitlines();require(len(clock_rows)==2 and clock_rows[1]=='UPDATE 1','EXPIRY_CLOCK_SHAPE');phases[name]['expiry_clock']=clock_rows[0];phases[name]['operation_baseline']=capture(pg)
      if name=='setup'and case in FAULTS:command('install-real-transaction-fault',psql,FAULTS[case].encode())
      if name=='setup'and case in REFRESH_FAULTS:command('install-real-refresh-fault',psql,REFRESH_FAULTS[case].encode())
      if name=='refreshed'and case=='refresh-new-access-audit-rollback':command('install-real-access-audit-fault',psql,FAULTS['revoke-audit-failure'].encode())
      if name=='setup'and case in ACK_CASES:ack=AckFault(repo,pg,cp,containers,command,case)
      command('private-phase-ack',['docker','exec',probe,'sh','-c','printf %s '+name+' > /private/ack'])
    if ack is not None:ack.tick(process)
    time.sleep(.05)
  except Exception as e:probe_error=e
  finally:
   if process.poll()is None:process.terminate()
   stdout,stderr=process.communicate(timeout=10)
  primary_exit=process.returncode;records.append(dict(step='probe',argv=argv,actual_exit=primary_exit,stdout_sha256=digest(stdout),stderr_sha256=digest(stderr)))
  guard.persist(output/'probe.stdout.txt',stdout);guard.persist(output/'probe.stderr.txt',stderr)
  if probe_error is not None:failed=dict(step='probe-orchestration',error_class=type(probe_error).__name__,actual_exit=primary_exit)
  after=capture(pg)
  diagnostic=command('fixed-failure-observation-read',['docker','exec',probe,'cat','/private/failed-observation.json'],check=False)
  if diagnostic.returncode!=0:persist('ACTUAL_REFUSAL_FACTS.json',None)
  if diagnostic.returncode==0:
   value=json.loads(diagnostic.stdout);require(set(value)=={'code','handler_calls','commit'}and value['code']in {'InvalidRequest','NotFound','Forbidden','TemporarilyUnavailable','VersionConflict','IdempotencyConflict','AuditUnavailable'}and type(value['handler_calls'])is int and value['handler_calls']in (0,1)and value['commit']in {'NotAttempted','Confirmed','NotConfirmed','Rejected'},'BOUNDED_FAILURE_FACTS');persist('ACTUAL_REFUSAL_FACTS.json',value)
  current='probe'
  if primary_exit!=0:persist('FAILURE_PHASE_COMPARISONS.json',{name:compare_private(phase['operation_baseline'],after)for name,phase in phases.items()})
  require(re.search(rb'test result: ok\. 1 passed; 0 failed; 0 ignored;',stdout)is not None,'NOT_EXACTLY_ONE_ACTUAL_TEST')
  persist('SNAPSHOT_COMPARISON.json',compare_private(before,after))
  if probe_error is not None:raise probe_error
  require(primary_exit==0,'NATIVE_TEST_FAILED')
  driver=json.loads(command('facts-private-read',['docker','exec',probe,'cat','/private/driver-facts.json']).stdout);wire=None
  if case in BINDING_CASES or case in LIFECYCLE or case in REFRESH or(case in CASES and CASES[case]is None):
   wire=json.loads(command('wire-private-read',['docker','exec',probe,'cat','/private/response.json']).stdout)
  if ack is not None:persist('ACK_FAULT_FACTS.json',ack.facts())
  current='operation-observer'
  facts=observe_ack_loss(case,before,after,driver,wire,phases,ack)if case in ACK_CASES else observe_binding(case,before,after,driver,wire,phases)if case in BINDING_CASES|SUBJECT_CASES else observe_refresh(case,before,after,driver,wire,phases)if case in REFRESH else observe_lifecycle(case,before,after,driver,wire,phases)if case in LIFECYCLE else observe_private(case,before,after,driver,wire);persist('FACTS.json',facts)
 except Exception as e:
  if failed is None:failed=dict(step=current,error_class=type(e).__name__,actual_exit=primary_exit)
  if isinstance(e,ObservationRejected):failed['fixed_observation_check']=e.check
 finally:
  cleanup_ok=True
  if ack is not None:
   try:ack.close()
   except Exception:cleanup_ok=False
  for name in reversed(containers):
   try:cleanup_ok=command('remove-container',['docker','rm','-f','-v',name],check=False).returncode==0 and cleanup_ok
   except Exception:cleanup_ok=False
  if net is not None:
   try:cleanup_ok=command('remove-network',['docker','network','rm',net],check=False).returncode==0 and cleanup_ok
   except Exception:cleanup_ok=False
  private.cleanup()
  # Exact resource-name absence checks after attempted deletion.
  for name in containers:
   try:cleanup_ok=command('container-absent',['docker','inspect',name],check=False).returncode!=0 and cleanup_ok
   except Exception:cleanup_ok=False
  if net is not None:
   try:cleanup_ok=command('network-absent',['docker','network','inspect',net],check=False).returncode!=0 and cleanup_ok
   except Exception:cleanup_ok=False
  cleanup_ok=cleanup_ok and not cp.exists();persist('CLEANUP.json',dict(status='CLEANUP_COMPLETE'if cleanup_ok else'CLEANUP_INCOMPLETE',containers_absent=cleanup_ok,private_directory_absent=not cp.exists(),network_absent=cleanup_ok,no_host_port=True))
  if not cleanup_ok and failed is None:failed=dict(step='cleanup',error_class='CleanupIncomplete',actual_exit=None)
  persist('commands.json',records)
  persist('RESULT.json',dict(schema='DEV10_PARTIAL_NATIVE_RESULT_V1',status='FAILED'if failed else'AVAILABLE_CASE_OBSERVED_NOT_FULL_QUALIFICATION',case=case,execution_source=source,execution_tree=tree(repo,source),failure=failed,probe_actual_exit=primary_exit,criteria={ 'DEV10-'+g:'NOT_RUN'for g in 'ABCDEFGHIJKLMNOPQRS'},ready=False,production_ready=False,achieved_level='NONE'))
 return 1 if failed else 0
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binary','build-record','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--case',choices=sorted(ALL_CASES),required=True);p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 try:require(a.qualification_authorized,'NOT_AUTHORIZED');code=run(a.repo.resolve(),a.binary,a.build_record,a.case,a.output)
 except Exception as e:print(json.dumps(dict(status='PARTIAL_NATIVE_REJECTED',error_class=type(e).__name__,product_execution='NOT_RUN')));code=1
 raise SystemExit(code)
