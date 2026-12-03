"""Read-only hash, exact source and signed two-case collector verification; no native replay."""
import argparse,hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--package',type=Path,required=True);p.add_argument('--run-subdir',required=True);a=p.parse_args()
repo=Path('.dev07-cb-source').resolve();e=a.package.resolve();run=(e/a.run_subdir).resolve();assert run.is_relative_to(e)
n=int(os.environ.get('GIT_CONFIG_COUNT','0'));os.environ['GIT_CONFIG_KEY_'+str(n)]='safe.directory';os.environ['GIT_CONFIG_VALUE_'+str(n)]=repo.as_posix();os.environ['GIT_CONFIG_COUNT']=str(n+1)
def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
assert not git('status','--porcelain')
h=json.loads((e/'HASHES.json').read_bytes());assert set(h)=={f.relative_to(e).as_posix()for f in e.rglob('*')if f.is_file()}-{'HASHES.json'}
for path,digest in h.items():
 f=e/path;assert f.is_file()and not f.is_symlink()and hashlib.sha256(f.read_bytes()).hexdigest()==digest,path
r=json.loads((run/'RESULT.json').read_bytes());source=r['source'];tree=r['tree'];assert git('rev-parse',source+'^{tree}').decode().strip()==tree
assert not git('diff','--name-only',source,'HEAD','--','crates','apps','Cargo.toml','Cargo.lock','migrations','vendor').strip()
same=['docs/development/DEV-07/CORRECTION-R2/fixtures/r2_cases.json','docs/development/DEV-07/CORRECTION-R2/fixtures/r2_material.py','docs/development/DEV-07/CORRECTION-R2/qualification/r2_suite.py','docs/development/DEV-07/CORRECTION-R2/qualification/r2_native_environment.py']
for path in same:assert git('show',source+':'+path)==git('show','HEAD:'+path),path
sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R2/qualification'))
from r2_inventory import CB_IDS
from r2_collect import validate,selfcheck
subset=list(CB_IDS);receipt=validate(repo,run,source,tree,subset);tamper=selfcheck(repo,run,source,tree,subset)
assert receipt['rows']==2 and receipt['column_budget_name_executions']==receipt['isolated_name_executions']=={'dev07_r1_composition':5}
assert set(row['id']for row in r['cases'])==set(CB_IDS)and r['targeted_subset']==subset
try:validate(repo,run,source,tree)
except AssertionError:full_reject=True
else:raise AssertionError('Two targeted cases accepted as complete ten-case qualification')
required={'column-count','column-truncation','column-type','refusal-absence','refusal-write','startup-write','wrong-startup-id'}
assert required<=set(tamper['rejected'])
result={'status':'CHIEF_COLUMN_BUDGET_TARGETED_READBACK_PASS_NOT_INDEPENDENT_AUDIT','integrated_source':git('rev-parse','HEAD').decode().strip(),'integrated_tree':git('rev-parse','HEAD^{tree}').decode().strip(),'actual_execution_source':source,'actual_execution_tree':tree,'package_hashed_files':len(h),'actual_package_receipt':receipt,'tamper':tamper,'two_case_targeted_rejected_in_full_mode':full_reject,'native_product_and_fixture_driver_inputs_identical':True,'program_changes_after_targeted_not_reattributed':True,'product_tests_reexecuted':False}
Path('.dev07-review/CB_TARGETED_READBACK.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
