"""Read exact Git objects for S5 source/diff applicability; no product execution."""
import argparse,hashlib,json,subprocess
from pathlib import Path
BASE='c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c'
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);p.add_argument('--source',required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
def git(*args):return subprocess.check_output(['git','-C',str(a.repo),*args])
def tree(ref):
 result={}
 for raw in git('ls-tree','-r','-z',ref).split(b'\0'):
  if raw:
   m,path=raw.split(b'\t');mode,kind,oid=m.decode().split();result[path.decode()]={'mode':mode,'type':kind,'oid':oid}
 return result
before=tree(BASE);after=tree(a.source)
production={'crates/runtime/src/installed_release_verifier/mod.rs','crates/runtime/src/config_snapshot/lifecycle.rs'}
tests={'crates/runtime/src/installed_release_verifier/tests.rs','crates/runtime/src/config_snapshot/lifecycle_tests.rs','crates/runtime/tests/dev06_r2_release_binding.rs','crates/runtime/tests/dev06_r2_secret_port.rs'}
drivers={f'docs/development/DEV-06/evidence/{name}'for name in ['artifact_paths.json','prepare_manifest.py','program_paths.json','r2_acceptance.py','r2_contract.json','r2_environment.py','r2_material.py','r2_suite.py','run_checks.py','startup_environment.py','test_requirements.json','verify_delivery.py']}
changed=sorted(path for path in set(before)|set(after)if before.get(path)!=after.get(path))
assert set(changed)==production|tests|drivers
assert all(after[path]['type']=='blob'and after[path]['mode']=='100644'for path in changed)
assert not any('__pycache__'in path or path.endswith(('.pyc','.so','.exe'))for path in after)
assert git('rev-parse',a.source+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
assert after['crates/runtime/src/secret_resolver/linux/tests.rs']['oid']=='1cb33fdd673f93fdf90ac1aa921851f942ce72f5'
assert all(after.get(path)==entry for path,entry in before.items()if path not in changed)
for stage in range(1,6):assert git('diff','--name-only',BASE,a.source,'--',f'docs/development/DEV-{stage:02d}')==b''
# Full source SHA256 via bounded cat-file batches, independent of worktree.
rows=[];names=sorted(after)
for start in range(0,len(names),128):
 batch=names[start:start+128];raw=subprocess.check_output(['git','-C',str(a.repo),'cat-file','--batch'],input=('\n'.join(after[name]['oid']for name in batch)+'\n').encode());position=0
 for name in batch:
  end=raw.index(b'\n',position);oid,kind,size=raw[position:end].decode().split();size=int(size);data=raw[end+1:end+1+size]
  assert kind=='blob'and oid==after[name]['oid']and raw[end+1+size:end+2+size]==b'\n';position=end+2+size
  rows.append({'path':name,**after[name],'sha256':hashlib.sha256(data).hexdigest()})
 assert position==len(raw)
result={'status':'SOURCE_DIFF_AND_FULL_INPUT_INTEGRITY_VERIFIED_NOT_FULL_QUALIFICATION','baseline':BASE,'baseline_entries':len(before),'source':a.source,'source_tree':git('rev-parse',a.source+'^{tree}').decode().strip(),'source_entries':len(after),'unchanged_baseline_entries':sum(after.get(path)==entry for path,entry in before.items()),'approved_production_changes':sorted(production),'test_changes':sorted(tests),'qualification_driver_changes':sorted(drivers),'changed_entries':changed,'full_source_inputs':rows,'frozen_D2_preserved':True,'accepted_DEV01_DEV05_documents_unchanged':True,'F01_fix_preserved':True,'full_CI_started':False,'independent_verdict_granted':False}
assert not a.output.exists();a.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({key:result[key]for key in ['status','source','source_tree','source_entries','unchanged_baseline_entries']}))
