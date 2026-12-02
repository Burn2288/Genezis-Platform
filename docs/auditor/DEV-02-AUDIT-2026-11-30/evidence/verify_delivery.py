"""Read-only DEV02 identity, delivery, inherited-log and source-input verification."""
import argparse, collections, hashlib, json, subprocess, tomllib
from pathlib import Path

p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--repo',type=Path,required=True)
p.add_argument('--output',type=Path,required=True)
p.add_argument('--cargo-home',type=Path,required=True)
a=p.parse_args();repo=a.repo.resolve()
B='e9c410e2e59bb1272b1ad9c34f4601832aba1a1b'
X='26e8928fe4932e0106ac1d029ed48d13c5ab0e4e'
D='5b676e876c183b971b0245c6f432035cbe1f7f04'
frozen='5d1c3262e936c5a2bb3f8cdb1743cee099103842'
def git(*argv):return subprocess.check_output(['git','-C',str(repo),*argv])
def sha(data):return hashlib.sha256(data).hexdigest()
def obj(ref,path):return git('show',ref+':'+path)
def tree(ref):
 rows={}
 for record in git('ls-tree','-r','-z',ref).split(b'\0'):
  if record:
   identity,name=record.split(b'\t',1);mode,kind,blob=identity.decode().split();rows[name.decode()]={'mode':mode,'type':kind,'blob':blob}
 return rows
x,d=tree(X),tree(D);changed=[p for p in x if d.get(p)!=x[p]];added=sorted(set(d)-set(x))
assert not changed
allow=json.loads(obj(X,'docs/development/DEV-02/evidence/artifact_paths.json'))['final_paths']+['docs/development/DEV-02/HANDOFF.md']
assert sorted(allow)==added and len(added)==36 and len(x)==2064
report=json.loads(obj(D,'docs/development/DEV-02/evidence/final/RESULT.json'))
inputs=[]
for e in report['source_inputs']:
 data=obj(X,e['path']);after=obj(D,e['path'])
 assert data==after and sha(data)==e['sha256'] and len(data)==e['bytes']
 assert hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==x[e['path']]['blob']
 inputs.append({'path':e['path'],'sha256':e['sha256'],**x[e['path']]})
assert set(e['path']for e in inputs)==set(x)
logs=[]
for s in report['steps']:
 assert s['expected_exit']==s['actual_exit']
 for stream in ['stdout','stderr']:
  name='docs/development/DEV-02/evidence/final/logs/'+s['id']+'.'+stream+'.txt'
  data=obj(D,name);assert sha(data)==s[stream+'_sha256']
  logs.append({'path':name,'bytes':len(data),'sha256':sha(data)})
assert len(logs)==34
frozen_trees={ref:git('rev-parse',ref+':docs/d2/v2').decode().strip()for ref in [frozen,B,X,D]}
assert len(set(frozen_trees.values()))==1
legacy_changes=git('diff','--name-only',B,X,'--','docs/development/DEV-01','docs/auditor','crates/runtime/src/config','apps/core').decode().splitlines()
assert not legacy_changes
old_lock=tomllib.loads(obj(B,'Cargo.lock').decode());lock=tomllib.loads(obj(X,'Cargo.lock').decode())
by_name={(p['name'],p['version']):p for p in lock['package']}
preserved=[]
for q in old_lock['package']:
 if 'checksum' in q:
  assert q==by_name[(q['name'],q['version'])];preserved.append(q['name'])
crates=[]
for q in lock['package']:
 if 'checksum' not in q:continue
 files=list((a.cargo_home/'registry/cache').glob('*/'+q['name']+'-'+q['version']+'.crate'))
 actual=sha(files[0].read_bytes())if files else None
 assert actual is None or actual==q['checksum']
 crates.append({'name':q['name'],'version':q['version'],'lock_sha256':q['checksum'],'cached_sha256':actual})
vectors=json.loads(obj(X,'docs/development/DEV-02/fixtures/vectors.json'))
assert len(vectors)==151 and len({v['id']for v in vectors})==151
groups=dict(collections.Counter(v['group']for v in vectors))
assert groups==report['Rust_tests']['DEV02_vector_groups']
anc=subprocess.run(['git','-C',str(repo),'merge-base','--is-ancestor',B,X],capture_output=True).returncode
assert anc==0
result={'status':'PASS_DELIVERY_INTEGRITY_ONLY','baseline':{'commit':B,'tree':git('rev-parse',B+'^{tree}').decode().strip()},'source':{'commit':X,'tree':git('rev-parse',X+'^{tree}').decode().strip()},'delivery':{'commit':D,'tree':git('rev-parse',D+'^{tree}').decode().strip()},'baseline_is_ancestor_of_source':True,'source_entries':len(x),'delivery_entries':len(d),'unchanged_entries':len(inputs),'changed_entries':changed,'additions':added,'additions_equal_source_allowlist_plus_handoff':True,'source_input_manifest_verified':True,'git_and_sha256_inventory_digest':sha(json.dumps(inputs,sort_keys=True,separators=(',',':')).encode()),'source_archive_sha256':sha(git('archive','--format=tar',X)),'inherited_steps':[{'id':s['id'],'expected_exit':s['expected_exit'],'actual_exit':s['actual_exit']}for s in report['steps']],'inherited_raw_logs':logs,'frozen_d2_subtrees':frozen_trees,'legacy_changes':legacy_changes,'preserved_old_crate_entries':preserved,'crate_archive_checks':crates,'vectors':{'count':151,'unique_ids':151,'groups':groups},'classification':'Personally checked immutable source/delivery objects and inherited hashes; these checks alone do not establish semantic PASS.'}
a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({'status':result['status'],'unchanged_entries':len(inputs),'additions':len(added),'checked_log_digests':len(logs),'verified_crate_archives':sum(q['cached_sha256']is not None for q in crates)}))
