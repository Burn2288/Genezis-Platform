"""Stage or verify real D9 with separate immutable original and derived evidence."""
import argparse,sys,json,hashlib
from pathlib import Path
sys.dont_write_bytecode=True
from current_roles import roles
from git_evidence import entries,git,objects
p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['stage','verify']);p.add_argument('--receipt',type=Path);a=p.parse_args()
r=roles();base=Path(r['artifact_root']);read=lambda p:json.loads(Path(p).read_bytes());sha=lambda b:hashlib.sha256(b).hexdigest()
official=read(base/'OFFICIAL_CI_VERIFICATION.json');back=read(base/'WINDOWS_READBACK.json');app=read(base/'ROOT_RETAINED_APPLICABILITY_REVIEW.json')
assert back['status']=='DUAL_SOURCE_READBACK_VERIFIED_LINUX_CLI_AND_ROOT_WINDOWS'and back['actual_exit']==0
for v in (official,back):
 assert v['candidate_source']==r['source']and v['candidate_tree']==r['tree']and v['execution_source']==r['execution_source']and v['control']==r['control']and v['run_id']==r['run']
assert back['official_artifact_zip_sha256']==official['artifact_zip_sha256']
assert app['candidate_source']==r['source']and app['execution_source']==r['execution_source']
original=Path('.ci9-c2/failed-47159649900/raw');derived=base/('success-'+str(r['run']));stage=base/'delivery-stage'
diagnostic=read(original/'DIAGNOSTIC_MANIFEST.json');assert diagnostic['source']==r['execution_source']and diagnostic['status']=='PARTIAL'
old=dict(diagnostic['hashes']);old['DIAGNOSTIC_MANIFEST.json']=sha((original/'DIAGNOSTIC_MANIFEST.json').read_bytes())
new={v['path']:v['sha256']for v in official['files']};assert len(new)==9
assert {f.relative_to(original).as_posix()for f in original.rglob('*')if f.is_file()}==set(old)
assert {f.relative_to(derived).as_posix()for f in derived.rglob('*')if f.is_file()}==set(new)
expected={'original-c2/'+p:(original/p,h)for p,h in old.items()}|{'derived-readonly/'+p:(derived/p,h)for p,h in new.items()}
if a.mode=='stage':
 assert not stage.exists();stage.mkdir()
 for name,(f,h)in expected.items():
  assert not f.is_symlink();data=f.read_bytes();assert sha(data)==h
  dest=stage/name;dest.parent.mkdir(exist_ok=True,parents=True);dest.write_bytes(data)
 manifest=dict(status='VERIFIED_ORIGINAL_AND_DERIVED_EVIDENCE_R_NOT_RUN',candidate_source=r['source'],candidate_tree=r['tree'],execution_source=r['execution_source'],execution_tree=r['execution_tree'],execution_control=r['execution_control'],original_C2_run=47159649900,original_C2_job=144443251020,original_C2_artifact=15754262387,original_C2_zip_sha256='4f1157ac8344ed9c55d1cae848ad7658f65702099453b0aaf30f8f073539f892',original_C2_CI='FAILURE_UNCHANGED',original_C2_RESULT='PARTIAL_UNCHANGED',readonly_control=r['control'],readonly_CI_run=r['run'],readonly_CI_job=r['job'],readonly_CI_artifact=official['artifact_id'],readonly_zip_sha256=official['artifact_zip_sha256'],original_files=len(old),derived_files=len(new),file_hashes={p:h for p,(_,h)in expected.items()},product_bodies_reexecuted=False,independent_audit=False,production_ready=False,achieved_level='NONE')
 (stage/'DELIVERY_EVIDENCE_MANIFEST.json').write_bytes((json.dumps(manifest,sort_keys=True,indent=2)+'\n').encode())
 allow=sorted([*expected,'DELIVERY_EVIDENCE_MANIFEST.json']);assert {f.relative_to(stage).as_posix()for f in stage.rglob('*')if f.is_file()}==set(allow)
 (base/'D9_ALLOWLIST.json').write_bytes((json.dumps(allow,indent=2)+'\n').encode())
 print(json.dumps(dict(status='VERIFIED_DELIVERY_BYTES_STAGED_NO_DELIVERY_R_YET',files=len(allow),original_files=len(old),derived_files=len(new),candidate_source=r['source'])))
else:
 receipt=read(a.receipt);assert receipt['status']=='APPEND_ONLY_ENTRY_IDENTITY_VERIFIED'and receipt['parent']==r['source']and receipt['commit']!=r['source']
 before,after=entries(r['source']),entries(receipt['commit']);assert all(after.get(p)==v for p,v in before.items())
 prefix='docs/development/DEV-09/evidence/final/';allow=read(base/'D9_ALLOWLIST.json');additions={prefix+p for p in allow}
 assert set(after)-set(before)==additions and set(allow)==set(expected)|{'DELIVERY_EVIDENCE_MANIFEST.json'}
 records={v['path']:v for v in receipt['outputs']};assert set(records)==additions
 blobs=objects(after[p][2]for p in additions)
 for path in additions:
  record=records[path];assert after[path]==('100644','blob',record['git_blob'])
  data=blobs[after[path][2]];assert sha(data)==record['sha256']and data==(stage/path[len(prefix):]).read_bytes()
 for name,(f,h)in expected.items():
  data=blobs[after[prefix+name][2]];assert sha(data)==h and data==f.read_bytes()
 manifest=json.loads(blobs[after[prefix+'DELIVERY_EVIDENCE_MANIFEST.json'][2]])
 assert manifest['candidate_source']==r['source']and manifest['execution_source']==r['execution_source']and manifest['file_hashes']=={p:h for p,(_,h)in expected.items()}
 assert git('rev-parse',receipt['commit']+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
 result=dict(status='SOURCE_DELIVERY_ALL_ENTRY_IDENTITY_VERIFIED',requirement_id='DEV09-R',actual='PASS',actual_exit=0,source=r['source'],source_tree=r['tree'],candidate_source=r['source'],candidate_tree=r['tree'],verifier_source=r['source'],execution_source=r['execution_source'],execution_tree=r['execution_tree'],delivery=receipt['commit'],delivery_tree=git('rev-parse',receipt['commit']+'^{tree}').decode().strip(),source_entries_preserved=len(before),delivery_entries=len(after),raw_additions=len(additions),original_C2_payload_files=len(old),derived_readonly_files=len(new),execution_entries_compared=app['execution_entries'],execution_identical_entries=app['identical_entries'],protected_execution_inputs_identical=app['protected_identical_entries'],reviewed_reporting_deltas=app['reviewed_reporting_deltas'],qualified_readonly_CI_run=r['run'],qualified_control=r['control'],official_zip_sha256=official['artifact_zip_sha256'],linux_CLI_and_Root_Windows_readback='PASS',original_C2_RESULT='PARTIAL_UNCHANGED',original_C2_run_conclusion='failure',raw_completion_R_left_NOT_RUN=True,product_tests_reexecuted=False,candidate_product_execution_claim=False,independent_audit=False,production_ready=False,achieved_level='NONE')
 dest=base/'SOURCE_DIFF_VERIFICATION.json';assert not dest.exists();dest.write_bytes((json.dumps(result,indent=2)+'\n').encode())
 print(json.dumps({k:v for k,v in result.items()if k!='reviewed_reporting_deltas'}))
