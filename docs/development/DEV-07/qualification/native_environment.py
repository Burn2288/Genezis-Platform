"""Disposable trusted host provisioning; never imported by product code."""
import argparse,json,os,re,subprocess
from pathlib import Path
ROOT=Path('/run/dev07/secrets')
def provision():
 from custody import provision as install,CONTEXT,wire,put
 material=json.loads(Path('/tools/material.json').read_bytes());spec=json.loads(Path('/tools/spec.json').read_bytes());variant=spec.get('release_variant','normal')
 installed=install(material[variant],{'mutation':'none'},'/tools/native-tests');context=installed['context']
 # Fixed real host UTC, within accepted300s limit, for actual30s contention.
 from datetime import datetime,timedelta,timezone
 now=datetime.now(timezone.utc).replace(microsecond=0);context.update(authoritative_utc=now.strftime('%Y-%m-%dT%H:%M:%SZ'),authoritative_until_utc=(now+timedelta(seconds=180)).strftime('%Y-%m-%dT%H:%M:%SZ'));put(CONTEXT,wire(context),0o600)
 config=json.loads(Path('/tools/synthetic.json').read_bytes());config.update(deployment_id=context['deployment_id'],secrets_root=str(ROOT))
 if spec['kind']=='cli_invalid_config':config={}
 if spec['kind']=='startup_mismatch':config['deployment_id']+='-wrong'
 ROOT.mkdir(parents=True,exist_ok=True);os.chown(ROOT,10001,10001);ROOT.chmod(0o700)
 secrets=json.loads(Path('/tools/private-inputs.json').read_bytes())
 values={ref.removeprefix('file:///').split('?version=')[0]:b'DEV07_PRIVATE_SYNTHETIC_REQUIRED_VALUE'for name,ref in config.items()if name.endswith('_ref')}
 values.update({name:value.encode()for name,value in secrets.items()})
 for key,body in values.items():
  directory=ROOT
  for part in key.split('/'):
   directory/=part;directory.mkdir(exist_ok=True);os.chown(directory,10001,10001);directory.chmod(0o700)
  file=directory/'1';file.write_bytes(body);os.chown(file,10001,10001);file.chmod(0o600)
 home=Path('/inputs/untrusted-home');(home/'.postgresql').mkdir(parents=True)
 (home/'.pgpass').write_text('*:*:*:*:UNTRUSTED_AMBIENT_VALUE\n');(home/'.pgpass').chmod(0o600)
 (home/'.postgresql/root.crt').write_bytes(Path('/tools/wrong-ca.pem').read_bytes())
 Path('/inputs/config.json').write_text(json.dumps(config));Path('/inputs/case.json').write_text(json.dumps(spec))
 for name in ('ca.pem','wrong-ca.pem'):Path('/inputs/'+name).write_bytes(Path('/tools/'+name).read_bytes())
 if spec['kind']=='phase0_tamper':Path('/opt/genezis/release/migrations/phase0.sql').write_bytes(b'-- independently tampered fixture\n')
 print('INSTALLED_SIGNED_RELEASE_AND_UID10001_SECRETS_PROVISIONED')
AMBIENT_KEYS=('PGHOST','PGPORT','PGUSER','PGPASSWORD','PGDATABASE','PGSSLROOTCERT','PGSSLCERT','PGSSLKEY','PGSSLMODE','PGAPPNAME','PGOPTIONS','PGSERVICE','PGSERVICEFILE','PGPASSFILE')
def run_child(argv,kind):
 env=os.environ.copy()
 if kind=='ambient':
  env.update({key:'UNTRUSTED_AMBIENT_VALUE'for key in AMBIENT_KEYS})
  env.update(HOME='/inputs/untrusted-home',DEV07_AMBIENT_CHALLENGE='present')
 return subprocess.run(argv,capture_output=True,timeout=90,env=env)
def execute():
 spec=json.loads(Path('/inputs/case.json').read_bytes());native_test=spec.get('native_test','dev07_real_postgresql_matrix');assert native_test in ('dev07_real_postgresql_matrix','postgres::connection::tests::real_postgres_tls_resolved_credential_and_identity_negatives');loader='/tools/runtime-libs/ld-linux-x86-64.so.2'
 argv=['strace','-f','-qq','-ttt','-s','256','-o','/evidence/syscalls.txt','-e','trace=socket,connect,bind,listen,accept,accept4,execve,execveat,open,openat,openat2,statx,newfstatat,clone,clone3',loader,'--library-path','/tools/runtime-libs','/tools/native-tests','--ignored','--exact',native_test,'--test-threads=1','--nocapture']
 if spec['kind'].startswith('cli'):
  argv=argv[:argv.index('/tools/native-tests')+1]+['serve','--mode','all','--config','/inputs/config.json','--release','/inputs/not-selected.json'if spec['kind']=='cli_mismatch'else'/opt/genezis/release/release.json','--release-authorization','/inputs/authorization.json','--release-trust','/etc/genezis/release-trust/registry.json']
 r=run_child(argv,spec['kind'])
 # Private staging only. Parent scans all bytes before persistence/hash/publication.
 Path('/evidence/stdout.txt').write_bytes(r.stdout);Path('/evidence/stderr.txt').write_bytes(r.stderr)
 text=Path('/evidence/syscalls.txt').read_text()
 if spec['kind'].startswith('cli'):
  assert r.returncode==(69 if spec['kind']=='cli_no_policy'else 78),'CLI_SAFE_EXIT'
  assert not r.stdout,'CLI_FALSE_ADMISSION'
  expected=b'NOT_READY:SECRET_UNAVAILABLE'if spec['kind']=='cli_no_policy'else b'NOT_READY:RELEASE_INVALID'if spec['kind']=='cli_mismatch'else b'NOT_READY:CONFIG_INVALID'
  assert expected in r.stderr and b'DB_NOT_CONNECTED'in r.stderr,'CLI_SAFE_DIAGNOSTIC'
 else:assert r.returncode==0 and b'test result: ok. 1 passed; 0 failed; 0 ignored;'in r.stdout,'NATIVE_PREDICATE_FAILED'
 assert len(re.findall(r'\bexecve(?:at)?\(',text))==1,'UNEXPECTED_CHILD'
 assert not re.search(r'\b(?:bind|listen|accept|accept4)\(',text),'APPLICATION_LISTENER_ATTEMPT'
 if spec['kind']in ('startup_mismatch','phase0_tamper','cli_mismatch','cli_invalid_config','cli_no_policy'):
  assert 'run/dev07/secrets'not in text,'RELEASE_DID_NOT_PRECEDE_SECRET'
 if spec['kind']=='cli_mismatch':assert not re.search(r'\b(?:open|openat|openat2)\(.*inputs/not-selected',text),'UNTRUSTED_RELEASE_REOPENED'
 print(json.dumps({'id':spec['id'],'status':'REAL_POSTGRES_NATIVE_CASE_PASS','ready':False,'payload_buffers_traced':False,'application_listener_attempts':0}))
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=('provision','execute'));a=p.parse_args();(provision if a.mode=='provision'else execute)()
