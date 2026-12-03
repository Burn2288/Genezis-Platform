import sys;sys.dont_write_bytecode=True
import json,hashlib,os,subprocess,time
from pathlib import Path
root=Path('/tmp/dev09-c3-readback');repo=Path('/workspace/s5-dev09-completion');execution=Path('/workspace/s5-dev09-c2');package=root/'package';control=Path('/tmp/c3-frozen-completion-control.json');binding=Path('/tmp/dev09-c2-official-binding.json');original=Path('/workspace/attachments/cb808bb6-731c-4e50-ae91-9c583e65dfea/c2-partial.zip')
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def git(r,*args):return subprocess.check_output(['git','-C',str(r),*args]).decode().strip()
def snapshot(r):return dict(head=git(r,'rev-parse','HEAD'),tree=git(r,'rev-parse','HEAD^{tree}'),status=git(r,'status','--porcelain=v1'))
def files():
 result={}
 for p in package.rglob('*'):
  assert not p.is_symlink()and(p.is_file()or p.is_dir())
  if p.is_file():result[p.relative_to(package).as_posix()]=sha(p)
 return result
before=dict(execution=snapshot(execution),candidate=snapshot(repo),verifier=snapshot(repo),package_hashes=files(),original_c2_zip_sha256=sha(original),original_c2_binding_sha256=sha(binding),c3_frozen_control_sha256=sha(control))
assert before['execution']['head']=='184a89c53557f676407c2e6328dbc9571a63876e'and before['verifier']['head']=='4c2d6210c4f6e6ad2e6f208fa4bf4f6a6f19a5b0'
assert not before['execution']['status']and not before['verifier']['status']
assert before['original_c2_zip_sha256']=='4f1157ac8344ed9c55d1cae848ad7658f65702099453b0aaf30f8f073539f892'
assert control.read_bytes()==subprocess.check_output(['git','-C',str(repo),'show','0fd17b9161e964ae86a03e33bfa5bb6bac4d4400:docs/development/DEV-09/qualification/completion_control.json'])
(root/'BEFORE.json').write_text(json.dumps(before,indent=2)+'\n')
assert not(root/'COMMAND.json').exists(),'COLLECT_ALREADY_ATTEMPTED'
argv=['strace','-f','-qq','-s','65535','-e','trace=execve,execveat','-o',str(root/'collect.execve.txt'),sys.executable,str(repo/'docs/development/DEV-09/qualification/dev09_completion.py'),'collect','--execution-repo',str(execution),'--candidate-repo',str(repo),'--verifier-repo',str(repo),'--execution-binding',str(binding),'--control',str(control),'--archive',str(original),'--input',str(package)]
started=time.monotonic();p=subprocess.run(argv,cwd=repo,env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'),capture_output=True)
(root/'collect.stdout.txt').write_bytes(p.stdout);(root/'collect.stderr.txt').write_bytes(p.stderr)
command=dict(argv=argv,actual_exit=p.returncode,duration_seconds=time.monotonic()-started,collect_invocations=1,local_review=False,source_modified=False,product_test_bodies_executed=False)
(root/'COMMAND.json').write_text(json.dumps(command,indent=2)+'\n')
after=dict(execution=snapshot(execution),candidate=snapshot(repo),verifier=snapshot(repo),package_hashes=files(),original_c2_zip_sha256=sha(original),original_c2_binding_sha256=sha(binding),c3_frozen_control_sha256=sha(control))
(root/'AFTER.json').write_text(json.dumps(after,indent=2)+'\n');assert before==after,'READBACK_INPUT_CHANGED'
print(json.dumps(command,indent=2));assert p.returncode==0
