"""Import only guarded allowlisted native evidence, never binaries/material/scratch."""
import argparse,hashlib,importlib.util,json,re,subprocess,sys
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);p.add_argument('--r2',type=Path,required=True);p.add_argument('--startup',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();sys.dont_write_bytecode=True
repo=a.repo.resolve();sys.path.insert(0,str(repo/'docs/development/DEV-06/evidence'))
from privacy import fixture_patterns,inspect,persist_checked
patterns=fixture_patterns(repo/'docs/development/DEV-06/fixtures/secret_cases.json');out=a.output;assert not out.exists();out.mkdir(parents=True)
allow=json.loads((repo/'docs/development/DEV-06/evidence/artifact_paths.json').read_bytes())['final_paths'];prefix='docs/development/DEV-06/evidence/final/'
hashes={}
for path in allow:
 relative=path.removeprefix(prefix)
 if relative.startswith(('r2/','startup/')):
  group,name=relative.split('/',1);file=(a.r2 if group=='r2'else a.startup)/name
  assert file.is_file()and not file.is_symlink();data=file.read_bytes();inspect(data,patterns)
  persist_checked(out/relative,data,patterns);hashes[relative]=hashlib.sha256(data).hexdigest()
r2=json.loads((out/'r2/RESULT.json').read_bytes());startup=json.loads((out/'startup/RESULT.json').read_bytes())
assert r2['status']=='R2_REAL_INSTALLED_ACCEPTANCE_COMPLETE'and len(r2['cases'])==10
assert startup['status']=='REAL_INSTALLED_STARTUP_CASES_COMPLETE'and len(startup['cases'])==5
assert all(row['status']=='R2_REAL_INSTALLED_CASE_PASS'and row['ready']is False for row in r2['cases'])
# Full CI alone can qualify T06 inherited CLI/regressions. Focused matrix does
# not fabricate those executions from old evidence or declared denominators.
rows=[{'id':f'A2-{group:02d}-T{i:02d}','actual':'PENDING_FULL_CI'if(group,i)==(1,6)else'FOCUSED_NATIVE_PASS','full_qualification':False}for group,n in [(1,6),(2,8)]for i in range(1,n+1)]
persist_checked(out/'FOCUSED_ACCEPTANCE_ROWS.json',(json.dumps(rows,indent=2)+'\n').encode(),patterns)
result={'status':'FOCUSED_NATIVE_ACCEPTANCE_COMPLETE_FULL_CI_PENDING','source_candidate':'5ea7d559705d36c132706d2bafbe35579a091a76','source_tree':'b6c88b29f7a08f45c95902fd7b4b1ef78d8c1bc6','execution_start_source':'1d62b4a9dcdf601f9ed6c742067173facf946d94','later_source_changes':['r2_contract.json metadata','verify_delivery.py read-only delivery privacy guard'],'runtime_driver_and_all_Rust_inputs_equal':True,'r2_cases':10,'old_startup_cases':5,'full_CI_started':False,'legacy_suite_reexecuted_locally':False,'READY':False,'audit_verdict_granted':False,'artifact_hashes':hashes}
changed=subprocess.check_output(['git','-C',str(repo),'diff','--name-only',result['execution_start_source'],result['source_candidate']]).decode().splitlines();assert set(changed)=={'docs/development/DEV-06/evidence/r2_contract.json','docs/development/DEV-06/evidence/verify_delivery.py'}
for group,case in [('A201',case)for case in ('matched','mismatch','invalid_matched','invalid_mismatch','expired_matched','expired_mismatch','exact_whitespace','trim_mismatch','unicode_mismatch')]+[('A202','lifecycle')]:
 assert (out/f'r2/cases/{group}-{case}/syscalls.txt').is_file()
for row in startup['cases']:assert row['ready']is False
persist_checked(out/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode(),patterns)
print(json.dumps({'status':result['status'],'guarded_files':len(hashes),'r2_cases':10,'old_startup_cases':5}))
