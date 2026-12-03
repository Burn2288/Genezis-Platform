import json,os,subprocess,sys,time,hashlib
from pathlib import Path
repo=Path('/workspace/s5-dev09-c2');out=Path('/tmp/dev09-c2-discovery-evidence');out.mkdir(exist_ok=False)
source='184a89c53557f676407c2e6328dbc9571a63876e';tree='8cb53d605cdf86bb27a6b9c06df9c9fef33e9981'
def git(*args):return subprocess.check_output(['git','-C',str(repo),*args]).decode().strip()
def guard():
 state={'head':git('rev-parse','HEAD'),'tree':git('rev-parse','HEAD^{tree}'),'status_porcelain':git('status','--porcelain=v1'),'tracked_diff':git('diff','--name-only'),'index_diff':git('diff','--cached','--name-only'),'untracked':git('ls-files','--others','--exclude-standard')}
 assert state['head']==source and state['tree']==tree and not any(state[k]for k in ['status_porcelain','tracked_diff','index_diff','untracked'])
 return state
before=guard();(out/'BEFORE.json').write_text(json.dumps(before,indent=2)+'\n')
env=os.environ.copy();env.update(CARGO_HOME='/workspace/dev01-s5-tools/cargo',RUSTUP_HOME='/workspace/dev01-s5-tools/rustup',PYTHONDONTWRITEBYTECODE='1');env['PATH']='/workspace/dev01-s5-tools/cargo/bin:'+env.get('PATH','')
argv=['/usr/bin/strace','-f','-qq','-s','65535','-e','trace=execve,execveat','-o',str(out/'execve.txt'),sys.executable,str(repo/'docs/development/DEV-09/qualification/dev09_discover.py'),'--repo',str(repo),'--output',str(out/'discovery'),'--native']
start=time.monotonic();p=subprocess.run(argv,cwd=repo,env=env,capture_output=True)
(out/'stdout.txt').write_bytes(p.stdout);(out/'stderr.txt').write_bytes(p.stderr)
record={'source':source,'tree':tree,'argv':argv,'actual_exit':p.returncode,'duration_seconds':time.monotonic()-start,'test_bodies_authorized':False,'source_modified':False,'control_frozen':False,'full_ci_executed':False}
(out/'COMMAND.json').write_text(json.dumps(record,indent=2)+'\n');(out/'AFTER.json').write_text(json.dumps(guard(),indent=2)+'\n')
assert p.returncode==0
print(json.dumps(record,indent=2))
