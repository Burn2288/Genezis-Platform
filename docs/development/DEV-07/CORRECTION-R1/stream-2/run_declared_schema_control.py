#!/usr/bin/env python3
"""One focused declared-empty-schema compatibility control; not full replay."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time
import uuid

p=argparse.ArgumentParser()
p.add_argument('--source',required=True)
p.add_argument('--output',required=True)
a=p.parse_args()
repo=Path(subprocess.check_output(['git','rev-parse','--show-toplevel'],text=True).strip())
def git(*args):return subprocess.check_output(['git',*args],cwd=repo,text=True).strip()
source=git('rev-parse',a.source+'^{commit}')
assert git('rev-parse','HEAD')==source
subprocess.run(['git','diff','--exit-code',source,'--','crates','migrations','Cargo.toml','Cargo.lock','vendor','apps'],cwd=repo,check=True,capture_output=True)
out=Path(a.output).resolve();out.mkdir(parents=True,exist_ok=True)
commands=[]
def run(label,args,check=True,env=None):
 r=subprocess.run(args,cwd=repo,env=env,capture_output=True)
 entry={'label':label,'argv':args,'exit_code':r.returncode}
 for name,body in [('stdout',r.stdout),('stderr',r.stderr)]:
  path=out/(label+'.'+name);path.write_bytes(body)
  entry[name]={'path':path.name,'sha256':hashlib.sha256(body).hexdigest()}
 commands.append(entry)
 if check and r.returncode:raise RuntimeError(label+' failed; see captured fixture evidence')
 return r
image='postgres@sha256:301bcb60b8a3ee4ab7e147932723e3abd1cef53516ce5210b39fd9fe5e3602ae'
container='genezis-r1-s2-'+uuid.uuid4().hex[:12]
result={'status':'NOT_RUN','scope':'ONE_DECLARED_EMPTY_SCHEMA_COMPATIBILITY_CONTROL','source_commit':source,'source_tree':git('rev-parse',source+'^{tree}'),'image':image,'script_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'production_admission':'CLOSED','TLS_qualification':False,'signed_executor_startup_acceptance':'S5_PENDING','full_qualification':'NOT_RUN_BEFORE_CHIEF_FREEZE','source_inputs':[]}
for path in ['crates/runtime/src/postgres/inspection.rs','crates/runtime/src/postgres/inspection_tests.rs','crates/runtime/src/postgres/migration.rs','crates/runtime/src/postgres/migration_tests.rs','migrations/phase0.sql','Cargo.lock']:
 result['source_inputs'].append({'path':path,'entry':git('ls-tree',source,path),'sha256':hashlib.sha256((repo/path).read_bytes()).hexdigest()})
started=False
try:
 run('rustc-version',['rustc','--version']);run('cargo-version',['cargo','--version'])
 run('image',['docker','image','inspect',image,'--format','{{json .RepoDigests}}'])
 run('start',['docker','run','--name',container,'--rm','-d','-e','POSTGRES_HOST_AUTH_METHOD=trust','-p','127.0.0.1::5432',image]);started=True
 for _ in range(80):
  ready=subprocess.run(['docker','exec',container,'pg_isready','-U','postgres'],capture_output=True)
  if ready.returncode==0:break
  time.sleep(.25)
 else:raise RuntimeError('disposable PostgreSQL unavailable')
 run('server-version',['docker','exec',container,'psql','-X','-U','postgres','-t','-A','-c','SHOW server_version_num'])
 for db in ['genezis_dev07_s2_declared_schema']:
  run('create-'+db,['docker','exec',container,'createdb','-U','postgres',db])
 mapping=run('port',['docker','port',container,'5432']).stdout.decode().strip()
 port=int(mapping.rsplit(':',1)[1])
 run('targeted-tests',['cargo','test','-p','genezis-runtime','--lib','postgres::inspection::tests::real_postgres_r1_declared_empty_schema_contract','--locked','--','--exact','--ignored'],env=dict(os.environ,GENEZIS_DEV07_S2_PORT=str(port)))
 result['status']='PASS_SCOPED_TARGETED'
finally:
 if started:
  removed=run('cleanup',['docker','rm','-f',container],check=False)
  result['container_removed']=removed.returncode==0
 result['commands']=commands
 (out/'EXECUTION.json').write_text(json.dumps(result,indent=2)+'\n')
print(result['status'])
