import json,subprocess,sys,os,hashlib
from pathlib import Path
repo=Path('/workspace/s5-dev09-c2');out=Path('/tmp/dev09-c2-discovery-evidence');source='184a89c53557f676407c2e6328dbc9571a63876e';tree='8cb53d605cdf86bb27a6b9c06df9c9fef33e9981'
args=[sys.executable,str(repo/'docs/development/DEV-09/qualification/dev09_binding.py'),'--repo',str(repo),'--source',source,'--inventories',str(out/'discovery/INVENTORIES.json'),'--output',str(out/'control_proposal.json')]
p=subprocess.run(args,cwd=repo,env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'),capture_output=True)
(out/'proposal.stdout.txt').write_bytes(p.stdout);(out/'proposal.stderr.txt').write_bytes(p.stderr)
assert p.returncode==0
v=json.loads((out/'control_proposal.json').read_bytes());assert v['status']=='PROPOSED_NOT_FROZEN' and v['source']==source and v['tree']==tree and not v['production_ready'] and v['achieved_level']=='NONE'
record=dict(source=source,tree=tree,argv=args,actual_exit=p.returncode,status=v['status'],proposal_sha256=hashlib.sha256((out/'control_proposal.json').read_bytes()).hexdigest(),actual_control_frozen=False,qualification_authorized=False)
(out/'PROPOSAL_COMMAND.json').write_text(json.dumps(record,indent=2)+'\n')
def git(*args):return subprocess.check_output(['git','-C',str(repo),*args]).decode().strip()
state=dict(head=git('rev-parse','HEAD'),tree=git('rev-parse','HEAD^{tree}'),status_porcelain=git('status','--porcelain=v1'),tracked_diff=git('diff','--name-only'),index_diff=git('diff','--cached','--name-only'),untracked=git('ls-files','--others','--exclude-standard'))
assert state['head']==source and state['tree']==tree and not any(state[k]for k in ['status_porcelain','tracked_diff','index_diff','untracked'])
(out/'AFTER_PROPOSAL.json').write_text(json.dumps(state,indent=2)+'\n');print(json.dumps(record,indent=2))
