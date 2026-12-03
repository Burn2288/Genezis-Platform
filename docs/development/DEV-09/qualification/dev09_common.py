"""DEV09 exact-source framework. No production authorization or implicit freeze."""
import sys;sys.dont_write_bytecode=True
import hashlib,json,re,subprocess
from pathlib import Path,PurePosixPath
ROOT=Path('docs/development/DEV-09')
H8='3bc87d5bd23a82f466fd85f2f1be389467006e9e'
D2='edc8f929ceea476e7a3a269e6417b69d10247f5f'
def git(repo,*args):return subprocess.check_output(['git','-C',str(repo),*args])
def sha(raw):return hashlib.sha256(raw).hexdigest()
def read(repo,path):return json.loads((repo/path).read_bytes())
def safe_path(value):
 assert type(value)is str and value and '\\'not in value and '\x00'not in value
 p=PurePosixPath(value);assert not p.is_absolute()and '..'not in p.parts and str(p)==value and value!='.'
 return value
def baseline(repo):
 path=ROOT/'fixtures/REGRESSION_BASELINE.json';b=read(repo,path)
 # Independently anchor baseline data to immutable H8 raw evidence.
 old=json.loads(git(repo,'show',H8+':docs/development/DEV-08/evidence/final/RESULT.json'))
 from collections import Counter
 assert b['h8']==H8 and b['d2_tree']==D2
 assert b['ordinary_counter']==dict(Counter(old['ordinary_names']))and sum(b['ordinary_counter'].values())==310
 for field,key in [('isolated_counter','isolated_name_executions'),('old_isolated_counter','old_isolated_name_executions'),('dev08_isolated_counter','new_isolated_name_executions')]:assert b[field]==old[key]
 assert sum(b['old_isolated_counter'].values())==160 and sum(b['dev08_isolated_counter'].values())==33 and sum(b['isolated_counter'].values())==193
 control=json.loads(git(repo,'show',H8+':docs/development/DEV-08/evidence/control/docs/development/DEV-08/qualification/control_binding.json'))
 pins=dict(control['old_program_sha256']);pins.update(control['new_program_sha256'])
 assert b['program_sha256']==pins and b['dev08_tamper_names']==control['native_tamper_controls']and len(set(b['dev08_tamper_names']))==37
 assert b['dev08_artifact_paths']==control['artifact_paths']and b['dev08_requirement_ids']==control['requirement_ids']
 assert b['legacy_row_counts']==[68,21,8,2]and b['admission_boundary']==[256,257]
 for p,h in pins.items():assert sha(git(repo,'show',H8+':'+p))==h and sha((repo/p).read_bytes())==h,'CHANGED_OLD_PROGRAM:'+p
 return b
def allowed_addition(p):
 safe_path(p)
 return p in {'crates/runtime/src/command_dispatch/mod.rs','crates/runtime/tests/dev09_dispatch_real.rs','.github/workflows/dev09-qualification.yml'}or p.startswith(('docs/development/DEV-09/','crates/runtime/src/command_dispatch/'))
def preservation(before,after,old_bytes=None,new_bytes=None):
 # Full historical H8 tree is retained, except Chief's append-only export and
 # explicitly authorized organizational instructions. No old test/fixture edits.
 for p,value in before.items():
  assert p in after,'H8_ENTRY_REMOVED:'+p
  if after[p]!=value:
   assert p in {'AGENTS.md','crates/runtime/src/lib.rs'},'H8_ENTRY_CHANGED:'+p
   assert after[p][:2]==('100644','blob')and value[:2]==('100644','blob')
   assert old_bytes is not None and new_bytes is not None
   assert new_bytes(p).startswith(old_bytes(p)),'NON_APPEND_ONLY:'+p
 for p,value in after.items():
  if p not in before:assert allowed_addition(p)and value[:2]==('100644','blob'),'UNAPPROVED_ADDITION:'+p
def source_tree(repo,source):
 assert re.fullmatch('[0-9a-f]{40}',source)
 assert git(repo,'rev-parse','HEAD').decode().strip()==source,'NOT_ACTUAL_HEAD'
 assert git(repo,'merge-base','--is-ancestor',H8,source)==b''
 from dev09_delivery import entries
 before=entries(repo,H8);after=entries(repo,source)
 preservation(before,after,lambda p:git(repo,'show',H8+':'+p),lambda p:git(repo,'show',source+':'+p))
 assert git(repo,'rev-parse',source+':docs/d2/v2').decode().strip()==D2
 assert not git(repo,'ls-tree','--name-only',source,'--',str(ROOT/'qualification/control_binding.json')),'CONTROL_MUST_BE_EXTERNAL'
 baseline(repo)
 return git(repo,'rev-parse',source+'^{tree}').decode().strip()
def source_pins(repo,source):
 paths=git(repo,'ls-tree','-r','--name-only',source,'--',str(ROOT/'qualification'),str(ROOT/'fixtures'),'crates/runtime/src/command_dispatch','crates/runtime/src/lib.rs','crates/runtime/tests/dev09_dispatch_real.rs','.github/workflows/dev09-qualification.yml',str(ROOT/'API_SEAMS.md'),str(ROOT/'ENGINEER_PROMPT.txt'),str(ROOT/'OWNERSHIP.md'),str(ROOT/'CRITERIA.md'),str(ROOT/'REQUIREMENTS_MATRIX.md'),str(ROOT/'DECISIONS.md'),str(ROOT/'BASELINE.json'),str(ROOT/'QUALIFICATION_AND_DELIVERY_CONTRACT.md')).decode().splitlines()
 out={}
 for p in paths:
  safe_path(p);assert '__pycache__'not in p and not p.endswith('.pyc')
  raw=git(repo,'show',source+':'+p);assert (repo/p).read_bytes()==raw;out[p]=sha(raw)
 return out
