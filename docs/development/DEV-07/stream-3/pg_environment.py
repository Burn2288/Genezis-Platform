"""Disposable PostgreSQL operator only; no authorized product installation."""
import json,os,subprocess,sys,secrets
from pathlib import Path
from datetime import datetime,timedelta,timezone

def command(argv,data=None):
 r=subprocess.run(argv,input=data,capture_output=True)
 if r.returncode:raise RuntimeError('Isolated operator command failed; diagnostics withheld')
 return r.stdout

def start():command(['gosu','postgres','pg_ctl','-D','/var/lib/postgresql/data','-l','/var/lib/postgresql/data/operator.log','-w','start'])
def stop():command(['gosu','postgres','pg_ctl','-D','/var/lib/postgresql/data','-m','fast','-w','stop'])
if sys.argv[1] in ('provision','provision-range','provision-blocked'):
 password=secrets.token_urlsafe(24);migrate=secrets.token_urlsafe(24)
 Path('/inputs').mkdir(exist_ok=True);pw=Path('/inputs/postgres.pw');pw.write_text(password);pw.chmod(0o600);os.chown(pw,999,999)
 Path('/inputs/admin.json').write_text(json.dumps({'password':password}));Path('/inputs/admin.json').chmod(0o600)
 Path('/run/dev07-s3/secrets/database').mkdir(parents=True,exist_ok=True)
 for p in [Path('/run/dev07-s3/secrets'),Path('/run/dev07-s3/secrets/database')]:os.chown(p,10001,10001);p.chmod(0o700)
 credential=Path('/run/dev07-s3/secrets/database/1');credential.write_text('postgresql://fixture_migrate:'+migrate+'@localhost:5432/dev07_s3\n');os.chown(credential,10001,10001);credential.chmod(0o600)
 Path('/tls').mkdir(exist_ok=True)
 command(['openssl','req','-x509','-newkey','rsa:2048','-nodes','-days','2','-subj','/CN=DEV07 disposable CA','-keyout','/tls/ca.key','-out','/tls/ca.pem'])
 command(['openssl','req','-newkey','rsa:2048','-nodes','-subj','/CN=localhost','-keyout','/tls/server.key','-out','/tls/server.csr'])
 Path('/tls/extensions').write_text('subjectAltName=DNS:localhost\nextendedKeyUsage=serverAuth\n')
 command(['openssl','x509','-req','-in','/tls/server.csr','-CA','/tls/ca.pem','-CAkey','/tls/ca.key','-CAcreateserial','-days','2','-extfile','/tls/extensions','-out','/tls/server.pem'])
 os.chown('/tls/server.key',999,999);Path('/tls/server.key').chmod(0o600);Path('/tls/ca.key').chmod(0o600)
 command(['chown','postgres:postgres','/var/lib/postgresql/data'])
 command(['gosu','postgres','initdb','-D','/var/lib/postgresql/data','--auth-local=trust','--auth-host=scram-sha-256','--pwfile=/inputs/postgres.pw'])
 with open('/var/lib/postgresql/data/postgresql.conf','a')as f:f.write("\nlisten_addresses='localhost'\nssl=on\nssl_cert_file='/tls/server.pem'\nssl_key_file='/tls/server.key'\n")
 start()
 command(['gosu','postgres','psql','-v','ON_ERROR_STOP=1','-d','postgres'],("CREATE ROLE fixture_migrate LOGIN PASSWORD '"+migrate+"'; CREATE DATABASE dev07_s3;\n").encode())
 stop()
 from custody import provision,wire,put,CONTEXT
 material=json.loads(Path('/tools/material.json').read_bytes());observed=provision(material,{'mutation':'none','variant':'range_min' if sys.argv[1]=='provision-range' else 'blocked' if sys.argv[1]=='provision-blocked' else 'initial'},'/tools/pg-probe');context=observed['context'];now=datetime.now(timezone.utc).replace(microsecond=0);context.update(authoritative_utc=now.strftime('%Y-%m-%dT%H:%M:%SZ'),authoritative_until_utc=(now+timedelta(seconds=300)).strftime('%Y-%m-%dT%H:%M:%SZ'));put(CONTEXT,wire(context),0o600)
 print(json.dumps({'status':'DISPOSABLE_PG16_8_PROVISIONED','secret_owner':10001,'credential_output':False,'installation_authority':False}))
else:
 start()
 try:
  r=subprocess.run(['/tools/pg-probe']+(['range']if sys.argv[1]=='execute-range'else['atomic']if sys.argv[1]=='execute-atomic'else['blocked']if sys.argv[1]=='execute-blocked'else[]),capture_output=True,timeout=100)
  private=json.loads(Path('/inputs/admin.json').read_bytes())['password'].encode();dsn=Path('/run/dev07-s3/secrets/database/1').read_bytes().strip();needle=dsn.split(b':',2)[2].split(b'@',1)[0]
  if any(v in r.stdout+r.stderr for v in [private,dsn,needle]):raise RuntimeError('Privacy guard blocked output')
  Path('/evidence/stdout.txt').write_bytes(r.stdout);Path('/evidence/stderr.txt').write_bytes(r.stderr)
  if r.returncode:raise RuntimeError('Targeted native PG probe failed; see guarded evidence')
  print(json.dumps({'status':'TARGETED_ACTUAL_PG_CHECKS_COMPLETE','native_exit':r.returncode,'installation_authority':False,'production_ready':False}))
 finally:stop()
