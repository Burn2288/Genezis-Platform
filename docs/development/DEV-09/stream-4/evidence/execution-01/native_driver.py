import subprocess,pathlib,json,uuid,time,tempfile,hashlib,shutil
out=pathlib.Path('/tmp/s4-dev09-checks/native01');out.mkdir(exist_ok=True)
suffix=uuid.uuid4().hex[:8];net='s4-dev09-'+suffix;pg='s4-dev09-pg-'+suffix
containers=[];records=[]
def run(label,args,data=None,expected=0):
 p=subprocess.run(args,input=data,capture_output=True)
 (out/(label+'.stdout')).write_bytes(p.stdout);(out/(label+'.stderr')).write_bytes(p.stderr)
 records.append({'label':label,'argv':args,'exit':p.returncode,'expected':expected})
 if expected is not None and p.returncode!=expected:raise RuntimeError(label+' unexpected exit '+str(p.returncode))
 return p
cert=tempfile.TemporaryDirectory(prefix='s4-dev09-private-');cp=pathlib.Path(cert.name)
try:
 run('ca-gen',['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(cp/'ca.key'),'-out',str(cp/'ca.crt'),'-days','1','-subj','/CN=S4 synthetic CA'])
 run('leaf-gen',['openssl','req','-newkey','rsa:2048','-nodes','-keyout',str(cp/'server.key'),'-out',str(cp/'server.csr'),'-subj','/CN=dev09-s4-db'])
 (cp/'ext').write_text('subjectAltName=DNS:dev09-s4-db\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n')
 run('leaf-sign',['openssl','x509','-req','-in',str(cp/'server.csr'),'-CA',str(cp/'ca.crt'),'-CAkey',str(cp/'ca.key'),'-CAcreateserial','-out',str(cp/'server.crt'),'-days','1','-extfile',str(cp/'ext')])
 run('network',['docker','network','create',net])
 run('pg-create',['docker','create','--name',pg,'--network',net,'--network-alias','dev09-s4-db','--tmpfs','/var/lib/postgresql/data','-e','POSTGRES_HOST_AUTH_METHOD=trust','postgres:16.8-alpine','sh','-c','chown postgres:postgres /tmp/server.key /tmp/server.crt; chmod 600 /tmp/server.key; exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key'])
 containers.append(pg)
 for file in ['server.key','server.crt']:run('pg-copy-'+file,['docker','cp',str(cp/file),pg+':/tmp/'+file])
 run('pg-start',['docker','start',pg])
 for i in range(50):
  p=subprocess.run(['docker','exec',pg,'pg_isready','-U','postgres'],capture_output=True)
  if p.returncode==0:break
  time.sleep(.2)
 else:raise RuntimeError('PG not ready')
 psql=['docker','exec','-i',pg,'psql','-U','postgres','-X','-v','ON_ERROR_STOP=1','-At']
 schema=subprocess.check_output(['git','show','3bc87d5bd23a82f466fd85f2f1be389467006e9e:docs/development/DEV-08/fixtures/schema.sql'])
 run('schema',psql,schema)
 run('authority',psql,b"INSERT INTO public.dev08_fixture_authority(id,version,created_at,updated_at,scope_kind,tenant_id,actor_id,command_id,contract_version,allowed,revoked,deleted,restore_ready,epoch,expires_at) VALUES('authority',1,clock_timestamp(),clock_timestamp(),'TENANT','fixture-tenant-a','fixture-actor-a','dev08.fixture.create.v1',1,true,false,false,true,1,clock_timestamp()+interval '1 hour');")
 facts=b"SELECT (SELECT count(*) FROM public.dev08_fixture_record),(SELECT count(*) FROM public.dev08_fixture_idempotency_record),(SELECT count(*) FROM public.dev08_fixture_mutation_receipt),(SELECT count(*) FROM public.dev08_fixture_audit_event),(SELECT count(*) FROM public.dev08_fixture_event);"
 tables=['record','idempotency_record','mutation_receipt','audit_event','event','authority']
 pairs=[]
 for table in tables:
  order='scope_kind,scope_id,record_id' if table=='record'else'id'
  pairs += ["'"+table+"'", "(SELECT coalesce(jsonb_agg(to_jsonb(t) ORDER BY "+order+"),'[]'::jsonb) FROM public.dev08_fixture_"+table+" t)"]
 full=("SELECT jsonb_build_object("+','.join(pairs)+")::text;").encode()
 run('initial',psql,facts)
 run('initial-snapshot',psql,full)
 baseline=None
 for mode in ['success','replay','read-extension','rollback','drop-obligation','commit-rejected','audit-failure']:
  if mode=='commit-rejected':run('inject-commit-rejection',psql,b"CREATE FUNCTION public.s4_reject_commit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'synthetic commit refusal' USING ERRCODE='23514'; END $$; CREATE CONSTRAINT TRIGGER s4_deferred_reject AFTER INSERT OR UPDATE ON public.dev08_fixture_record DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.s4_reject_commit();")
  if mode=='audit-failure':run('inject-audit-failure',psql,b"ALTER TABLE public.dev08_fixture_audit_event ADD CONSTRAINT s4_deny_audit CHECK(event_type <> 'dev08.fixture.mutated.v1') NOT VALID;")
  name='s4-dev09-probe-'+mode+'-'+suffix
  script='chmod 755 /run/dev08-secrets; mkdir -p /run/dev08-secrets/database; printf %s postgresql://postgres:synthetic@dev09-s4-db:5432/postgres > /run/dev08-secrets/database/1; chown 10001:10001 /run/dev08-secrets/database/1; chmod 600 /run/dev08-secrets/database/1; exec /probe '+mode
  run(mode+'-create',['docker','create','--name',name,'--network',net,'--tmpfs','/run/dev08-secrets','debian:trixie-slim','sh','-c',script]);containers.append(name)
  run(mode+'-copy-probe',['docker','cp','/tmp/s4-dev09-checks/native_probe',name+':/probe'])
  run(mode+'-copy-ca',['docker','cp',str(cp/'ca.crt'),name+':/ca.crt'])
  run(mode,['docker','start','-a',name])
  run(mode+'-facts',psql,facts)
  run(mode+'-snapshot',psql,full)
  observed=json.loads((out/(mode+'-snapshot.stdout')).read_bytes())
  if baseline is None:baseline=observed
  else:assert observed==baseline,mode+' changed full durable snapshot'
  if mode=='commit-rejected':run('remove-commit-rejection',psql,b'DROP TRIGGER s4_deferred_reject ON public.dev08_fixture_record;')
  assert (out/(mode+'-facts.stdout')).read_text().strip()=='1|1|1|1|1',mode+' residual mismatch'
 assert (out/'success.stdout').read_bytes()==(out/'replay.stdout').read_bytes(),'original safe result mismatch'
 run('final-joins',psql,b"SELECT count(*) FROM public.dev08_fixture_idempotency_record i JOIN public.dev08_fixture_mutation_receipt r ON i.mutation_receipt_id=r.id AND r.semantic_claim_id=i.id JOIN public.dev08_fixture_audit_event a ON a.mutation_receipt_id=r.id JOIN public.dev08_fixture_event e ON e.mutation_receipt_id=r.id WHERE i.state='COMMITTED' AND i.result->>'mutation_receipt_id'=r.id AND i.result->>'audit_event_id'=a.id AND i.result->>'event_id'=e.id AND (i.result->>'version')::bigint=r.aggregate_version AND i.command_id='dev08.fixture.create.v1' AND r.command_id=i.command_id AND i.contract_version=1;")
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
