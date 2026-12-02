"""Disposable containers/volumes; guarded operator output; no product CLI migration."""
import argparse,pathlib,subprocess,json,time,uuid,hashlib
p=argparse.ArgumentParser();p.add_argument('--output',required=True);p.add_argument('--range',action='store_true');p.add_argument('--atomic',action='store_true');p.add_argument('--blocked',action='store_true');a=p.parse_args();out=pathlib.Path(a.output);out.mkdir(parents=True,exist_ok=False)
label='dev07-s3-'+uuid.uuid4().hex;names={k:label+'-'+k for k in ['data','release','context','registry','inputs','tls','secrets','evidence']};commands=[]
mounts={'data':'/var/lib/postgresql/data','release':'/opt/genezis/release','context':'/etc/genezis/release-verifier','registry':'/etc/genezis/release-trust','inputs':'/inputs','tls':'/tls','secrets':'/run/dev07-s3/secrets','evidence':'/evidence'}
def run(name,argv):
 start=time.time();r=subprocess.run(argv,capture_output=True);commands.append({'id':name,'argv':argv,'exit':r.returncode,'seconds':round(time.time()-start,3)});(out/(name+'.stdout')).write_bytes(r.stdout);(out/(name+'.stderr')).write_bytes(r.stderr)
 if r.returncode:raise RuntimeError('Isolated step failed: '+name)
 return r.stdout
try:
 for k,v in names.items():run('volume-'+k,['docker','volume','create',v])
 argv=['docker','run','--rm','--network=none']
 for k,path in mounts.items():argv+=['--mount',f'type=volume,src={names[k]},dst={path}']
 run('provision',argv+['genezis-dev07-s3-targeted','provision-range' if a.range else 'provision-blocked' if a.blocked else 'provision'])
 argv=['docker','run','--name',label,'--network=none','--read-only','--cap-drop=ALL','--cap-add=DAC_OVERRIDE','--cap-add=SETUID','--cap-add=SETGID','--tmpfs','/tmp:rw,mode=1777','--tmpfs','/var/run/postgresql:rw,mode=1777']
 for k,path in mounts.items():argv+=['--mount',f'type=volume,src={names[k]},dst={path}'+(''if k in ['data','evidence']else',readonly')]
 try:run('execute',argv+['genezis-dev07-s3-targeted','execute-range' if a.range else 'execute-atomic' if a.atomic else 'execute-blocked' if a.blocked else 'execute'])
 finally:
  run('copy',['docker','cp',label+':/evidence/.',str(out)])
except Exception:
 (out/'RESULT.json').write_text(json.dumps({'status':'FAILED_ATTEMPT','commands':commands},indent=2)+'\n');raise
finally:
 subprocess.run(['docker','rm','-f',label],capture_output=True)
 for v in names.values():subprocess.run(['docker','volume','rm',v],capture_output=True)
result={'status':'TARGETED_ACTUAL_PG_COMPLETE_NOT_INSTALLATION_AUTHORITY','commands':commands,'application_READY':False,'cleanup':'container removed and disposable volumes removal requested','artifacts':{x.name:hashlib.sha256(x.read_bytes()).hexdigest()for x in out.iterdir()if x.name!='RESULT.json'}}
(out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n');print('Targeted PostgreSQL execution complete; artifacts guarded; cleanup complete')
