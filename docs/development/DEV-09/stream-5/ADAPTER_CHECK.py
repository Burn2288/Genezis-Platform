"""Read-only adapter/guard metadata checks against exact current committed source."""
import json,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path(__file__).resolve().parents[4];sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'))
from dev09_common import preservation,source_tree,git,baseline
from dev09_dev08_adapter import load,MODULES
entry=('100644','blob','old');changed=('100644','blob','new')
checks=[]
def reject(name,fn):
 try:fn()
 except AssertionError:checks.append(name)
 else:raise AssertionError('ACCEPTED:'+name)
base={'Cargo.toml':entry,'crates/runtime/src/lib.rs':entry,'docs/d2/v2/norm':entry,'AGENTS.md':entry}
preservation(base,base)
for name,mutation in [('changed-old-test',{'Cargo.toml':changed}),('changed-d2',{'docs/d2/v2/norm':changed}),('unapproved-addition',{'crates/runtime/src/evil.rs':entry}),('nonregular-new',{'docs/development/DEV-09/x':('120000','blob','link')})]:
 after=dict(base);after.update(mutation);reject(name,lambda a=after:preservation(base,a,lambda p:b'old',lambda p:b'old+append'))
after=dict(base);del after['Cargo.toml'];reject('removed-h8-entry',lambda:preservation(base,after))
after=dict(base);after['crates/runtime/src/lib.rs']=changed;reject('nonappend-lib',lambda:preservation(base,after,lambda p:b'old',lambda p:b'replacement'))
source=git(repo,'rev-parse','HEAD').decode().strip();reject('wrong-current-head',lambda:source_tree(repo,'3bc87d5bd23a82f466fd85f2f1be389467006e9e'))
# Import unchanged old modules first and capture every global before adapter load.
import importlib
sys.path.insert(0,str(repo/'docs/development/DEV-08/qualification'))
old={n:importlib.import_module(n)for n in MODULES};snap={n:dict(m.__dict__)for n,m in old.items()}
loaded,receipt=load(repo,source)
for n,m in loaded.items():
 assert set(m.__dict__)==set(snap[n])
 assert {k for k in snap[n]if m.__dict__[k]is not snap[n][k]}=={'source_tree'}
 assert m.source_tree is source_tree
assert source_tree(repo,source)==receipt['tree'];baseline(repo)
print(json.dumps({'status':'ADAPTER_METADATA_CHECKED_NOT_PRODUCT_QUALIFICATION','receipt':receipt,'negative_guard_checks':checks,'only_old_module_mutation':'source_tree callable','old07_source_guard_review':'run.py lines28-36 checks actual HEAD/tree/D2/ancestry/exact old program inputs; no DEV08 stage-path allowlist','execution_semantic_functions_replaced':False,'native_product_full_ci':'NOT_RUN'},indent=2))
