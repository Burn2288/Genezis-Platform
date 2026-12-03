#!/usr/bin/env python3
"""S2 exact numeric/fixed SQL checks; not full shared facade qualification."""
import argparse,hashlib,json,os,subprocess,time,uuid
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--source',required=True);p.add_argument('--output',required=True);a=p.parse_args()
repo=Path(subprocess.check_output(['git','rev-parse','--show-toplevel'],text=True).strip())
def git(*args):return subprocess.check_output(['git',*args],cwd=repo,text=True).strip()
source=git('rev-parse',a.source+'^{commit}');assert git('rev-parse','HEAD')==source
subprocess.run(['git','diff','--exit-code',source,'--','crates','apps','migrations','Cargo.toml','Cargo.lock','vendor','docs/development/DEV-08/fixtures/schema.sql'],cwd=repo,check=True,capture_output=True)
out=Path(a.output).resolve();out.mkdir(parents=True,exist_ok=True);records=[]
def run(label,args,env=None,data=None,check=True):
 r=subprocess.run(args,cwd=repo,env=env,input=data,capture_output=True);entry={'label':label,'argv':args,'exit_code':r.returncode}
 for n,b in [('stdout',r.stdout),('stderr',r.stderr)]:
  path=out/(label+'.'+n);path.write_bytes(b);entry[n]={'path':path.name,'sha256':hashlib.sha256(b).hexdigest()}
 records.append(entry)
 if check and r.returncode:raise RuntimeError(label+' failed; inspect fixed fixture evidence')
 return r
image='postgres@sha256:301bcb60b8a3ee4ab7e147932723e3abd1cef53516ce5210b39fd9fe5e3602ae';container='genezis-dev08-s2-'+uuid.uuid4().hex[:12];started=False
result={'status':'NOT_RUN','scope':'S2_TARGETED_NUMERIC_AND_REAL_FIXED_SQL_NOT_FACADE_ACCEPTANCE','source_commit':source,'source_tree':git('rev-parse',source+'^{tree}'),'image':image,'script_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'source_inputs':[],'shared_facade_authority_audit_replay_acceptance':'S5_PENDING','full_qualification':'NOT_RUN_BEFORE_INTEGRATION_FREEZE','production_authority':'UNAVAILABLE'}
for path in ['crates/runtime/src/postgres/'+x for x in ['record_version.rs','cas.rs','unit_of_work.rs','idempotency.rs','transaction_audit.rs','mod.rs']]+['docs/development/DEV-08/fixtures/schema.sql','Cargo.lock']:
 result['source_inputs'].append({'path':path,'entry':git('ls-tree',source,path),'sha256':hashlib.sha256((repo/path).read_bytes()).hexdigest()})
try:
 run('rustc-version',['rustc','--version']);run('cargo-version',['cargo','--version']);run('image',['docker','image','inspect',image,'--format','{{json .RepoDigests}}'])
 run('start',['docker','run','--name',container,'--rm','-d','-e','POSTGRES_HOST_AUTH_METHOD=trust','-p','127.0.0.1::5432',image]);started=True
 for _ in range(80):
  ready=subprocess.run(['docker','exec',container,'pg_isready','-U','postgres'],capture_output=True)
  if ready.returncode==0:break
  time.sleep(.25)
 else:raise RuntimeError('disposable PG not ready')
 run('server-version',['docker','exec',container,'psql','-X','-U','postgres','-t','-A','-c','SHOW server_version_num'])
 run('create-db',['docker','exec',container,'createdb','-U','postgres','genezis_dev08_s2_disposable'])
 run('exact-s5-schema',['docker','exec','-i',container,'psql','-X','-U','postgres','-d','genezis_dev08_s2_disposable','-v','ON_ERROR_STOP=1'],data=(repo/'docs/development/DEV-08/fixtures/schema.sql').read_bytes())
 port=int(run('port',['docker','port',container,'5432']).stdout.decode().strip().rsplit(':',1)[1]);env=dict(os.environ,GENEZIS_DEV08_S2_PORT=str(port));env['RUSTFLAGS']=(env.get('RUSTFLAGS','')+' --cfg dev08_real_qualification').strip()
 run('version-tests',['cargo','test','-p','genezis-runtime','--lib','postgres::record_version','--locked'])
 run('cas-tests',['cargo','test','-p','genezis-runtime','--lib','postgres::cas','--features','dev07-isolated-harness','--locked','--','--include-ignored'],env=env)
 result['status']='PASS_SCOPED_TARGETED'
finally:
 if started:result['container_removed']=run('cleanup',['docker','rm','-f',container],check=False).returncode==0
 result['commands']=records;(out/'EXECUTION.json').write_text(json.dumps(result,indent=2)+'\n')
print(result['status'])
