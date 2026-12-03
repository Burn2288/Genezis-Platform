import pathlib,subprocess,json,uuid,time,tempfile,hashlib,os,re
out=pathlib.Path(__file__).resolve().parent
build=json.loads((out.parent/'compose-03/RECORD.json').read_text());exe=pathlib.Path(next(v['path'] for v in build['executables'] if v['mode']=='isolated'));repo=pathlib.Path('/tmp/dev10-s3-check');schema=repo/'docs/development/DEV-10/migrations/001_isolated_identity_session.sql'
suffix=uuid.uuid4().hex[:12];net='s3-dev10-refresh-'+suffix;pg='s3-dev10-refresh-pg-'+suffix;probe='s3-dev10-refresh-probe-'+suffix
containers=[];records=[];error=None;env=os.environ.copy()
for k in ['DOCKER_HOST','DOCKER_CONTEXT','DOCKER_TLS','DOCKER_TLS_VERIFY','DOCKER_CERT_PATH']:env.pop(k,None)
docker=['docker','--host=unix:///var/run/docker.sock']
def public_command(label,args,exit_code):
 # Actual provisioning argv is private execution input, never public diagnostics.
 private=label in {'create','probe-create','pg-create'} or any(isinstance(a,str) and ('postgresql://' in a or 'postgres://' in a or ('dev10_session' in a and ('base64' in a or 'printf' in a))) for a in args)
 if private:
  return {'label':label,'command':['PRIVATE_PROVISIONING_ARGV_REDACTED',label],'exit_code':exit_code,'public_argv':'REDACTED_COPY_NOT_ORIGINAL_ARGV','original_argv_sha256':hashlib.sha256(json.dumps(args,ensure_ascii=False,separators=(',',':')).encode()).hexdigest(),'argv_hash_encoding':'SHA256(UTF8 JSON array, ensure_ascii=false, separators=comma/colon, no newline)'}
 return {'label':label,'command':args,'exit_code':exit_code}
def run(label,args,data=None,check=True):
 p=subprocess.run(args,input=data,env=env,capture_output=True)
 (out/(label+'.stdout')).write_bytes(p.stdout);(out/(label+'.stderr')).write_bytes(p.stderr)
 records.append(public_command(label,args,p.returncode))
 if check and p.returncode:raise RuntimeError(label+' failed '+str(p.returncode))
 return p
cert=tempfile.TemporaryDirectory(prefix='s3-dev10-refresh-private-');cp=pathlib.Path(cert.name)
try:
 images={}
 for image,label in [('postgres:16.8','pg-image'),('genezis-closure-s3-probes:latest','probe-image')]:images[image]=run(label,docker+['image','inspect','--format','{{.Id}}',image]).stdout.decode().strip()
 run('ca-gen',['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(cp/'ca.key'),'-out',str(cp/'ca.crt'),'-days','1','-subj','/CN=S3 synthetic CA'])
 run('leaf-gen',['openssl','req','-newkey','rsa:2048','-nodes','-keyout',str(cp/'server.key'),'-out',str(cp/'server.csr'),'-subj','/CN=dev10-s4-db'])
 (cp/'ext').write_text('subjectAltName=DNS:dev10-s4-db\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n')
 run('leaf-sign',['openssl','x509','-req','-in',str(cp/'server.csr'),'-CA',str(cp/'ca.crt'),'-CAkey',str(cp/'ca.key'),'-CAcreateserial','-out',str(cp/'server.crt'),'-days','1','-extfile',str(cp/'ext')])
 run('network',docker+['network','create',net])
 run('pg-create',docker+['create','--name',pg,'--network',net,'--network-alias','dev10-s4-db','--tmpfs','/var/lib/postgresql/data','-e','POSTGRES_HOST_AUTH_METHOD=trust','postgres:16.8','sh','-c','chown postgres:postgres /tmp/server.key /tmp/server.crt; chmod 600 /tmp/server.key; exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key']);containers.append(pg)
 for file in ['server.key','server.crt']:run('pg-copy-'+file,docker+['cp',str(cp/file),pg+':/tmp/'+file])
 run('pg-start',docker+['start',pg])
 for i in range(100):
  p=subprocess.run(docker+['exec',pg,'pg_isready','-h','127.0.0.1','-U','postgres'],env=env,capture_output=True)
  if p.returncode==0:break
  time.sleep(.2)
 else:raise RuntimeError('PG TCP readiness unavailable')
 psql=docker+['exec','-i',pg,'psql','-h','127.0.0.1','-U','postgres','-X','-v','ON_ERROR_STOP=1','-At']
 run('schema',psql,schema.read_bytes())
 tables=['internal_identity','provider_binding','session','session_refresh_use','identity_reservation','bootstrap_consume','session_receipt','session_audit']
 counts=','.join("'"+t+"',(SELECT count(*) FROM dev10_identity."+t+")" for t in tables)
 # Redacted independent observer: no raw cookies, stored HMAC hashes, keys or provider subjects.
 snapshot=("SELECT jsonb_build_object('counts',jsonb_build_object("+counts+"),'sessions',(SELECT coalesce(jsonb_agg(jsonb_build_object('state',state,'version',version,'session_epoch',session_epoch,'generation',refresh_generation,'privacy_alias',privacy_epoch=identity_epoch,'distinct_purpose_hashes',access_token_hash<>refresh_token_hash)),'[]'::jsonb) FROM dev10_identity.session),'ledgers',(SELECT coalesce(jsonb_agg(jsonb_build_object('generation',r.generation,'result_generation',r.result_generation,'retention_exact',r.expires_at=s.hard_expires_at+interval '7 days','old_hash_not_current',r.token_hash<>s.refresh_token_hash)),'[]'::jsonb) FROM dev10_identity.session_refresh_use r JOIN dev10_identity.session s ON s.id=r.session_id),'receipt_versions',(SELECT coalesce(jsonb_agg(session_version ORDER BY session_version),'[]'::jsonb) FROM dev10_identity.session_receipt))::text;").encode()
 run('before',psql,snapshot)
 test='identity::session::refresh_native_tests::expired_access_genuine_refresh_reuse_revokes_but_unknown_token_cannot'
 # Fresh synthetic credentials are generated ONLY inside the private tmpfs; no bytes in argv/env/log.
 script='''set -eu
chmod 0755 /run/dev10-secrets
mkdir -p /run/dev10-secrets/database /run/dev10-secrets/dev10_session_mac
umask 077
{ printf 'postgresql://postgres:'; head -c 24 /dev/urandom | base64 -w0 | tr '+/' '-_' | tr -d '='; printf '@dev10-s4-db:5432/postgres'; } > /run/dev10-secrets/database/1
head -c 32 /dev/urandom | base64 -w0 | tr '+/' '-_' | tr -d '=' > /run/dev10-secrets/dev10_session_mac/1
chown -R 10001:10001 /run/dev10-secrets
chmod 0755 /run/dev10-secrets /run/dev10-secrets/database /run/dev10-secrets/dev10_session_mac
chmod 0600 /run/dev10-secrets/database/1 /run/dev10-secrets/dev10_session_mac/1
chmod 0555 /probe
exec /tmp/ld-linux-x86-64.so.2 --library-path /tmp /probe '''+test+''' --exact --ignored --nocapture
'''
 run('probe-create',docker+['create','--name',probe,'--user','0','--network',net,'--tmpfs','/run/dev10-secrets','--entrypoint','/bin/sh','genezis-closure-s3-probes:latest','-c',script]);containers.append(probe)
 run('probe-copy',docker+['cp',str(exe),probe+':/probe'])
 libs=set(re.findall(r'(?:=>\s+|^\s*)(/\S+)',run('ldd',['ldd',str(exe)]).stdout.decode(),re.M));libs.add('/lib64/ld-linux-x86-64.so.2')
 library_hashes={}
 for i,lib in enumerate(sorted(libs)):
  real=pathlib.Path(lib).resolve();library_hashes[lib]=hashlib.sha256(real.read_bytes()).hexdigest()
  run('copy-lib-'+str(i),docker+['cp',str(real),probe+':/tmp/'+pathlib.Path(lib).name])
 run('probe-ca',docker+['cp',str(cp/'ca.crt'),probe+':/ca.crt'])
 command=docker+['start','-a',probe]
 with (out/'probe.stdout').open('wb') as stdout,(out/'probe.stderr').open('wb') as stderr:
  process=subprocess.Popen(command,env=env,stdout=stdout,stderr=stderr)
  ready=False
  for _ in range(150):
   if process.poll() is not None:break
   status=subprocess.run(docker+['exec',probe,'test','-f','/tmp/dev10-int05-expire-ready'],env=env,capture_output=True)
   if status.returncode==0:ready=True;break
   time.sleep(.05)
  if ready:
   run('expiry-setup',psql,b"UPDATE dev10_identity.session SET expires_at=created_at+interval '1 microsecond' WHERE state='ACTIVE' AND refresh_generation=2; SELECT jsonb_build_object('count',count(*),'access_expired',bool_and(clock_timestamp()>=expires_at),'hard_idle_valid',bool_and(clock_timestamp()<hard_expires_at AND clock_timestamp()<last_activity_at+inactivity_seconds*interval '1 second')) FROM dev10_identity.session;")
   run('expiry-ack',docker+['exec',probe,'touch','/tmp/dev10-int05-expire-done'])
  code=process.wait(timeout=30)
 records.append(public_command('probe',command,code))
 execution=subprocess.CompletedProcess(command,code)

 run('after',psql,snapshot)
 observed=json.loads((out/'after.stdout').read_text());expected={'internal_identity':1,'provider_binding':1,'session':1,'session_refresh_use':1,'identity_reservation':1,'bootstrap_consume':0,'session_receipt':3,'session_audit':3}
 assertions={'probe_exit_zero':execution.returncode==0,'counts_match':observed['counts']==expected,'victim_terminal_exact':observed['sessions']==[{'state':'REVOKED','version':3,'session_epoch':2,'generation':2,'privacy_alias':True,'distinct_purpose_hashes':True}],'ledger_exact':observed['ledgers']==[{'generation':1,'result_generation':2,'retention_exact':True,'old_hash_not_current':True}],'receipt_versions_exact':observed['receipt_versions']==[1,2,3]}
 (out/'ASSERTIONS.json').write_text(json.dumps(assertions,indent=2)+'\n')
 if not all(assertions.values()):raise RuntimeError('actual native assertions failed')
except Exception as e:error=str(e)
finally:
 if pg in containers:run('postgres-logs',docker+['logs',pg],check=False)
 for i,name in enumerate(reversed(containers)):run('cleanup-'+str(i),docker+['rm','-f','-v',name],check=False)
 run('cleanup-network',docker+['network','rm',net],check=False);cert.cleanup()
 absence=run('absence',docker+['ps','-a','--filter','name='+suffix,'--format','{{.Names}}'],check=False)
 clean=absence.returncode==0 and not absence.stdout.strip() and not cp.exists() and next(r for r in records if r['label']=='cleanup-network')['exit_code']==0
 (out/'RECORD.json').write_text(json.dumps({'source':build['source'],'tree':build['tree'],'executable_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'schema_sha256':hashlib.sha256(schema.read_bytes()).hexdigest(),'images':locals().get('images'),'host_runtime_libraries':locals().get('library_hashes'),'commands':records,'error':error,'cleanup_verified':clean,'scope':'INT05 actual access-expired hard-idle-valid PG/TLS case; fixed observer SHORTENS expiry; genuine old-HMAC reuse vs forged no-change; retained full Session guard; actual S4 mandatory terminal retained-plan carrier consumed'},indent=2)+'\n')
print(json.dumps({'error':error,'cleanup_verified':clean,'probe_exit':next((r['exit_code'] for r in records if r['label']=='probe'),None)}))
if error or not clean:raise SystemExit(1)
