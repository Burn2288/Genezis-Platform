"""Read-only Git object proof; does not execute or requalify product tests."""
import hashlib,json,subprocess
from pathlib import Path
HERE=Path(__file__).resolve().parent
X='ec2534650b3b61b9c6fa7c281153ac7987bee980'
P='c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c'
S3='02559dbfb45b78342733adca0c5a55ffe9fda618'
S1='080d71bf04665c6d7f7cb51b309f1fa01aca3926'
S2='b9e902fe88289b7c63d67c654028f7ecc20bc3ee'
S4='95b551746eb85dbb8dc76f8af3d4a9b998886285'
BASE='docs/development/DEV-05-06-CLOSURE/evidence/audit-execution/'
TEST='crates/runtime/src/secret_resolver/linux/tests.rs'
def git(*args):return subprocess.check_output(['git',*args])
def blob(rev,path):return git('show',rev+':'+path)
def sha(b):return hashlib.sha256(b).hexdigest()
def entries(rev):return dict(row.split(b'\t',1)[::-1] for row in git('ls-tree','-rz',rev).split(b'\0') if row)
def obj(rev,path):return git('rev-parse',rev+':'+path).decode().strip()
def load(rev,path):return json.loads(blob(rev,path))
a,b=entries(X),entries(P)
changed=sorted(k.decode() for k in a.keys()|b.keys() if a.get(k)!=b.get(k))
assert changed==[TEST]
assert git('rev-parse',P+'^{tree}').decode().strip()=='cf917526c19ab5d30511f0b0923b73cab6dfeb69'
# Require all bytes outside the designated function to remain equal.
old,new=blob(X,TEST),blob(P,TEST)
def outside(data):
 start=data.index(b'fn exact_service_custody_and_metadata_policy()');end=data.index(b'\n#[test]',start)
 return data[:start]+data[end:]
assert outside(old)==outside(new)
assert b'#[cfg(test)]\nmod tests;' in blob(P,'crates/runtime/src/secret_resolver/linux.rs')
proof={'source':X,'corrected_source':P,'corrected_tree':obj(P,''),'s3_evidence':S3,'changed_paths':changed,'unchanged_entries':len(a)-1,'entries_total':len(a),'outside_designated_test_equal':True,'test_module_cfg_test':True,'changed_file':{'before_git_blob':obj(X,TEST),'after_git_blob':obj(P,TEST),'before_sha256':sha(old),'after_sha256':sha(new)},'unchanged_scopes':{},'evidence':[]}
for path in ['docs/d2/v2','crates/contracts','Cargo.toml','Cargo.lock','rust-toolchain.toml','apps']:
 assert obj(X,path)==obj(P,path)
 proof['unchanged_scopes'][path]=obj(P,path)
proof['unchanged_entries_manifest_sha256']=sha(b'\0'.join(k+b'\t'+a[k] for k in sorted(a) if k.decode()!=TEST))
records=[(S1,'stream1/INPUT_HASHES.json'),(S1,'stream1/CROSS_REVIEW_RELEASE.json'),(S2,'stream2/CROSS_REVIEW.json'),(S2,'stream2/results/RESULT.json'),(S4,'stream4/CROSS_REVIEW.json')]
for rev,path in records:
 raw=blob(rev,BASE+path);d=json.loads(raw);rows=[]
 if isinstance(d,list):rows=d
 elif path.endswith('CROSS_REVIEW_RELEASE.json') or path=='stream4/CROSS_REVIEW.json':rows=d['inputs']
 elif 'reviewed_inputs_identical_X6_M' in d:rows=[dict(path=k,**v) for k,v in d['reviewed_inputs_identical_X6_M'].items()]
 retained=[];source_only=[]
 for r in rows:
  if r['path'].encode() not in a:
   origin=r.get('source','4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d')
   assert sha(blob(origin,r['path']))==r['sha256']
   source_only.append({'path':r['path'],'source':origin,'sha256':r['sha256'],'status':'HISTORICAL_M_ONLY_NOT_X6PRIME_INPUT'})
  else:
   assert sha(blob(X,r['path']))==r['sha256']==sha(blob(P,r['path']))
   retained.append(r['path'])
 result={'commit':rev,'path':BASE+path,'sha256':sha(raw),'explicit_input_hashes_equal':len(retained),'unchanged_input_paths':retained,'historical_only_inputs':source_only}
 if 'input_objects' in d:
  result['input_objects']=[]
  for p,oid in d['input_objects'].items():
   assert obj(X,p)==oid
   equal=obj(P,p)==oid
   assert equal or p=='crates/runtime'
   result['input_objects'].append({'path':p,'before':oid,'after':obj(P,p),'equal':equal})
  result['runtime_tree_note']='Runtime tree differs only by cfg(test) file. Old full-tree identity is not claimed; production-only linkage and external snapshot probe inputs remain byte-identical.'
 proof['evidence'].append(result)
# Capture S3 report hashes without treating reported runs as S4 executions.
proof['s3_reports']=[{'path':p,'sha256':sha(blob(S3,p))} for p in ['docs/development/DEV-06-CORRECTION-R1/stream-3/HANDOFF.json','docs/development/DEV-06-CORRECTION-R1/stream-3/results/RESULT.json']]
proof['tests_reexecuted']=False
proof['applicability']='Prior S4 332 probes and S1/S2 bounded source/production checks retained with original limitations. Changed test old execution result not transferred; use S3 correction evidence and new full qualification.'
proof['audit2_pass']=False
(HERE/'SOURCE_HASH_PROOF.json').write_text(json.dumps(proof,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({'unchanged_entries':proof['unchanged_entries'],'changed_paths':changed,'evidence_records':len(proof['evidence'])}))
