"""Create and dispose isolated real UID10001 filesystem/mount prerequisites."""
import argparse,hashlib,json,shutil,subprocess,uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from privacy import fixture_patterns, inspect, persist_checked
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);p.add_argument('--runtime-binary',type=Path);p.add_argument('--with-ttl',action='store_true');a=p.parse_args();out=a.output.resolve();assert not out.exists();out.mkdir(parents=True);tools=out/'tools';tools.mkdir();tools.chmod(0o755)
base=Path(__file__).resolve().parent
for src in [base/'secret_environment.py',base.parent/'fixtures/secret_cases.json']:
 shutil.copyfile(src,tools/src.name);(tools/src.name).chmod(0o644)
patterns=fixture_patterns(base.parent/'fixtures/secret_cases.json')
if a.runtime_binary:
 shutil.copyfile(a.runtime_binary,tools/'runtime-tests');(tools/'runtime-tests').chmod(0o755)
 # Match the host-built test binary ABI without changing the pinned tool image.
 libs=tools/'runtime-libs';libs.mkdir();libs.chmod(0o755)
 for lib in ['ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1']:
  shutil.copyfile(Path('/lib/x86_64-linux-gnu')/lib,libs/lib);(libs/lib).chmod(0o755)
steps=[];sha=lambda b:hashlib.sha256(b).hexdigest()
def run(id,argv):
 r=subprocess.run(argv,capture_output=True,timeout=90)
 # Validate both streams before persisting either stream or their hashes.
 inspect(r.stdout,patterns);inspect(r.stderr,patterns)
 for s,b in [('stdout',r.stdout),('stderr',r.stderr)]:
  persist_checked(out/(id+'.'+s+'.txt'),b,patterns)
 steps.append({'id':id,'argv':argv,'actual_exit':r.returncode,'expected_exit':0,'stdout_sha256':sha(r.stdout),'stderr_sha256':sha(r.stderr)});assert r.returncode==0,(id,r.returncode)
 return r.stdout
if a.with_ttl:assert a.runtime_binary,'TTL requires runtime binary'
name='genezis-dev06-s5-'+uuid.uuid4().hex;volumes=[name+'-root',name+'-child'];image='genezis-dev05-s5-tools:bookworm';result={'status':'UNAVAILABLE','steps':steps,'real_ttl_60_seconds':'NOT_RUN'}
if a.runtime_binary:result['runtime_inputs']=[{'name':p.relative_to(tools).as_posix(),'sha256':sha(p.read_bytes())}for p in sorted(tools.rglob('*'))if p.is_file()]
try:
 image=json.loads(run('image',['docker','image','inspect',image]))[0]['Id'];result['image_id']=image
 for i,v in enumerate(volumes):run('volume_'+str(i),['docker','volume','create',v])
 mount=['--mount','type=bind,src='+str(tools)+',dst=/tools,readonly','--mount','type=volume,src='+volumes[0]+',dst=/run/genezis-s5/secrets','--mount','type=volume,src='+volumes[1]+',dst=/run/genezis-s5/secrets/H_mount_crossing']
 run('provision',['docker','run','--rm','--network','none','--user','0:0',*mount,image,'python3','/tools/secret_environment.py','provision'])
 readonly=[s+',readonly'if s.startswith('type=volume,')else s for s in mount]
 b=run('check',['docker','run','--rm','--network','none','--read-only','--cap-drop','ALL','--user','10001:10001',*readonly,image,'python3','/tools/secret_environment.py','check']);result['capability']=json.loads(b);result['status']='REAL_UID10001_ENVIRONMENT_AVAILABLE_NOT_PRODUCT_QUALIFICATION'
 if a.runtime_binary:
  observed=run('resolver',['docker','run','--rm','--network','none','--read-only','--cap-drop','ALL','--user','10001:10001',*readonly,image,'/tools/runtime-libs/ld-linux-x86-64.so.2','--library-path','/tools/runtime-libs','/tools/runtime-tests','--ignored','--exact','dev06_g_h_m_real_uid10001_resolver_filesystem_corpus','--test-threads=1'])
  assert b'1 passed; 0 failed; 0 ignored' in observed,'explicit resolver test did not pass'
  result['status']='REAL_UID10001_RESOLVER_COMPONENT_PASS';result['product_resolver_executed']=True
  if a.with_ttl:
   # Independent writer uses the same isolated fixture volume. Product reader
   # retains read-only mounts, UID10001, no network and no capabilities.
   with ThreadPoolExecutor(max_workers=1) as pool:
    rotation=pool.submit(run,'rotate',['docker','run','--rm','--network','none','--user','0:0',*mount,image,'python3','/tools/secret_environment.py','rotate'])
    ttl=run('ttl',['docker','run','--rm','--network','none','--read-only','--cap-drop','ALL','--user','10001:10001',*readonly,image,'/tools/runtime-libs/ld-linux-x86-64.so.2','--library-path','/tools/runtime-libs','/tools/runtime-tests','--ignored','--exact','dev06_i_real_cache_expires_without_extending_on_hit','--test-threads=1'])
    rotation.result()
   assert b'1 passed; 0 failed; 0 ignored' in ttl,'explicit TTL test did not pass'
   result['real_ttl_60_seconds']='PASS'

except Exception as e:result['status']='UNAVAILABLE';result['failure']={'class':type(e).__name__,'detail':str(e)}
finally:
 run('cleanup',['docker','volume','rm',*volumes]);(out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({'status':result['status'],'product_resolver_executed':result.get('product_resolver_executed',False)}))
raise SystemExit(result['status']=='UNAVAILABLE')
