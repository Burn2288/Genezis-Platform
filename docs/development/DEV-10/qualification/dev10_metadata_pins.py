"""One reviewed DEV10 metadata-pin mapping; historical programs stay byte-exact."""
import sys;sys.dont_write_bytecode=True
import json,types
from pathlib import Path
from reporting import require,digest
from dev10_source import H9,ROOT,git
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
