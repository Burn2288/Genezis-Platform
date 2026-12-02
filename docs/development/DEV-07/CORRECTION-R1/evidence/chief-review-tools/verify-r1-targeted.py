"""Read-only actual-package collector and source applicability; no native replay."""
import hashlib,json,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-r1-source').resolve();root=repo/'docs/development/DEV-07/CORRECTION-R1';e=root/'evidence/stream-5/corrected-targeted'
def git(*args):return subprocess.check_output(['git','-c','safe.directory='+str(repo).replace('\\','/'),'-C',str(repo),*args])
assert __debug__ and not git('status','--porcelain')
hashes=json.loads((e/'HASHES.json').read_bytes())
for path,digest in hashes.items():
 file=e/path;assert file.is_file()and not file.is_symlink()and hashlib.sha256(file.read_bytes()).hexdigest()==digest,path
r=json.loads((e/'RESULT.json').read_bytes())
assert not git('diff','--name-only',r['core_matrix_source'],'HEAD','--','crates','apps','Cargo.toml','Cargo.lock','migrations','vendor'), 'Product inputs differ from actual core matrix'
sys.path.insert(0,str(root/'qualification'));sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'))
from r1_collect import validate,validate_operator
from r1_inventory import paths,operator_paths
stage=Path('.ci7-r1/targeted-readback-2').resolve();assert not stage.exists()
outer={}
def original_input(name,expected):
 source=e/name;actual={p.relative_to(source).as_posix()for p in source.rglob('*')if p.is_file()}
 extras=actual-set(expected);assert not(set(expected)-actual)
 assert extras=={'driver.stdout.txt','driver.stderr.txt'},'Unexpected carrier metadata'
 outer[name]={p:hashlib.sha256((source/p).read_bytes()).hexdigest()for p in sorted(extras)}
 # Exact collector input is source-defined; carrier's separately captured outer
 # driver logs remain immutable in Git, outside this reconstructed input role.
 target=stage/name
 for p in expected:
  file=target/p;file.parent.mkdir(parents=True,exist_ok=True);file.write_bytes((source/p).read_bytes())
 return target
core=validate(repo,original_input('matrix-04',paths(repo)),r['core_matrix_source'],r['core_matrix_tree'])
operators=validate_operator(repo,original_input('s2-operators',operator_paths()),r['final_temporary_composition'],r['final_temporary_tree'])
assert core==json.loads((e/'ACTUAL_FACT_VALIDATION.json').read_bytes())
assert operators==json.loads((e/'ACTUAL_OPERATOR_VALIDATION.json').read_bytes())
absence=json.loads((e/'FINAL_RESOURCE_ABSENCE.json').read_bytes());assert all(x['actual_exit']==0 and x['stdout']=='' for x in absence)
result={'status':'CHIEF_READ_ONLY_TARGETED_FACTS_AND_PRODUCT_APPLICABILITY_VERIFIED','current_integrated_source':git('rev-parse','HEAD').decode().strip(),'S5_evidence':'53d9886608ab11e8c9320e3a7bc7c110062c90d3','artifact_hashes_verified':len(hashes),'actual_core_matrix':core,'actual_S2_operators':operators,'outer_driver_metadata_preserved_separately':outer,'all_product_Rust_Cargo_vendor_phase0_inputs_equal_to_core_subject':True,'final_resource_absence_verified':True,'product_tests_reexecuted':False,'remaining':'S1 T08/T10 final review; exact final source/control freeze and mandatory full actual qualification; minimal delivery/handoff and independent reaudits','source_qualified':False,'audit1':'CORRECTIONS_REQUIRED','audit2':'CORRECTIONS_REQUIRED'}
Path('.dev07-review/R1_TARGETED_VERIFICATION.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result))
