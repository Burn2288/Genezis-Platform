"""Disposable PG16.8 operator fixture. Never application/installation authority."""
from datetime import datetime,timezone
import json,os,secrets,shutil,subprocess,tempfile,time,uuid
from pathlib import Path
from privacy import Guard
IMAGE='docker.io/library/postgres@sha256:e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33'
class Environment:
 def __init__(self,output):
  self.out=Path(output);assert not self.out.exists();self.out.mkdir(parents=True)
  self.guard=Guard();self.run_id='dev07-s5-'+uuid.uuid4().hex;self.network=self.run_id+'-network';self.pg=self.run_id+'-pg'
  self.volumes=[];self.containers=[];self.network_created=False;self.steps=[]
  self.private=Path(tempfile.mkdtemp(prefix='dev07-private-'));self.private.chmod(0o700)
  self.password=secrets.token_hex(32);self.admin_password=secrets.token_hex(32)
  for value in (self.password,self.admin_password):self.guard.register(value)
  (self.private/'admin-password').write_text(self.admin_password);(self.private/'admin-password').chmod(0o444)
 def run(self,id,argv,*,input=None,expected=(0,),timeout=120,publish=True):
  start=datetime.now(timezone.utc).isoformat();clock=time.monotonic()
  try:r=subprocess.run(argv,input=input,capture_output=True,timeout=timeout)
  except subprocess.TimeoutExpired as error:r=subprocess.CompletedProcess(argv,124,error.stdout or b'',error.stderr or b'')
  if publish:
   for stream,data in [('stdout',r.stdout),('stderr',r.stderr)]:self.guard.persist(self.out/'logs'/(id+'.'+stream+'.txt'),data)
  self.steps.append({'id':id,'argv':argv,'started_at_UTC':start,'elapsed_seconds':round(time.monotonic()-clock,6),'actual_exit':r.returncode,'expected_exits':list(expected),'private_stdin_recorded':False})
  assert r.returncode in expected,'SAFE_STEP_FAILED:'+id
  return r.stdout
 def volume(self,kind):
  name=self.run_id+'-'+kind
  self.volumes.append(name);self.run('volume-'+kind,['docker','volume','create','--label','genezis.dev07.run='+self.run_id,name]);return name
 def certificates(self):
  # Material is generated directly into private staging. No output/key hashing.
  for prefix,subject in [('ca','DEV07 Synthetic CA'),('wrong-ca','DEV07 Wrong Synthetic CA')]:
   self.run('certificate-'+prefix,['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(self.private/(prefix+'.key')),'-out',str(self.private/(prefix+'.pem')),'-days','2','-subj','/CN='+subject],publish=False)
  (self.private/'server.ext').write_text('subjectAltName=DNS:dev07-s1-db,DNS:dev07-pg\nextendedKeyUsage=serverAuth\n')
  self.run('server-csr',['openssl','req','-newkey','rsa:2048','-nodes','-keyout',str(self.private/'server.key'),'-out',str(self.private/'server.csr'),'-subj','/CN=dev07-s1-db'],publish=False)
  self.run('server-certificate',['openssl','x509','-req','-in',str(self.private/'server.csr'),'-CA',str(self.private/'ca.pem'),'-CAkey',str(self.private/'ca.key'),'-CAcreateserial','-out',str(self.private/'server.pem'),'-days','1','-extfile',str(self.private/'server.ext')],publish=False)
  for path in self.private.glob('*.key'):self.guard.register(path.read_bytes());path.chmod(0o600)
 def start(self,tls=True,expired=False):
  self.certificates()
  if expired:
   # Real expired leaf, valid trusted CA; no production clock override.
   from datetime import timedelta
   (self.private/'ca-index').write_text('');(self.private/'ca-serial').write_text('1000\n');(self.private/'issued').mkdir()
   config=self.private/'ca.cnf';config.write_text('[ca]\ndefault_ca=synth\n[synth]\ndatabase='+str(self.private/'ca-index')+'\nserial='+str(self.private/'ca-serial')+'\nnew_certs_dir='+str(self.private/'issued')+'\ncertificate='+str(self.private/'ca.pem')+'\nprivate_key='+str(self.private/'ca.key')+'\ndefault_md=sha256\npolicy=subject\n[subject]\ncommonName=supplied\n')
   ext=self.private/'expired.ext';ext.write_text('[server]\nsubjectAltName=DNS:dev07-s1-db,DNS:dev07-pg\nextendedKeyUsage=serverAuth\n')
   now=datetime.now(timezone.utc)
   self.run('expired-server-certificate',['openssl','ca','-batch','-notext','-config',str(config),'-in',str(self.private/'server.csr'),'-out',str(self.private/'server.pem'),'-startdate',(now-timedelta(days=2)).strftime('%Y%m%d%H%M%SZ'),'-enddate',(now-timedelta(days=1)).strftime('%Y%m%d%H%M%SZ'),'-extfile',str(ext),'-extensions','server'],publish=False)
  self.run('image',['docker','image','inspect',IMAGE,'--format','{{.Id}} {{json .RepoDigests}}'])
  self.network_created=True;self.run('network',['docker','network','create','--internal','--label','genezis.dev07.run='+self.run_id,self.network])
  data=self.volume('data');certs=self.volume('certificates')
  self.run('certificate-custody',['docker','run','--rm','--network','none','--user','0:0','--mount','type=bind,src='+str(self.private)+',dst=/private,readonly','--mount','type=volume,src='+certs+',dst=/certs','--entrypoint','sh',IMAGE,'-c','cp /private/server.pem /private/server.key /certs/ && chown 999:999 /certs/server.* && chmod 600 /certs/server.key'])
  command=['docker','run','-d','--name',self.pg,'--label','genezis.dev07.run='+self.run_id,'--network',self.network,'--network-alias','dev07-s1-db','--network-alias','dev07-pg','--network-alias','wrong-name','--env','POSTGRES_PASSWORD_FILE=/private/admin-password','--env','POSTGRES_DB=synthetic','--env','POSTGRES_INITDB_ARGS=--auth-host=scram-sha-256','--mount','type=bind,src='+str(self.private)+',dst=/private,readonly','--mount','type=volume,src='+data+',dst=/var/lib/postgresql/data','--mount','type=volume,src='+certs+',dst=/certs,readonly',IMAGE,'postgres','-c','ssl='+('on'if tls else'off'),'-c','ssl_cert_file=/certs/server.pem','-c','ssl_key_file=/certs/server.key','-c','log_statement=none','-c','log_min_error_statement=panic','-c','log_connections=off','-c','log_disconnections=off']
  self.containers.append(self.pg);self.run('start-pg',command)
  ready=False;probes=[]
  for attempt in range(60):
   local=subprocess.run(['docker','exec',self.pg,'sh','-c','export PGPASSWORD; PGPASSWORD=$(cat /private/admin-password); exec psql -h 127.0.0.1 -X --no-psqlrc -U postgres -d synthetic -At -c "SHOW server_version_num;"'],capture_output=True)
   probes.append({'attempt':attempt,'sql_exit':local.returncode,'version_ok':local.stdout.strip()==b'160008'})
   if local.returncode==0 and local.stdout.strip()==b'160008':ready=True;break
   time.sleep(0.25)
  self.guard.persist(self.out/'INITIALIZATION.json',(json.dumps(probes,indent=2)+'\n').encode())
  if not ready:
   self.run('failed-initialization',['docker','logs',self.pg],expected=(0,))
  assert ready,'PG_STARTUP_UNAVAILABLE'
  self.run('server-version',['docker','exec',self.pg,'postgres','--version']);self.run('psql-version',['docker','exec',self.pg,'psql','--version']);self.run('docker-version',['docker','version','--format','{{.Client.Version}} {{.Server.Version}}']);self.run('openssl-version',['openssl','version'])
  raw=self.sql('pg-version','SHOW server_version_num;');assert raw.strip()==b'160008'
  self.sql('fixture-role',"CREATE ROLE fixture_actor LOGIN PASSWORD '"+self.password+"' NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE NOREPLICATION;")
 def sql(self,id,sql,expected=(0,),publish=True):
  return self.run(id,['docker','exec','-i',self.pg,'psql','-X','--no-psqlrc','-v','ON_ERROR_STOP=1','-v','VERBOSITY=sqlstate','-U','postgres','-d','synthetic','-At'],input=sql.encode()if isinstance(sql,str)else sql,expected=expected,publish=publish)
 def cleanup(self):
  failures=[];absence=[]
  for i,name in enumerate(reversed(self.containers)):
   try:self.run('cleanup-container-'+str(i),['docker','rm','-f',name],expected=(0,1))
   except Exception:failures.append('container-remove')
   r=subprocess.run(['docker','container','inspect',name],capture_output=True);absence.append({'kind':'container','name':name,'actual_exit':r.returncode,'expected_exit':1})
   if r.returncode!=1:failures.append('owned-container-remains')
  for i,name in enumerate(reversed(self.volumes)):
   try:self.run('cleanup-volume-'+str(i),['docker','volume','rm',name],expected=(0,1))
   except Exception:failures.append('volume-remove')
   r=subprocess.run(['docker','volume','inspect',name],capture_output=True);absence.append({'kind':'volume','name':name,'actual_exit':r.returncode,'expected_exit':1})
   if r.returncode!=1:failures.append('owned-volume-remains')
  if self.network_created:
   try:self.run('cleanup-network',['docker','network','rm',self.network],expected=(0,1))
   except Exception:failures.append('network-remove')
   r=subprocess.run(['docker','network','inspect',self.network],capture_output=True);absence.append({'kind':'network','name':self.network,'actual_exit':r.returncode,'expected_exit':1})
   if r.returncode!=1:failures.append('owned-network-remains')
  try:shutil.rmtree(self.private)
  except OSError:failures.append('private-staging-remove')
  if self.private.exists():failures.append('private-staging-remains')
  self.guard.persist(self.out/'CLEANUP.json',(json.dumps({'status':'CLEANUP_COMPLETE'if not failures else'CLEANUP_FAILED','failures':failures,'containers_absent':len(self.containers),'volumes_absent':len(self.volumes),'absence_checks':absence,'network_absent':not any(x['kind']=='network'and x['actual_exit']!=1 for x in absence),'private_host_staging_absent':not self.private.exists(),'steps':self.steps},indent=2)+'\n').encode())
  assert not failures,'CLEANUP_FAILED'
