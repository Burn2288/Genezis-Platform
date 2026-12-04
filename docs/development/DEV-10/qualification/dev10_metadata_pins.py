"""One reviewed DEV10 metadata-pin mapping; historical programs stay byte-exact."""
import sys;sys.dont_write_bytecode=True
import json,types
from pathlib import Path
from reporting import require,digest
from dev10_source import H9,ROOT,git,entries,tree,clean
PATH='crates/runtime/src/postgres/unit_of_work.rs'
H8='3bc87d5bd23a82f466fd85f2f1be389467006e9e'
REVIEW='158a6ac7633d8305b51744f65b71ed0454090d22'
ANCHOR='f77358e6e3e5d2b5c58eb0bbe0da89336e9fa9958a94c9e95621d5b65f8ab7b9'
CURRENT='e58cd6f607a6fc61f72fdbb1598d1030729fa59d0a4e8303aa2699c136697bff'
def mapping(repo,source,reviewed):
 old=git(repo,'show',H8+':'+PATH);raw=git(repo,'show',source+':'+PATH)
 require(digest(old)==ANCHOR and git(repo,'show',H9+':'+PATH)==old,'PIN_H8_H9_ANCHORS')
 require(digest(raw)==CURRENT and raw==git(repo,'show',REVIEW+':'+PATH)and(repo/PATH).read_bytes()==raw,'PIN_EXACT_REVIEWED_BYTES')
 require(reviewed[PATH]==dict(before=['100644','blob',git(repo,'rev-parse',H9+':'+PATH).decode().strip()],after=['100644','blob',git(repo,'rev-parse',source+':'+PATH).decode().strip()]),'PIN_REVIEWED_DELTA')
 contract=json.loads(git(repo,'show',source+':'+ROOT+'fixtures/native_contract.json'))
 require(contract['reviewed_routes'][PATH]==CURRENT,'PIN_CONTRACT_REVIEW')
 return dict(path=PATH,h8=H8,h9=H9,anchor_sha256=ANCHOR,review_source=REVIEW,current_sha256=CURRENT),raw

def install_baseline(repo,source,reviewed,modules):
 record,raw=mapping(repo,source,reviewed)
 original=modules['dev09_common'].baseline
 # Clone ONLY this metadata guard's globals. Every original assertion executes;
 # SHA translation applies only to the exact reviewed byte string in this guard.
 # No shared hashlib/sha, semantic validator or program/fixture bytes are changed.
 if getattr(original,'_dev10_bounded_baseline',False):original=original._dev10_original
 require(original.__module__=='dev09_common','BASELINE_OWNER')
 def pin_sha(value):return ANCHOR if value==raw else digest(value)
 namespace=dict(original.__globals__,sha=pin_sha)
 bounded=types.FunctionType(original.__code__,namespace,original.__name__,original.__defaults__,original.__closure__)
 bounded._dev10_bounded_baseline=True;bounded._dev10_original=original
 for module in list(sys.modules.values()):
  file=getattr(module,'__file__',None)
  if file and Path(file).resolve().parent==(repo/'docs/development/DEV-09/qualification').resolve()and getattr(module,'baseline',None)in(original,modules['dev09_common'].baseline):module.baseline=bounded
 # Return the original immutable baseline, never rewritten program-pin maps.
 bounded(repo)
 return record

EXECUTION_SOURCE='31b335db4ed10e850f514368142e0db23940e24a'
EXECUTION_TREE='c254bab6f595387d7e1392db6a58e0a592fbd9a2'
INVENTORY_SHA256='7150f5f8862f46e786d67e4cd01c111f4c1425cd0eb8b0f9080eea02999054be'
METADATA_PATHS={ROOT+'qualification/'+n+'.py'for n in ('dev10_metadata_pins','dev10_dev09_adapter','dev10_control','dev10_dev08_metadata','metadata_pin_checks')}|{ROOT+'stream-5/METADATA_PIN_ADMISSION.md'}
def applicability(repo,source):
 clean(repo,source)
 require(tree(repo,EXECUTION_SOURCE)==EXECUTION_TREE,'EXECUTION_TREE')
 before=entries(repo,EXECUTION_SOURCE);after=entries(repo,source)
 require(set(before)<=set(after),'APPLICABILITY_DELETION')
 delta={p:dict(before=before.get(p),after=after[p])for p in sorted(after)if before.get(p)!=after[p]}
 require(delta and set(delta)<=METADATA_PATHS,'NON_METADATA_APPLICABILITY_DELTA')
 require(all(v['after'][:2]==['100644','blob']for v in delta.values()),'APPLICABILITY_OBJECT')
 # Stronger than a Rust/Toml list: EVERY entry outside this finite metadata list
 # is identical, including vendor, build scripts, toolchain, lockfiles and CI.
 from reporting import encoded
 unchanged={p:after[p]for p in sorted(after)if p not in METADATA_PATHS}
 require(unchanged=={p:before[p]for p in sorted(before)if p not in METADATA_PATHS},'BUILD_INPUT_CHANGED')
 return dict(execution_source=EXECUTION_SOURCE,execution_tree=EXECUTION_TREE,applicable_source=source,applicable_tree=tree(repo,source),full_delta=delta,full_git_diff=git(repo,'diff','--binary',EXECUTION_SOURCE,source).decode(),all_non_metadata_entries_sha256=digest(encoded(unchanged)),all_non_metadata_entries_count=len(unchanged),fresh_compile=False,test_bodies_executed=False)
def derive_inventory(repo,source,original_raw):
 require(digest(original_raw)==INVENTORY_SHA256,'ORIGINAL_ACTUAL_INVENTORY_HASH')
 original=json.loads(original_raw);require(original['source']==EXECUTION_SOURCE and original['tree']==EXECUTION_TREE and original['test_bodies_executed']is False,'ORIGINAL_ACTUAL_INVENTORY')
 return dict(schema='DEV10_INVENTORY_APPLICABILITY_V1',original_inventory_utf8=original_raw.decode(),original_inventory_sha256=INVENTORY_SHA256,proof=applicability(repo,source))
def admit_inventory(repo,source,value):
 if value.get('schema')!='DEV10_INVENTORY_APPLICABILITY_V1':return value
 require(set(value)=={'schema','original_inventory_utf8','original_inventory_sha256','proof'},'APPLICABILITY_FIELDS')
 expected=derive_inventory(repo,source,value['original_inventory_utf8'].encode())
 require(value==expected,'INVENTORY_APPLICABILITY_PROOF')
 inv=json.loads(value['original_inventory_utf8'])
 inv.update(source=source,tree=tree(repo,source),execution_source=EXECUTION_SOURCE,execution_tree=EXECUTION_TREE,original_inventory_sha256=INVENTORY_SHA256,inventory_applicability=value['proof'])
 return inv
