import pathlib,subprocess,os,json,hashlib,re
root=pathlib.Path(__file__).resolve().parent
build=json.loads((root.parent/'compose-10/RECORD.json').read_text())
exe=pathlib.Path(build['test_executable'][0]);test='identity::session::prepared_tests::actual_custody_prepares_mac_without_raw_key_and_retired_resolver_epoch_denies'
env=os.environ.copy()
for k in ['DOCKER_HOST','DOCKER_CONTEXT','DOCKER_TLS','DOCKER_TLS_VERIFY','DOCKER_CERT_PATH']:env.pop(k,None)
docker=['docker','--host=unix:///var/run/docker.sock']
records=[]
def public_command(label,args,exit_code):
 # Actual provisioning argv is private execution input, never public diagnostics.
 private=label in {'create','probe-create','pg-create'} or any(isinstance(a,str) and ('postgresql://' in a or 'postgres://' in a or ('dev10_session' in a and ('base64' in a or 'printf' in a))) for a in args)
 if private:
  return {'name':label,'command':['PRIVATE_PROVISIONING_ARGV_REDACTED',label],'exit_code':exit_code,'public_argv':'REDACTED_COPY_NOT_ORIGINAL_ARGV','original_argv_sha256':hashlib.sha256(json.dumps(args,ensure_ascii=False,separators=(',',':')).encode()).hexdigest(),'argv_hash_encoding':'SHA256(UTF8 JSON array, ensure_ascii=false, separators=comma/colon, no newline)'}
 return {'name':label,'command':args,'exit_code':exit_code}
def run(name,args,check=True):
 p=subprocess.run(args,env=env,capture_output=True)
 (root/(name+'.stdout')).write_bytes(p.stdout);(root/(name+'.stderr')).write_bytes(p.stderr)
 records.append(public_command(name,args,p.returncode))
 if check and p.returncode:raise RuntimeError(name+' failed '+str(p.returncode))
 return p
name='dev10-s3-mounted-'+str(os.getpid())
# No secret literal/bytes in argv, env, host files or logs. Key is generated in
# the ephemeral private layer and removed with this own container.
script='''set -eu
mkdir -p /run/dev10-s3-secret-fixture/dev10_session_mac /run/dev10-s3-secret-fixture/empty
chmod 0755 /run/dev10-s3-secret-fixture /run/dev10-s3-secret-fixture/dev10_session_mac /run/dev10-s3-secret-fixture/empty
umask 077
head -c 32 /dev/urandom | base64 -w0 | tr '+/' '-_' | tr -d '=' > /run/dev10-s3-secret-fixture/dev10_session_mac/1
chmod 0600 /run/dev10-s3-secret-fixture/dev10_session_mac/1
chown -R 10001:10001 /run/dev10-s3-secret-fixture
chmod 0555 /tmp/s3-test /tmp/ld-linux-x86-64.so.2 /tmp/*.so*
exec setpriv --reuid=10001 --regid=10001 --clear-groups /tmp/ld-linux-x86-64.so.2 --library-path /tmp /tmp/s3-test --exact '''+test+''' --ignored --nocapture
'''
error=None
try:
 image='genezis-closure-s3-probes:latest'
 image_id=run('image',docker+['image','inspect','--format','{{.Id}}',image]).stdout.decode().strip()
 deps=run('ldd',['ldd',str(exe)]).stdout.decode()
 libs=set(re.findall(r'(?:=>\s+|^\s*)(/\S+)',deps,re.M))
 loader='/lib64/ld-linux-x86-64.so.2';libs.add(loader)
 run('create',docker+['create','--name',name,'--network=none','--user','0','--entrypoint','/bin/sh',image,'-c',script])
 run('copy-test',docker+['cp',str(exe),name+':/tmp/s3-test'])
 library_hashes={}
 for i,lib in enumerate(sorted(libs)):
  real=pathlib.Path(lib).resolve();library_hashes[lib]=hashlib.sha256(real.read_bytes()).hexdigest()
  run('copy-lib-'+str(i),docker+['cp',str(real),name+':/tmp/'+pathlib.Path(lib).name])
 run('probe',docker+['start','-a',name])
except Exception as e:error=str(e)
finally:
 run('cleanup',docker+['rm','-f',name],False)
 absent=run('absence',docker+['container','inspect','--format','{{.Id}}',name],False)
 (root/'RECORD.json').write_text(json.dumps({'build_subject':build['source'],'build_tree':build['tree'],'executable_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'image_id':locals().get('image_id'),'host_runtime_libraries':locals().get('library_hashes'),'test':test,'commands':records,'error':error,'cleanup_absent':absent.returncode!=0,'scope':'One actual UID10001 file/strict SecretResolver/prepared-MAC unit test; no PG/writer/integration qualification'},indent=2)+'\n')
print(json.dumps({'error':error,'cleanup_absent':absent.returncode!=0,'probe_exit':next((r['exit_code'] for r in records if r['name']=='probe'),None)}))
if error:raise SystemExit(1)
