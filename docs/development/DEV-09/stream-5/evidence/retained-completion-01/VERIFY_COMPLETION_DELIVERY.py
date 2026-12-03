import sys;sys.dont_write_bytecode=True
import json,re,hashlib,subprocess
from pathlib import Path
repo=Path('/workspace/s5-dev09-completion');execution=Path('/workspace/s5-dev09-c2');root=Path('/tmp/dev09-completion-delivery')
sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'));import dev09_completion as c
commands=json.loads((root/'COMMANDS.json').read_bytes());assert [v['mode']for v in commands]==['complete','seal','collect']and all(v['actual_exit']==0 for v in commands)
traces={}
for mode in ['complete','seal','collect']:
 calls=[];entry=0;summary=0
 for line in(root/(mode+'.execve.txt')).read_text().splitlines():
  if 'execve('not in line and 'execveat('not in line:continue
  assert '<unfinished ...>'not in line and 'execveat('not in line
  m=re.search(r'execve\("([^"\n]+)", (\[.*\]), 0x[^\n]*\) = (.*)$',line);assert m,line
  argv=json.loads(m[2]);name=Path(m[1]).name
  if name in('python','python3'):
   assert argv[1]==str(repo/c.PROGRAM)or argv[1]==str(execution/'docs/development/DEV-07/qualification/legacy_summary.py')
   if argv[1]==str(repo/c.PROGRAM):
    assert argv[2]==mode
    if m[3]=='0':entry+=1
   elif m[3]=='0':summary+=1
  else:
   assert name=='git';words=argv[1:];verb=words[2]if len(words)>2 and words[0]=='-C'else words[0];assert verb in {'show','rev-parse','ls-tree','status','diff','ls-files','cat-file','merge-base'}
  if m[3]=='0':calls.append(argv)
 assert entry==1 and summary>=1
 traces[mode]=dict(successful_execve=len(calls),entrypoints=entry,legacy_summary=summary,sha256=hashlib.sha256((root/(mode+'.execve.txt')).read_bytes()).hexdigest())
package=root/'published';facts=json.loads((package/'FACTS_DERIVED.json').read_bytes());core={p:json.loads((package/p).read_bytes())for p in ['CONTROL.json','COMPLETION.json','APPLICABILITY.json','REQUIREMENTS_DERIVED.json','FACTS_DERIVED.json']}
c.package_check(package,core,repo,execution,True)
assert c.file_set(package,set(c.FILES))==set(c.FILES)
for r in [repo,execution]:assert not subprocess.check_output(['git','-C',str(r),'status','--porcelain'])
source=c.head(repo);tree=c.tree(repo,source);assert source=='4c2d6210c4f6e6ad2e6f208fa4bf4f6a6f19a5b0'
value=dict(status='FINAL_LOCAL_RETAINED_COMPLETION_VERIFIED',source=source,tree=tree,execution=c.EXECUTION,control_status=core['CONTROL.json']['status'],package_files=list(c.FILES),package_hashes=json.loads((package/'MANIFEST.json').read_bytes())['hashes'],actual_original_counts=dict(regression_ordinary=sum(facts['retained_ordinary'].values()),regression_isolated=sum(facts['retained_isolated'].values()),module=sum(facts['module_counter'].values()),native=sum(facts['native_counter'].values())),metadata_negatives=len(json.loads((root/'metadata.stdout.json').read_bytes())['negative_checks']),control_input_negatives=len(json.loads((root/'control-negatives.stdout.json').read_bytes())['negative_checks']),dedicated_package_corruptions=len(json.loads((package/'SELF_CHECK_DERIVED.json').read_bytes())['rejected']),traces=traces,clone_path_replay=json.loads((root/'clone-replay.stdout.json').read_bytes())['status'],source_clean=True,execution_clean=True,controlled_ci='NOT_RUN',c3_freeze='NOT_CREATED',product_test_bodies_executed=False,production_ready=False,achieved_level='NONE')
(root/'FINAL_VERIFICATION.json').write_text(json.dumps(value,indent=2)+'\n');print(json.dumps({k:v for k,v in value.items()if k not in('package_hashes','execution')},indent=2))
