"""H9-anchored full input scope; Git keys always POSIX, filesystem paths native."""
import sys;sys.dont_write_bytecode=True
import hashlib,json,subprocess,re
from pathlib import Path,PurePosixPath
from reporting import require,safe_path,digest,encoded,regular_bytes
H9='727ee179efd78ce10e06d18e231d5b44d88e395a'
D2='edc8f929ceea476e7a3a269e6417b69d10247f5f'
ROOT='docs/development/DEV-10/'
WORKFLOW='.github/workflows/dev10-qualification.yml'
CONTROL=ROOT+'qualification/control_binding.json'
OLD_CHANGED={'AGENTS.md','Cargo.toml','Cargo.lock','crates/runtime/Cargo.toml','crates/runtime/src/lib.rs','crates/runtime/src/command_dispatch/mod.rs'}|{'crates/runtime/src/command_dispatch/'+n+'.rs'for n in ('registry','dispatcher','policy','execution')}|{'crates/runtime/src/postgres/'+n+'.rs'for n in ('mod','connection','unit_of_work','transaction_audit','idempotency')}
NEW_EXACT={WORKFLOW,'crates/runtime/tests/dev10_identity_real.rs'}|{'crates/runtime/src/identity/'+n+'.rs'for n in ('mod','principal','audience','session','store')}|{'crates/runtime/src/command_dispatch/identity_session.rs'}
def git(repo,*args):return subprocess.check_output(['git','-C',str(repo),*args])
def head(repo):return git(repo,'rev-parse','HEAD').decode().strip()
def tree(repo,source):return git(repo,'rev-parse',source+'^{tree}').decode().strip()
def entries(repo,source):
 return {p.decode():meta.decode().split()for row in git(repo,'ls-tree','-r','-z',source).split(b'\0')if row for meta,p in [row.split(b'\t',1)]}
def preserve(before,after,reviewed):
 require(set(before)<=set(after),'H9_DELETION')
 actual={p:dict(before=before.get(p),after=after[p])for p in sorted(after)if before.get(p)!=after[p]}
 require(actual==reviewed,'UNREVIEWED_DELTA')
 for p,v in actual.items():
  safe_path(p);require(v['after'][:2]==['100644','blob'],'NONREGULAR_SOURCE')
  if p in before:require(p in OLD_CHANGED or p.startswith(ROOT),'PROTECTED_H9_INPUT_CHANGED')
  else:require(p in NEW_EXACT or p.startswith(ROOT),'UNAPPROVED_ADDITION')
 require(CONTROL not in after,'CONTROL_MUST_BE_EXTERNAL')
 return actual

def clean(repo,source):
 require(head(repo)==source,'NOT_ACTUAL_SOURCE')
 for args in [('diff','--name-only'),('diff','--cached','--name-only'),('ls-files','--others','--exclude-standard')]:require(not git(repo,*args),'DIRTY_SOURCE')
def scope(repo,source,reviewed=None):
 require(re.fullmatch('[0-9a-f]{40}',source)is not None,'SOURCE_SHA');clean(repo,source)
 require(git(repo,'merge-base','--is-ancestor',H9,source)==b'','H9_ANCESTRY')
 before=entries(repo,H9);after=entries(repo,source)
 actual={p:dict(before=before.get(p),after=after[p])for p in sorted(after)if before.get(p)!=after[p]}
 preserve(before,after,actual if reviewed is None else reviewed)
 require(git(repo,'rev-parse',source+':docs/d2/v2').decode().strip()==D2,'D2_TREE')
 # Inventory includes EVERY tracked input, including untouched old code/evidence.
 # No giant legacy JSON is parsed, normalized, rewritten or nested into control.
 return dict(source=source,tree=tree(repo,source),base=H9,d2_tree=D2,entries=after,reviewed_delta=actual)
def pins(repo,source):
 out={}
 for p,meta in entries(repo,source).items():
  if p.startswith(ROOT+'qualification/')or p.startswith(ROOT+'fixtures/')or p==WORKFLOW or (p.startswith('crates/')and p.endswith(('.rs','.toml')))or p in {'Cargo.toml','Cargo.lock','rust-toolchain.toml'}:
   require(meta[:2]==['100644','blob'],'INPUT_OBJECT');raw=git(repo,'show',source+':'+p);require(regular_bytes(repo,p)==raw,'DIRTY_CONSUMED_INPUT');out[p]=digest(raw)
 return out

def imports(repo,source):
 import ast,sys
 modules={};available=entries(repo,source)
 for p in available:
  if not p.startswith(ROOT+'qualification/')or not p.endswith('.py'):continue
  module=ast.parse(git(repo,'show',source+':'+p));deps=[]
  for node in ast.walk(module):
   if isinstance(node,ast.Import):deps.extend(n.name.split('.')[0]for n in node.names)
   elif isinstance(node,ast.ImportFrom):
    require(node.level==0 and node.module is not None,'RELATIVE_IMPORT');deps.append(node.module.split('.')[0])
  require(deps,'EMPTY_IMPORT_INVENTORY')
  for name in deps:
   local=ROOT+'qualification/'+name+'.py';legacy='docs/development/DEV-09/qualification/'+name+'.py'
   old_module=name.startswith('dev09_')and legacy in available and available[legacy]==entries(repo,H9).get(legacy)
   require(name in sys.stdlib_module_names or local in available or old_module,'MISSING_IMPORT')
  modules[p]=sorted(set(deps))
 require(modules,'EMPTY_PROGRAM_INVENTORY');return modules
