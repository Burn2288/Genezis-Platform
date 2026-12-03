import json,pathlib,subprocess,tempfile,secrets,shutil,hashlib,time,os
import argparse
parser=argparse.ArgumentParser()
for key in ('repo','output','artifacts','source-sha','source-tree'):parser.add_argument('--'+key,required=True)
a=parser.parse_args();root=pathlib.Path(a.repo).resolve();out=pathlib.Path(a.output).resolve()
assert subprocess.check_output(['git','-C',str(root),'rev-parse','HEAD'],text=True).strip()==a.source_sha
assert subprocess.check_output(['git','-C',str(root),'rev-parse','HEAD^{tree}'],text=True).strip()==a.source_tree
out.mkdir(exist_ok=False)
fixture=pathlib.Path(tempfile.mkdtemp(prefix='dev07-s1-private-'));fixture.chmod(0o755)
name='dev07-s1-'+secrets.token_hex(5);vol=name+'-tls';credvol=name+'-secret';dbvol=name+'-data';network=name+'-net';container=name+'-db';steps=[]
def run(id,argv,check=True,timeout=180):
 r=subprocess.run(argv,capture_output=True,timeout=timeout)
 # Never store credential/key generation output; fixed diagnostic on failure.
 if id not in ('ca','server-key','server-sign','wrong-ca'):
  (out/(id+'.stdout')).write_bytes(r.stdout);(out/(id+'.stderr')).write_bytes(r.stderr)
 steps.append({'id':id,'exit':r.returncode})
 if check and r.returncode:raise RuntimeError('step failed: '+id)
 return r
result={'status':'BLOCKED','source':subprocess.check_output(['git','-C',str(root),'rev-parse','HEAD'],text=True).strip(),'source_tree':subprocess.check_output(['git','-C',str(root),'rev-parse','HEAD^{tree}'],text=True).strip(),'steps':steps}
try:
 rows=[]
 for l in pathlib.Path(a.artifacts).read_text().splitlines():
  if l.startswith('{'):
   x=json.loads(l)
   if x.get('reason')=='compiler-artifact' and x.get('executable') and x.get('target',{}).get('name')=='genezis_runtime':rows.append(x['executable'])
 assert len(rows)==1
 binary=pathlib.Path(rows[0]);shutil.copyfile(binary,fixture/'runtime-tests');(fixture/'runtime-tests').chmod(0o755)
 for n in ('ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1'):
  shutil.copyfile(pathlib.Path('/lib/x86_64-linux-gnu')/n,fixture/n);(fixture/n).chmod(0o755)
 result['test_binary_sha256']=hashlib.sha256(binary.read_bytes()).hexdigest()
 image='postgres@sha256:301bcb60b8a3ee4ab7e147932723e3abd1cef53516ce5210b39fd9fe5e3602ae';result['image']=image
 run('ca',['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(fixture/'ca.key'),'-out',str(fixture/'ca.pem'),'-days','2','-subj','/CN=DEV07 S1 SYNTHETIC CA'])
 run('server-key',['openssl','req','-newkey','rsa:2048','-nodes','-keyout',str(fixture/'server.key'),'-out',str(fixture/'server.csr'),'-subj','/CN=dev07-s1-db'])
 (fixture/'extensions').write_text('subjectAltName=DNS:dev07-s1-db\nextendedKeyUsage=serverAuth\n')
 run('server-sign',['openssl','x509','-req','-in',str(fixture/'server.csr'),'-CA',str(fixture/'ca.pem'),'-CAkey',str(fixture/'ca.key'),'-CAcreateserial','-out',str(fixture/'server.crt'),'-days','2','-extfile',str(fixture/'extensions')])
 run('wrong-ca',['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(fixture/'wrong.key'),'-out',str(fixture/'wrong-ca.pem'),'-days','2','-subj','/CN=WRONG SYNTHETIC CA'])
 password=secrets.token_hex(24);(fixture/'password').write_text(password)
 (fixture/'credential').write_text('postgresql://synthetic:'+password+'@dev07-s1-db:5432/synthetic')
 for p in fixture.iterdir():
  if p.name not in ('runtime-tests','ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1'):p.chmod(0o644)
 run('network',['docker','network','create','--internal',network])
 for i,v in enumerate((vol,credvol,dbvol)):run('volume'+str(i),['docker','volume','create',v])
 provision='cp /inputs/server.key /tls/server.key; cp /inputs/server.crt /tls/server.crt; cp /inputs/ca.pem /tls/ca.pem; chown 999:999 /tls/server.key; chmod 600 /tls/server.key; mkdir /secret/database; cp /inputs/credential /secret/database/1; chown -R 10001:10001 /secret; chmod 700 /secret /secret/database; chmod 600 /secret/database/1'
 run('provision',['docker','run','--rm','--network','none','--user','0:0','--mount',f'type=bind,src={fixture},dst=/inputs,readonly','--mount',f'type=volume,src={vol},dst=/tls','--mount',f'type=volume,src={credvol},dst=/secret','--entrypoint','sh',image,'-ec',provision])
 run('db-start',['docker','run','-d','--name',container,'--network',network,'--network-alias','dev07-s1-db','--network-alias','wrong-name','--mount',f'type=volume,src={dbvol},dst=/var/lib/postgresql/data','--mount',f'type=volume,src={vol},dst=/tls,readonly','--mount',f'type=bind,src={fixture},dst=/inputs,readonly','-e','POSTGRES_USER=synthetic','-e','POSTGRES_DB=synthetic','-e','POSTGRES_PASSWORD_FILE=/inputs/password',image,'postgres','-c','ssl=on','-c','ssl_cert_file=/tls/server.crt','-c','ssl_key_file=/tls/server.key'])
 for i in range(40):
  r=subprocess.run(['docker','exec',container,'pg_isready','-U','synthetic','-d','synthetic'],capture_output=True)
  if r.returncode==0:break
  time.sleep(0.25)
 else:raise RuntimeError('DB readiness failed')
 run('real-tls',['docker','run','--rm','--network',network,'--read-only','--cap-drop','ALL','--user','10001:10001','--mount',f'type=bind,src={fixture},dst=/inputs,readonly','--mount',f'type=volume,src={credvol},dst=/run/dev07-s1-secrets,readonly','--entrypoint','/inputs/ld-linux-x86-64.so.2',image,'--library-path','/inputs','/inputs/runtime-tests','--ignored','--exact','postgres::connection::tests::real_postgres_tls_resolved_credential_and_identity_negatives','--nocapture'],timeout=120)
 result['status']='REAL_PG16_8_TLS_TARGETED_COMPLETE'
except Exception as e:result['failure_class']=type(e).__name__
finally:
 run('cleanup-db',['docker','rm','-f',container],False)
 run('cleanup-volumes',['docker','volume','rm',vol,credvol,dbvol],False)
 run('cleanup-network',['docker','network','rm',network],False)
 shutil.rmtree(fixture)
 result['private_fixture_removed']=not fixture.exists()
 result['artifact_sha256']={p.name:hashlib.sha256(p.read_bytes()).hexdigest()for p in out.iterdir()if p.is_file()}
 (out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
 print(json.dumps({'status':result['status'],'private_fixture_removed':result['private_fixture_removed']}))
 raise SystemExit(result['status']!='REAL_PG16_8_TLS_TARGETED_COMPLETE')
