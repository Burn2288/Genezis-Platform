import subprocess,pathlib,json,uuid,time,tempfile,hashlib,shutil,os
os.environ["DOCKER_HOST"]="unix:///var/run/docker.sock"
for key in ["DOCKER_CONTEXT","DOCKER_TLS","DOCKER_TLS_VERIFY","DOCKER_CERT_PATH"]:os.environ.pop(key,None)
out=pathlib.Path(os.environ['DEV10_S1_NATIVE_OUTPUT']);out.mkdir(parents=True,exist_ok=True)
suffix=uuid.uuid4().hex[:8];net='s1-dev10-'+suffix;pg='s1-dev10-pg-'+suffix
containers=[];records=[]
def run(label,args,data=None,expected=0):
 p=subprocess.run(args,input=data,capture_output=True)
 (out/(label+'.stdout')).write_bytes(p.stdout);(out/(label+'.stderr')).write_bytes(p.stderr)
 records.append({'label':label,'exit':p.returncode,'expected':expected})
 if expected is not None and p.returncode!=expected:raise RuntimeError(label+' unexpected exit '+str(p.returncode))
 return p
cert=tempfile.TemporaryDirectory(prefix='s1-dev10-private-');cp=pathlib.Path(cert.name)
try:
 run('ca-gen',['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(cp/'ca.key'),'-out',str(cp/'ca.crt'),'-days','1','-subj','/CN=S4 synthetic CA'])
 run('leaf-gen',['openssl','req','-newkey','rsa:2048','-nodes','-keyout',str(cp/'server.key'),'-out',str(cp/'server.csr'),'-subj','/CN=dev10-s4-db'])
 (cp/'ext').write_text('subjectAltName=DNS:dev10-s4-db\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n')
 run('leaf-sign',['openssl','x509','-req','-in',str(cp/'server.csr'),'-CA',str(cp/'ca.crt'),'-CAkey',str(cp/'ca.key'),'-CAcreateserial','-out',str(cp/'server.crt'),'-days','1','-extfile',str(cp/'ext')])
 run('network',['docker','network','create',net])
 run('pg-create',['docker','create','--name',pg,'--network',net,'--network-alias','dev10-s4-db','--tmpfs','/var/lib/postgresql/data','-e','POSTGRES_HOST_AUTH_METHOD=trust','postgres:16.8-alpine','sh','-c','chown postgres:postgres /tmp/server.key /tmp/server.crt; chmod 600 /tmp/server.key; exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key'])
 containers.append(pg)
 for file in ['server.key','server.crt']:run('pg-copy-'+file,['docker','cp',str(cp/file),pg+':/tmp/'+file])
 run('pg-start',['docker','start',pg])
 for i in range(50):
  p=subprocess.run(['docker','exec',pg,'pg_isready','-h','127.0.0.1','-U','postgres'],capture_output=True)
  if p.returncode==0:break
  time.sleep(.2)
 else:raise RuntimeError('PG not ready')
 psql=['docker','exec','-i',pg,'psql','-h','127.0.0.1','-U','postgres','-X','-v','ON_ERROR_STOP=1','-At']
 schema=pathlib.Path(os.environ['DEV10_S1_SCHEMA']).read_bytes()
 run('schema',psql,schema)
 tables=['internal_identity','provider_binding','session','session_refresh_use','identity_reservation','current_epochs','bootstrap_consume','session_receipt','session_audit']
 pairs=[]
 for table in tables:
  pairs += ["'"+table+"'", "(SELECT coalesce(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text),'[]'::jsonb) FROM dev10_identity."+table+" t)"]
 full=("SELECT jsonb_build_object("+','.join(pairs)+")::text;").encode()
 run('before',psql,full)
 name='s1-dev10-native-'+suffix
 script=pathlib.Path(os.environ['DEV10_S1_PRIVATE_PROBE_SETUP']).read_text()
 run('probe-create',['docker','create','--name',name,'--network',net,'--tmpfs','/run/dev10-secrets','debian:trixie-slim','sh','-c',script]);containers.append(name)
 run('probe-copy',['docker','cp',os.environ['DEV10_S1_BINARY'],name+':/probe'])
 run('probe-ca',['docker','cp',str(cp/'ca.crt'),name+':/ca.crt'])
 probe=run('probe',['docker','start','-a',name],expected=None)
 run('after',psql,full)
 assert json.loads((out/'before.stdout').read_bytes())==json.loads((out/'after.stdout').read_bytes()),'rollback durable snapshot changed'
 assert probe.returncode==0,'native test failed'
 assert b'FOREIGN_UOW_DENIED_BOTH_ROLLED_BACK' in probe.stdout,'denial/rollback marker missing'
 (out/'ASSERTIONS.json').write_text(json.dumps({'rollback_full_snapshot_equal':True,'table_count':len(tables),'foreign_uow_denial_marker':b'FOREIGN_UOW_DENIED_BOTH_ROLLED_BACK' in probe.stdout,'probe_exit':probe.returncode,'schema_sha256':hashlib.sha256(schema).hexdigest()})+'\n')
finally:
 if pg in containers:run('postgres-logs',['docker','logs',pg],expected=None)
 for i,name in enumerate(reversed(containers)):run('cleanup-'+str(i),['docker','rm','-f','-v',name],expected=None)
 run('cleanup-network',['docker','network','rm',net],expected=None)
 cert.cleanup()
 run('absence',['docker','ps','-a','--filter','name='+suffix,'--format','{{.Names}}'])
 assert not (out/'absence.stdout').read_bytes().strip()
 assert not cp.exists()
 (out/'COMMANDS.json').write_text(json.dumps(records,indent=2)+'\n')
 (out/'CLEANUP.json').write_text(json.dumps({'containers_absent':True,'private_certificate_directory_absent':not cp.exists(),'network_removed':records[-2]['exit']==0,'no_host_port':True})+'\n')
 (out/'HASHES.json').write_text(json.dumps({p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in out.iterdir() if p.name!='HASHES.json'},indent=2)+'\n')
