"""Read-only identity/preservation verification for DEV02 UTC correction."""
import argparse, hashlib, json, subprocess, tomllib
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--repo',type=Path,required=True);p.add_argument('--output',type=Path,required=True)
p.add_argument('--replay',type=Path,required=True);p.add_argument('--baseline',type=Path,required=True)
a=p.parse_args();repo=a.repo.resolve()
OLD='26e8928fe4932e0106ac1d029ed48d13c5ab0e4e';B='5b676e876c183b971b0245c6f432035cbe1f7f04'
A='4afd9298c37781dd11943d086cf8ba18213dfd65';X='085a0461b2b6269782da87ffd485e4279bd81c5d';D='6bd65536a27f46b499aed826e44293950c301d7b'
HERE='docs/development/DEV-02/CORRECTION-R1/'
def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
def blob(ref,path):return git('show',ref+':'+path)
def sha(b):return hashlib.sha256(b).hexdigest()
def tree(ref):
 result={}
 for row in git('ls-tree','-r','-z',ref).split(b'\0'):
  if not row:continue
  m,p=row.split(b'\t',1);mode,kind,oid=m.decode().split();result[p.decode()]={'mode':mode,'type':kind,'blob':oid}
 return result
def result(ref,mode):return json.loads(blob(ref,HERE+'evidence/'+mode+'/RESULT.json'))
base,src,delivery=tree(A),tree(X),tree(D)
changed=[p for p in src if delivery.get(p)!=src[p]];added=sorted(set(delivery)-set(src))
allow=json.loads(blob(X,HERE+'evidence/artifact_paths.json'))['final_paths']+[HERE+'HANDOFF.md']
assert not changed and sorted(allow)==added and len(added)==42 and len(src)==2185
modified=[p for p in base if src.get(p)!=base[p]]
allowed_modified=['crates/runtime/src/release_authorization/README.md','crates/runtime/src/release_authorization/tests.rs','crates/runtime/src/release_authorization/time.rs','docs/roadmap/TASKS.md']
assert sorted(modified)==sorted(allowed_modified)
add_before_X=sorted(set(src)-set(base));assert all(p.startswith(HERE)for p in add_before_X)
oldtests=blob(A,'crates/runtime/src/release_authorization/tests.rs');newtests=blob(X,'crates/runtime/src/release_authorization/tests.rs')
assert newtests.startswith(oldtests)
assert blob(X,'Cargo.lock')==blob(OLD,'Cargo.lock')
frozen={r:git('rev-parse',r+':docs/d2/v2').decode().strip()for r in [B,A,X,D]}
assert set(frozen.values())=={'edc8f929ceea476e7a3a269e6417b69d10247f5f'}
for r in [B,A]:assert subprocess.run(['git','-C',str(repo),'merge-base','--is-ancestor',r,X],capture_output=True).returncode==0
engineer=result(D,'final');baseline=result(X,'baseline');mine=json.loads((a.replay/'RESULT.json').read_text());mybase=json.loads((a.baseline/'RESULT.json').read_text())
assert len(engineer['source_inputs'])==len(mine['source_inputs'])==2185
digests=[]
for row in engineer['source_inputs']:
 path=row['path'];b=blob(X,path);after=blob(D,path)
 assert b==after and sha(b)==row['sha256'] and len(b)==row['bytes']
 assert hashlib.sha1(b'blob '+str(len(b)).encode()+b'\0'+b).hexdigest()==src[path]['blob']
 digests.append({'path':path,'sha256':sha(b),**src[path]})
assert {r['path']for r in digests}==set(src)
assert engineer['source_inputs']==mine['source_inputs']
def logs(mode,r):
 rows=[]
 for s in r['steps']:
  assert s['actual_exit']==s['expected_exit']
  for stream in ['stdout','stderr']:
   path=HERE+'evidence/'+mode+'/logs/'+s['id']+'.'+stream+'.txt';b=blob(D,path)
   assert sha(b)==s[stream+'_sha256'];rows.append({'path':path,'bytes':len(b),'sha256':sha(b)})
 return rows
final_logs=logs('final',engineer);old_logs=logs('baseline',baseline)
assert len(final_logs)==40 and len(old_logs)==14
assert [s['actual_exit']for s in mine['steps']]==[s['actual_exit']for s in engineer['steps']]
assert mine['audit86']['rows']==engineer['audit86']['rows']
assert mybase['audit86']['rows']==baseline['audit86']['rows']
prior=json.loads(blob(A,'docs/auditor/DEV-02-AUDIT-2026-11-30/evidence/independent/RESULT.json'))
assert mybase['audit86']['rows']==prior['rows']
assert mine['audit86']['matched']==86 and mybase['audit86']['matched']==79
fixture_pins={}
for name in ['cases.jsonl','probe.rs','duration_oracle.json','provenance.json']:
 b=blob(X,HERE+'fixtures/'+name);original=blob(A,'docs/auditor/DEV-02-AUDIT-2026-11-30/evidence/independent/'+name)
 assert b==original;fixture_pins[name]=sha(b)
old63=json.loads(blob(X,HERE+'evidence/test_requirements.json'))['old63_tests']
tests=mine['clean_regression']['Rust_tests']['names']
assert set(old63)<=set(tests) and len(tests)==66
assert mine['clean_regression']['Rust_tests']['DEV02_vector_cases']==151
assert mine['clean_regression']['finding_probes']['matched']==12
rechecked=[]
for row in mine['source_inputs']:
 path=a.replay/'regression/source'/row['path'];assert sha(path.read_bytes())==row['sha256'];rechecked.append(row['path'])
out={'status':'PASS_CORRECTION_INTEGRITY_AND_PRESERVATION','identities':{n:{'commit':r,'tree':git('rev-parse',r+'^{tree}').decode().strip()}for n,r in [('old_X2',OLD),('D2_base',B),('audit_ancestor',A),('source_Xprime',X),('delivery_Dprime',D)]},'baseline_and_audit_are_ancestors':True,'source_entries':len(src),'delivery_entries':len(delivery),'unchanged_entries':len(src),'changed_Xprime_to_Dprime':changed,'additions':added,'additions_equal_allowlist_plus_handoff':True,'modified_existing_paths_from_audit_ancestor':modified,'new_paths_before_source':add_before_X,'previous_component_tests_preserved_as_exact_prefix':True,'all_other_product_inputs_unchanged':True,'Cargo_lock_unchanged_from_old_X2':True,'frozen_subtrees':frozen,'input_inventory_sha256':sha(json.dumps(digests,sort_keys=True,separators=(',',':')).encode()),'all_2185_source_bytes_and_blobs_verified':True,'inherited_final_codes':[{'id':s['id'],'exit':s['actual_exit']}for s in engineer['steps']],'inherited_final_raw_log_digests':final_logs,'inherited_baseline_raw_log_digests':old_logs,'copied_original_audit_fixture_sha256':fixture_pins,'personally_reproduced_old_rows_equal_original_audit_and_engineering':True,'personally_reexecuted_new_rows_equal_engineering':True,'old63_test_names_actually_passed':True,'total_Rust_tests':66,'DEV02_vectors':151,'DEV01_probes':12,'source_files_rehashed_after_independent_probes':len(rechecked),'new_binary':mine['clean_regression']['binary'],'new_binary_equals_engineering':mine['clean_regression']['binary']==engineer['binary'],'limits':'Integrity and personally executed qualification only; full acceptance additionally uses code review and independent 106 finite UTC probes.'}
a.output.write_text(json.dumps(out,indent=2)+'\n')
print(json.dumps({'status':out['status'],'unchanged_entries':len(src),'report_additions':len(added),'verified_inherited_log_hashes':len(final_logs)+len(old_logs),'changed_product_files':['time.rs','tests.rs','README.md'],'all_other_product_inputs_unchanged':True}))
