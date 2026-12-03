import sys;sys.dont_write_bytecode=True
import copy,json,os,subprocess,tempfile
from pathlib import Path
repo=Path('/workspace/s5-dev09-completion');execution=Path('/workspace/s5-dev09-c2');root=Path('/tmp/dev09-completion-delivery');binding=Path('/tmp/dev09-c2-official-binding.json');archive=Path('/workspace/attachments/cb808bb6-731c-4e50-ae91-9c583e65dfea/c2-partial.zip')
sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'));import dev09_completion as c
control=json.loads((root/'control-proposed.json').read_bytes());rejected=[]
p=subprocess.run([sys.executable,'-O',str(repo/c.PROGRAM),'--help'],capture_output=True,env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'))
assert p.returncode==1 and b'OPTIMIZATION_FORBIDDEN'in p.stderr
(root/'optimized.stdout.txt').write_bytes(p.stdout);(root/'optimized.stderr.txt').write_bytes(p.stderr);rejected.append('optimized-verifier')
c.audited_children(execution)
def reject(name,fn):
 try:fn()
 except (AssertionError,KeyError,ValueError):rejected.append(name)
 else:raise AssertionError('ACCEPTED:'+name)
mutations=[('wrong-execution-source',lambda v:v['execution'].update(source='0'*40)),('wrong-verifier-source',lambda v:v.update(verifier_source='0'*40)),('wrong-candidate-tree',lambda v:v.update(applicable_candidate_tree='0'*40)),('expanded-report-allowlist',lambda v:v['reviewed_allowlist'].append('Cargo.toml')),('forged-program-pin',lambda v:v['program_sha256'].update({c.PROGRAM:'0'*64})),('forged-binding-pin',lambda v:v.update(execution_binding_sha256='0'*64)),('wrong-execution-control',lambda v:v['execution'].update(control='0'*40)),('false-readiness',lambda v:v.update(ready=True))]
for name,fn in mutations:
 bad=copy.deepcopy(control);fn(bad);reject(name,lambda bad=bad:c.control_check(bad,execution,repo,repo,binding,True))
reject('proposed-control-has-no-ci-authority',lambda:c.control_check(control,execution,repo,repo,binding,False))
old=os.environ.get('GITHUB_ACTIONS');os.environ['GITHUB_ACTIONS']='true'
try:reject('local-review-forbidden-in-ci',lambda:c.control_check(control,execution,repo,repo,binding,True))
finally:
 if old is None:os.environ.pop('GITHUB_ACTIONS')
 else:os.environ['GITHUB_ACTIONS']=old
with tempfile.TemporaryDirectory(prefix='completion-input-negative-')as tmp:
 d=Path(tmp);bad=d/'bad.zip';data=bytearray(archive.read_bytes());data[-1]^=1;bad.write_bytes(data)
 reject('official-zip-digest-corruption',lambda:c.unpack(bad,d/'out',c.guard_for(execution)))
 link=d/'symlink.zip';link.symlink_to(archive);reject('symlink-original-zip',lambda:c.unpack(link,d/'out',c.guard_for(execution)))
 fifo=d/'fifo.zip';os.mkfifo(fifo);reject('nonregular-original-zip',lambda:c.unpack(fifo,d/'out',c.guard_for(execution)))
print(json.dumps(dict(status='CONTROL_AND_INPUT_NEGATIVES_VERIFIED',source=c.head(repo),negative_checks=rejected,product_test_bodies_executed=False,control_created='PROPOSED_ONLY',production_ready=False,achieved_level='NONE'),indent=2))
