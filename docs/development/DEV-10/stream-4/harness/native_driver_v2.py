"""S4 focused native observer, not the shared S5 qualification runner.
Pins one immutable built test artifact; nested failure always fails this driver.
All keys/DB credentials are explicit disposable nonproduction fixtures.
"""
import base64, hashlib, json, os, pathlib, secrets, subprocess, sys, tempfile, time, uuid
from urllib.parse import urlunsplit
CASES = {
 'bootstrap': ('bootstrap_registry_dispatch_real_pg',[1,1,1,0,1,1,1,1]),
 'member': ('application_registry_dispatch_real_pg',[1,1,1,0,1,0,1,1]),
 'refresh': ('application_refresh_replay_changed_reuse_real_pg',[1,1,1,1,1,0,3,3]),
 'shared_refresh': ('application_refresh_same_dispatcher_real_pg',[1,1,1,1,1,0,3,3]),
 'expired': ('application_expired_access_refresh_shared_dispatcher_real_pg',[1,1,1,1,1,0,3,3]),
 'revoke': ('application_revoke_same_dispatcher_real_pg',[1,1,1,0,1,0,2,2]),
 'epoch': ('application_identity_epoch_changed_before_commit_real_pg',None),
 'audit': ('bootstrap_audit_failure_rolls_back_real_pg',None),
 'commit': ('bootstrap_commit_rejection_real_pg',None),
 'revoked': ('bootstrap_revoked_before_commit_real_pg',None),
 'deny': ('facade_untrusted_fields_and_cross_profile_refuse_before_handler_real_pg',None),
}
case, subject_file, output = sys.argv[1:]
assert case in CASES, 'unknown finite native case'
subject = json.loads(pathlib.Path(subject_file).read_text())
binary = pathlib.Path(subject['binary_path']); schema_path = pathlib.Path(subject['schema_path'])
assert hashlib.sha256(binary.read_bytes()).hexdigest() == subject['binary_sha256']
assert hashlib.sha256(schema_path.read_bytes()).hexdigest() == subject['schema_sha256']
out = pathlib.Path(output); out.mkdir(parents=True, exist_ok=False, mode=0o700)
subject['case'] = case; subject['driver_sha256'] = hashlib.sha256(pathlib.Path(__file__).read_bytes()).hexdigest()
(out/'SUBJECT.json').write_text(json.dumps(subject,indent=2)+'\n')
records=[]; containers=[]; suffix=uuid.uuid4().hex[:10]
net='dev10-s4-'+suffix; pg='dev10-s4-pg-'+suffix
D=['docker','--host=unix:///var/run/docker.sock']
denv={k:v for k,v in os.environ.items() if k not in {'DOCKER_HOST','DOCKER_CONTEXT','DOCKER_TLS','DOCKER_TLS_VERIFY','DOCKER_CERT_PATH'}}
def run(label,args,data=None,expected=0):
 p=subprocess.run(args,input=data,capture_output=True,env=denv)
 (out/(label+'.stdout')).write_bytes(p.stdout); (out/(label+'.stderr')).write_bytes(p.stderr)
 records.append({'label':label,'argv':args,'exit':p.returncode,'expected':expected})
 if expected is not None and p.returncode!=expected: raise RuntimeError(label+' unexpected exit '+str(p.returncode))
 return p
private=tempfile.TemporaryDirectory(prefix='dev10-s4-custody-'); cp=pathlib.Path(private.name)
try:
 run('daemon',D+['info','--format','{{.ServerVersion}}'])
 for label,tag in [('postgres','postgres:16.8-alpine'),('runtime','debian:trixie-slim')]:
  run('image-'+label,D+['image','inspect',tag,'--format','{{.Id}}'])
 inventory=run('test-inventory',[str(binary),'--list']).stdout.decode()
 test='identity::store::native_tests::'+CASES[case][0]
 assert test+': test' in inventory, 'exact ignored test absent'
 run('ca-gen',['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(cp/'ca.key'),'-out',str(cp/'ca.crt'),'-days','1','-subj','/CN=DEV10 isolated CA'])
 run('leaf-gen',['openssl','req','-newkey','rsa:2048','-nodes','-keyout',str(cp/'server.key'),'-out',str(cp/'server.csr'),'-subj','/CN=dev10-s4-db'])
 (cp/'ext').write_text('subjectAltName=DNS:dev10-s4-db\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n')
 run('leaf-sign',['openssl','x509','-req','-in',str(cp/'server.csr'),'-CA',str(cp/'ca.crt'),'-CAkey',str(cp/'ca.key'),'-CAcreateserial','-out',str(cp/'server.crt'),'-days','1','-extfile',str(cp/'ext')])
 # Public trust anchor must be readable by the actual UID10001 runtime.
 (cp/'ca.crt').chmod(0o644)
 run('network',D+['network','create',net])
 run('pg-create',D+['create','--name',pg,'--network',net,'--network-alias','dev10-s4-db','--tmpfs','/var/lib/postgresql/data','-e','POSTGRES_HOST_AUTH_METHOD=trust','postgres:16.8-alpine','sh','-c','chown postgres:postgres /tmp/server.key /tmp/server.crt; chmod 600 /tmp/server.key; exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key'])
 containers.append(pg)
 for name in ['server.key','server.crt']: run('pg-copy-'+name,D+['cp',str(cp/name),pg+':/tmp/'+name])
 run('pg-start',D+['start',pg])
 for _ in range(100):
  if subprocess.run(D+['exec',pg,'pg_isready','-h','127.0.0.1','-U','postgres'],capture_output=True,env=denv).returncode==0: break
  time.sleep(.1)
 else: raise RuntimeError('primary TCP readiness absent')
 psql=D+['exec','-i',pg,'psql','-h','127.0.0.1','-U','postgres','-X','-v','ON_ERROR_STOP=1','-At']
 run('schema',psql,schema_path.read_bytes())
 faults={
  'epoch': "CREATE FUNCTION dev10_identity.advance_epoch() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN UPDATE dev10_identity.internal_identity SET identity_epoch=identity_epoch+1,version=version+1,updated_at=clock_timestamp() WHERE id=NEW.actor_id; RETURN NEW; END $$; CREATE TRIGGER injected_epoch AFTER INSERT ON dev10_identity.session_audit FOR EACH ROW EXECUTE FUNCTION dev10_identity.advance_epoch();",
  'audit': "ALTER TABLE dev10_identity.session_audit ADD CONSTRAINT injected_audit CHECK(event_type <> 'dev10.session.mutated.v1') NOT VALID;",
  'commit': "CREATE FUNCTION dev10_identity.reject_commit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'synthetic deferred rejection' USING ERRCODE='23514'; END $$; CREATE CONSTRAINT TRIGGER injected_commit AFTER INSERT ON dev10_identity.session DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION dev10_identity.reject_commit();",
 }
 if case in faults: run('inject-fault',psql,faults[case].encode())
 tables=['internal_identity','provider_binding','session','session_refresh_use','identity_reservation','bootstrap_consume','session_receipt','session_audit']
 pairs=[]
 for table in tables: pairs.extend(["'"+table+"'","(SELECT coalesce(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text),'[]'::jsonb) FROM dev10_identity."+table+" t)"])
 full=("SELECT jsonb_build_object("+','.join(pairs)+")::text;").encode()
 run('before',psql,full)
 runtime='dev10-s4-probe-'+suffix
 # Current provisioning uses private files; earlier versions used argv.
 # Earlier recorded versions DID use private provisioning argv; this is not a
 # retroactive claim about those diagnostics. Publication uses redacted copies.
 password=secrets.token_urlsafe(24)
 (cp/'database.value').write_text(urlunsplit(('postgresql',f'postgres:{password}@dev10-s4-db:5432','/postgres','','')))
 (cp/'mac.value').write_text(base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip('='))
 (cp/'database.value').chmod(0o600);(cp/'mac.value').chmod(0o600)
 script='chmod 755 /run/dev10-secrets; mkdir -p /run/dev10-secrets/database /run/dev10-secrets/dev10_session_mac; cp /fixture-database /run/dev10-secrets/database/1; cp /fixture-mac /run/dev10-secrets/dev10_session_mac/1; rm /fixture-database /fixture-mac; chown 10001:10001 /run/dev10-secrets/database/1 /run/dev10-secrets/dev10_session_mac/1; chmod 600 /run/dev10-secrets/database/1 /run/dev10-secrets/dev10_session_mac/1; exec chroot --userspec=10001:10001 / /probe '+test+' --exact --ignored --nocapture'

 run('probe-create',D+['create','--name',runtime,'--network',net,'--tmpfs','/run/dev10-secrets','debian:trixie-slim','sh','-c',script]); containers.append(runtime)
 run('private-database-copy',D+['cp',str(cp/'database.value'),runtime+':/fixture-database'])
 run('private-mac-copy',D+['cp',str(cp/'mac.value'),runtime+':/fixture-mac'])
 run('probe-copy',D+['cp',str(binary),runtime+':/probe'])
 run('probe-ca',D+['cp',str(cp/'ca.crt'),runtime+':/ca.crt'])
 if case=='expired':
  run('probe-start',D+['start',runtime])
  shift=b"BEGIN; UPDATE dev10_identity.internal_identity SET created_at=created_at-interval '901 seconds',updated_at=updated_at-interval '901 seconds'; UPDATE dev10_identity.provider_binding SET created_at=created_at-interval '901 seconds',updated_at=updated_at-interval '901 seconds',verified_at=verified_at-interval '901 seconds'; UPDATE dev10_identity.session SET created_at=created_at-interval '901 seconds',updated_at=updated_at-interval '901 seconds',expires_at=expires_at-interval '901 seconds',last_activity_at=last_activity_at-interval '901 seconds',hard_expires_at=hard_expires_at-interval '901 seconds'; UPDATE dev10_identity.identity_reservation SET created_at=created_at-interval '901 seconds'; UPDATE dev10_identity.session_refresh_use SET created_at=created_at-interval '901 seconds',updated_at=updated_at-interval '901 seconds',used_at=used_at-interval '901 seconds',expires_at=expires_at-interval '901 seconds'; UPDATE dev10_identity.session_receipt SET created_at=created_at-interval '901 seconds'; UPDATE dev10_identity.session_audit SET created_at=created_at-interval '901 seconds'; COMMIT;"
  for phase in [1,2]:
   for _ in range(200):
    ready=subprocess.run(D+['exec',runtime,'test','-f',f'/tmp/dev10-shift-{phase}.ready'],capture_output=True,env=denv)
    if ready.returncode==0:break
    running=subprocess.run(D+['inspect','--format','{{.State.Running}}',runtime],capture_output=True,env=denv)
    if running.stdout.strip()!=b'true':raise RuntimeError('test exited before fixture phase '+str(phase))
    time.sleep(.025)
   else:raise RuntimeError('fixture phase readiness absent')
   run('phase-'+str(phase)+'-before',psql,full)
   run('phase-'+str(phase)+'-past-history',psql,shift)
   run('phase-'+str(phase)+'-after',psql,full)
   run('phase-'+str(phase)+'-resume',D+['exec',runtime,'touch',f'/tmp/dev10-shift-{phase}.go'])
  wait=run('probe-wait',D+['wait',runtime])
  nested_exit=int(wait.stdout.strip())
  probe=run('probe',D+['logs',runtime],expected=None)
 else:
  probe=run('probe',D+['start','-a',runtime],expected=None)
  nested_exit=probe.returncode
 run('after',psql,full)
 before=json.loads((out/'before.stdout').read_bytes()); after=json.loads((out/'after.stdout').read_bytes())
 expected=CASES[case][1]
 snapshot_ok=before==after if expected is None else [len(after[t]) for t in tables]==expected
 checks={'nested_probe_exit':nested_exit,'exact_one_test':b'test result: ok. 1 passed; 0 failed; 0 ignored;' in probe.stdout,'snapshot_or_exact_counts':snapshot_ok,'runtime_uid':10001,'no_host_port':True}
 (out/'ASSERTIONS.json').write_text(json.dumps(checks,indent=2)+'\n')
 assert nested_exit==0, 'nested native test failed'
 assert checks['exact_one_test'], 'exact one ignored test did not pass'
 assert snapshot_ok, 'durable observer mismatch'
 run('audit-receipt-joins',psql,b"SELECT count(*) FROM dev10_identity.session_receipt r JOIN dev10_identity.session_audit a ON a.receipt_id=r.id AND a.operation=r.operation AND a.actor_id=r.actor_id AND a.session_id=r.session_id AND a.session_version=r.session_version AND a.generation=r.generation;")
 assert int((out/'audit-receipt-joins.stdout').read_text())==len(after['session_receipt'])
 run('refresh-constraints',psql,b"SELECT pg_get_constraintdef(oid) FROM pg_constraint WHERE conrelid='dev10_identity.session_refresh_use'::regclass AND contype='u' ORDER BY 1;")
 assert (out/'refresh-constraints.stdout').read_text().splitlines()==['UNIQUE (hash_key_version, token_hash)','UNIQUE (session_id, generation)']
finally:
 if pg in containers: run('postgres-logs',D+['logs',pg],expected=None)
 for i,name in enumerate(reversed(containers)): run('cleanup-'+str(i),D+['rm','-f','-v',name],expected=None)
 removed=run('cleanup-network',D+['network','rm',net],expected=None).returncode
 private.cleanup()
 absent=run('absence',D+['ps','-a','--filter','name='+suffix,'--format','{{.Names}}']).stdout.strip()==b''
 cleanup={'containers_absent':absent,'private_certs_absent':not cp.exists(),'network_removed':removed==0,'no_host_port':True}
 (out/'CLEANUP.json').write_text(json.dumps(cleanup,indent=2)+'\n')
 (out/'COMMANDS.json').write_text(json.dumps(records,indent=2)+'\n')
 (out/'HASHES.json').write_text(json.dumps({p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in out.iterdir() if p.name!='HASHES.json'},indent=2)+'\n')
 assert all(cleanup.values()),'cleanup incomplete'
