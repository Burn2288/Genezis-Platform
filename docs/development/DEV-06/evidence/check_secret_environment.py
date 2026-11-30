"""Create and dispose isolated real UID10001 filesystem/mount prerequisites."""
import argparse,hashlib,json,shutil,subprocess,uuid
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);a=p.parse_args();out=a.output.resolve();assert not out.exists();out.mkdir(parents=True);tools=out/'tools';tools.mkdir();tools.chmod(0o755)
base=Path(__file__).resolve().parent
for src in [base/'secret_environment.py',base.parent/'fixtures/secret_cases.json']:
 shutil.copyfile(src,tools/src.name);(tools/src.name).chmod(0o644)
steps=[];sha=lambda b:hashlib.sha256(b).hexdigest()
def run(id,argv):
 r=subprocess.run(argv,capture_output=True,timeout=60)
 for s,b in [('stdout',r.stdout),('stderr',r.stderr)]:
  assert b'DEV06_S5_PRIVATE_VALUE'not in b,'private fixture value in process output; publication blocked'
  (out/(id+'.'+s+'.txt')).write_bytes(b)
 steps.append({'id':id,'argv':argv,'actual_exit':r.returncode,'expected_exit':0,'stdout_sha256':sha(r.stdout),'stderr_sha256':sha(r.stderr)});assert r.returncode==0,(id,r.returncode)
 return r.stdout
name='genezis-dev06-s5-'+uuid.uuid4().hex;volumes=[name+'-root',name+'-child'];image='genezis-dev05-s5-tools:bookworm';result={'status':'UNAVAILABLE','steps':steps}
try:
 for i,v in enumerate(volumes):run('volume_'+str(i),['docker','volume','create',v])
 mount=['--mount','type=bind,src='+str(tools)+',dst=/tools,readonly','--mount','type=volume,src='+volumes[0]+',dst=/run/genezis-s5/secrets','--mount','type=volume,src='+volumes[1]+',dst=/run/genezis-s5/secrets/H_mount_crossing']
 run('provision',['docker','run','--rm','--network','none','--user','0:0',*mount,image,'python3','/tools/secret_environment.py','provision'])
 readonly=[s+',readonly'if s.startswith('type=volume,')else s for s in mount]
 b=run('check',['docker','run','--rm','--network','none','--read-only','--cap-drop','ALL','--user','10001:10001',*readonly,image,'python3','/tools/secret_environment.py','check']);result['capability']=json.loads(b);result['status']='REAL_UID10001_ENVIRONMENT_AVAILABLE_NOT_PRODUCT_QUALIFICATION'
except Exception as e:result['failure']={'class':type(e).__name__,'detail':str(e)}
finally:
 run('cleanup',['docker','volume','rm',*volumes]);(out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({'status':result['status'],'product_resolver_executed':False}))
raise SystemExit(result['status']=='UNAVAILABLE')
