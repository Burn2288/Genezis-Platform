import subprocess,pathlib,json,time,re,hashlib,uuid
out=pathlib.Path('/tmp/s4-dev08-targeted/sql');out.mkdir(exist_ok=True)
name='s4-dev08-audit-'+uuid.uuid4().hex[:10]
records=[]
def run(label,args,data=None,expected=0):
 p=subprocess.run(args,input=data,capture_output=True)
 (out/(label+'.stdout')).write_bytes(p.stdout);(out/(label+'.stderr')).write_bytes(p.stderr)
 records.append({'label':label,'argv':args,'exit':p.returncode,'expected_exit':expected})
 if expected is not None and p.returncode!=expected:raise RuntimeError(label+' unexpected exit '+str(p.returncode))
 return p
schema=subprocess.check_output(['git','show','origin/dev/dev-08-stream-5:docs/development/DEV-08/fixtures/schema.sql'])
source=pathlib.Path('crates/runtime/src/postgres/transaction_audit.rs').read_text()
sql=source.split('const AUDIT_SQL: &str = r#"',1)[1].split('"#;',1)[0]
(out/'consumed-schema.sql').write_bytes(schema);(out/'consumed-audit.sql').write_text(sql)
seed="""INSERT INTO public.dev08_fixture_record(scope_kind,scope_id,record_id,version,payload_sha256) VALUES('TENANT','fixture-tenant-a','record',1,repeat('a',64));
INSERT INTO public.dev08_fixture_idempotency_record(id,version,created_at,updated_at,scope_kind,tenant_id,actor_id,command_id,contract_version,client_key,payload_digest,expires_at,state)
VALUES('claim',1,clock_timestamp(),clock_timestamp(),'TENANT','fixture-tenant-a','fixture-actor-a','dev08.fixture.create.v1',1,'key',repeat('a',64),clock_timestamp()+interval '7 days','CLAIMED');
"""
prep='PREPARE required_audit(text,text,text,text,text,text,bigint,text) AS '+sql+';\n'
execute="EXECUTE required_audit('TENANT','fixture-tenant-a','fixture-actor-a','dev08.fixture.create.v1','claim','record',1,repeat('a',64));\n"
finish="""UPDATE public.dev08_fixture_idempotency_record SET state='COMMITTED',result='{}',mutation_receipt_id=(SELECT id FROM public.dev08_fixture_mutation_receipt); COMMIT;
SELECT count(*)=1 AS joined_exact FROM public.dev08_fixture_mutation_receipt r JOIN public.dev08_fixture_audit_event a ON a.mutation_receipt_id=r.id AND a.semantic_claim_id=r.semantic_claim_id JOIN public.dev08_fixture_event e ON e.mutation_receipt_id=r.id AND e.semantic_claim_id=r.semantic_claim_id WHERE r.aggregate_id=a.aggregate_id AND r.aggregate_version=a.aggregate_version AND r.aggregate_id=e.aggregate_id AND r.aggregate_version=e.aggregate_version;
"""
psql=['docker','exec','-i',name,'psql','-U','postgres','-d','postgres','-X','-v','ON_ERROR_STOP=1']
try:
 run('start',['docker','run','-d','--name',name,'--network','none','--tmpfs','/var/lib/postgresql/data','-e','POSTGRES_HOST_AUTH_METHOD=trust','postgres:16.8-alpine'])
 for i in range(50):
  p=subprocess.run(['docker','exec',name,'pg_isready','-U','postgres'],capture_output=True)
  if p.returncode==0:break
  time.sleep(.2)
 else:raise RuntimeError('postgres not ready')
 run('version',psql,b'SELECT version();')
 run('schema',psql,schema)
 run('success',psql,('SET search_path=pg_catalog;\n'+prep+'BEGIN;\n'+seed+execute+finish).encode())
 tables='public.dev08_fixture_record,public.dev08_fixture_idempotency_record,public.dev08_fixture_mutation_receipt,public.dev08_fixture_audit_event,public.dev08_fixture_event'
 run('reset',psql,('TRUNCATE '+tables+' CASCADE;').encode())
 run('global-owner-success',psql,('SET search_path=pg_catalog;\n'+prep+'BEGIN;\n'+seed.replace("'TENANT','fixture-tenant-a'","'GLOBAL_OWNER','fixture-owner-a'").replace('scope_kind,tenant_id,actor_id','scope_kind,global_owner_id,actor_id')+execute.replace("'TENANT','fixture-tenant-a'","'GLOBAL_OWNER','fixture-owner-a'")+finish).encode())
 run('reset-global-owner',psql,('TRUNCATE '+tables+' CASCADE;').encode())
 run('rollback',psql,(prep+'BEGIN;\n'+seed+execute+'ROLLBACK;').encode())
 run('after-rollback',psql,b'SELECT (SELECT count(*) FROM public.dev08_fixture_record)+(SELECT count(*) FROM public.dev08_fixture_idempotency_record)+(SELECT count(*) FROM public.dev08_fixture_mutation_receipt)+(SELECT count(*) FROM public.dev08_fixture_audit_event)+(SELECT count(*) FROM public.dev08_fixture_event) AS residual_rows;')
 run('mismatched-post-version',psql,(prep+'BEGIN;\n'+seed+execute.replace("'record',1,", "'record',2,")+"SELECT count(*) AS inserted_receipts FROM public.dev08_fixture_mutation_receipt; ROLLBACK;").encode())
 run('duplicate-audit',psql,(prep+'BEGIN;\n'+seed+execute+execute+"SELECT count(*) AS inserted_receipts FROM public.dev08_fixture_mutation_receipt; ROLLBACK;").encode())
 run('inject-audit-failure',psql,b"ALTER TABLE public.dev08_fixture_audit_event ADD CONSTRAINT s4_deny_audit CHECK(event_type <> 'dev08.fixture.mutated.v1');")
 run('audit-failure',psql,(prep+'BEGIN;\n'+seed+execute+finish).encode(),expected=3)
 run('after-audit-failure',psql,b'SELECT (SELECT count(*) FROM public.dev08_fixture_record)+(SELECT count(*) FROM public.dev08_fixture_idempotency_record)+(SELECT count(*) FROM public.dev08_fixture_mutation_receipt)+(SELECT count(*) FROM public.dev08_fixture_audit_event)+(SELECT count(*) FROM public.dev08_fixture_event) AS residual_rows;')
 assertions={
 'tenant_join': bool(re.search(r'joined_exact\s*\n-+\s*\n\s*t', (out/'success.stdout').read_text())),
 'global_owner_join': bool(re.search(r'joined_exact\s*\n-+\s*\n\s*t', (out/'global-owner-success.stdout').read_text())),
 'rollback_zero':bool(re.search(r'residual_rows\s*\n-+\s*\n\s*0', (out/'after-rollback.stdout').read_text())),
 'audit_failure_zero':bool(re.search(r'residual_rows\s*\n-+\s*\n\s*0', (out/'after-audit-failure.stdout').read_text())),
 'wrong_version_no_audit':bool(re.search(r'inserted_receipts\s*\n-+\s*\n\s*0', (out/'mismatched-post-version.stdout').read_text())),
 'duplicate_audit_no_second_receipt':bool(re.search(r'inserted_receipts\s*\n-+\s*\n\s*1', (out/'duplicate-audit.stdout').read_text())),
 }
 (out/'ASSERTIONS.json').write_text(json.dumps(assertions,indent=2)+'\n')
 assert all(assertions.values()), assertions
finally:
 run('cleanup',['docker','rm','-f','-v',name],expected=None)
 p=run('absence',['docker','ps','-a','--filter','name='+name,'--format','{{.Names}}'])
 assert not p.stdout.strip()
 (out/'COMMANDS.json').write_text(json.dumps(records,indent=2)+'\n')
 (out/'HASHES.json').write_text(json.dumps({p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in out.iterdir() if p.name!='HASHES.json'},indent=2)+'\n')
