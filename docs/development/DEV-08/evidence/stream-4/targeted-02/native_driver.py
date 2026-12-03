import subprocess,pathlib,json,uuid,time,tempfile,hashlib,shutil
out=pathlib.Path('/tmp/s4-dev08-targeted/native04');out.mkdir(exist_ok=True)
suffix=uuid.uuid4().hex[:8];net='s4-dev08-'+suffix;pg='s4-dev08-pg-'+suffix
containers=[];records=[]
def run(label,args,data=None,expected=0):
 p=subprocess.run(args,input=data,capture_output=True)
 (out/(label+'.stdout')).write_bytes(p.stdout);(out/(label+'.stderr')).write_bytes(p.stderr)
 records.append({'label':label,'argv':args,'exit':p.returncode,'expected':expected})
 if expected is not None and p.returncode!=expected:raise RuntimeError(label+' unexpected exit '+str(p.returncode))
 return p
cert=tempfile.TemporaryDirectory(prefix='s4-dev08-private-');cp=pathlib.Path(cert.name)
try:
 run('ca-gen',['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(cp/'ca.key'),'-out',str(cp/'ca.crt'),'-days','1','-subj','/CN=S4 synthetic CA'])
 run('leaf-gen',['openssl','req','-newkey','rsa:2048','-nodes','-keyout',str(cp/'server.key'),'-out',str(cp/'server.csr'),'-subj','/CN=dev08-s4-db'])
 (cp/'ext').write_text('subjectAltName=DNS:dev08-s4-db\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n')
 run('leaf-sign',['openssl','x509','-req','-in',str(cp/'server.csr'),'-CA',str(cp/'ca.crt'),'-CAkey',str(cp/'ca.key'),'-CAcreateserial','-out',str(cp/'server.crt'),'-days','1','-extfile',str(cp/'ext')])
 run('network',['docker','network','create',net])
 run('pg-create',['docker','create','--name',pg,'--network',net,'--network-alias','dev08-s4-db','--tmpfs','/var/lib/postgresql/data','-e','POSTGRES_HOST_AUTH_METHOD=trust','postgres:16.8-alpine','sh','-c','chown postgres:postgres /tmp/server.key /tmp/server.crt; chmod 600 /tmp/server.key; exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key'])
 containers.append(pg)
 for file in ['server.key','server.crt']:run('pg-copy-'+file,['docker','cp',str(cp/file),pg+':/tmp/'+file])
 run('pg-start',['docker','start',pg])
 for i in range(50):
  p=subprocess.run(['docker','exec',pg,'pg_isready','-U','postgres'],capture_output=True)
  if p.returncode==0:break
  time.sleep(.2)
 else:raise RuntimeError('PG not ready')
 psql=['docker','exec','-i',pg,'psql','-U','postgres','-X','-v','ON_ERROR_STOP=1','-At']
 schema=subprocess.check_output(['git','show','origin/dev/dev-08-stream-5:docs/development/DEV-08/fixtures/schema.sql'])
 run('schema',psql,schema)
 run('authority',psql,b"INSERT INTO public.dev08_fixture_authority(id,version,created_at,updated_at,scope_kind,tenant_id,actor_id,command_id,contract_version,allowed,revoked,deleted,restore_ready,epoch,expires_at) VALUES('authority',1,clock_timestamp(),clock_timestamp(),'TENANT','fixture-tenant-a','fixture-actor-a','dev08.fixture.create.v1',1,true,false,false,true,1,clock_timestamp()+interval '1 hour');")
 facts=b"SELECT (SELECT count(*) FROM public.dev08_fixture_record),(SELECT count(*) FROM public.dev08_fixture_idempotency_record),(SELECT count(*) FROM public.dev08_fixture_mutation_receipt),(SELECT count(*) FROM public.dev08_fixture_audit_event),(SELECT count(*) FROM public.dev08_fixture_event);"
 run('initial',psql,facts)
 for mode in ['success','replay','rollback','foreign','drop-obligation','swallowed','audit-failure']:
  if mode=='audit-failure':run('inject-audit-failure',psql,b"ALTER TABLE public.dev08_fixture_audit_event ADD CONSTRAINT s4_deny_audit CHECK(event_type <> 'dev08.fixture.mutated.v1') NOT VALID;")
  name='s4-dev08-probe-'+mode+'-'+suffix
  script='chmod 755 /run/dev08-secrets; mkdir -p /run/dev08-secrets/database; printf %s postgresql://postgres:synthetic@dev08-s4-db:5432/postgres > /run/dev08-secrets/database/1; chown 10001:10001 /run/dev08-secrets/database/1; chmod 600 /run/dev08-secrets/database/1; exec /probe '+mode
  run(mode+'-create',['docker','create','--name',name,'--network',net,'--tmpfs','/run/dev08-secrets','debian:trixie-slim','sh','-c',script]);containers.append(name)
  run(mode+'-copy-probe',['docker','cp','/tmp/s4-dev08-targeted/native_probe',name+':/probe'])
  run(mode+'-copy-ca',['docker','cp',str(cp/'ca.crt'),name+':/ca.crt'])
  run(mode,['docker','start','-a',name])
  run(mode+'-facts',psql,facts)
  assert (out/(mode+'-facts.stdout')).read_text().strip()=='1|1|1|1|1',mode+' residual mismatch'
 assert (out/'success.stdout').read_bytes()==(out/'replay.stdout').read_bytes(),'original safe result mismatch'
 run('final-joins',psql,b"SELECT count(*) FROM public.dev08_fixture_idempotency_record i JOIN public.dev08_fixture_mutation_receipt r ON i.mutation_receipt_id=r.id AND r.semantic_claim_id=i.id JOIN public.dev08_fixture_audit_event a ON a.mutation_receipt_id=r.id JOIN public.dev08_fixture_event e ON e.mutation_receipt_id=r.id WHERE i.state='COMMITTED' AND i.result->>'mutation_receipt_id'=r.id AND i.result->>'audit_event_id'=a.id AND i.result->>'event_id'=e.id AND (i.result->>'version')::bigint=r.aggregate_version;")
 assert (out/'final-joins.stdout').read_text().strip()=='1'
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
