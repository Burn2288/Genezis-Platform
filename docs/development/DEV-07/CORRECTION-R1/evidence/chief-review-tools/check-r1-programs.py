"""Read-only program/output inventory review; executes no product tests."""
import ast,hashlib,json,subprocess,sys
from collections import Counter
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-r1-source').resolve();q=repo/'docs/development/DEV-07/qualification'
def git(*args):return subprocess.check_output(['git','-c','safe.directory='+str(repo).replace('\\','/'),'-C',str(repo),*args])
assert not git('status','--porcelain')
assert not(q/'control_binding.json').exists()
sys.path.insert(0,str(q));sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R1/qualification'))
from receipts import program_hashes
from inventory import expected
from plan import definitions
from r1_inventory import historical_inventory,definitions as r1_definitions,operator_names
programs=program_hashes(repo);parsed=0
for path,digest in programs.items():
 raw=git('show','HEAD:'+path);assert hashlib.sha256(raw).hexdigest()==digest,path
 if path.endswith('.py'):ast.parse(raw,filename=path);parsed+=1
artifacts=expected(repo);assert len(artifacts)==len(set(artifacts))
control=Path('.dev07-control').resolve()
old=json.loads(subprocess.check_output(['git','-c','safe.directory='+str(control).replace('\\','/'),'-C',str(control),'show','5c4c6b66041321c535ca8f27e7c4d23684a4b9c9:docs/development/DEV-07/qualification/control_binding.json']))
assert not(set(old['artifact_paths'])-set(artifacts)), 'Old expected outputs dropped'
assert not(set(old['program_sha256'])-set(programs)), 'Old pinned programs dropped'
history=historical_inventory(repo)
assert Counter(history['ordinary'])==Counter(old['feature_inventory'])-Counter(history['ignored'])
assert len(definitions(repo))==68 and len(r1_definitions(repo))==21
assert set(operator_names().values())=={'postgres::inspection::tests::real_postgres_r1_catalog_capture_and_additive_structure_drift','postgres::inspection::tests::real_postgres_r1_declared_empty_schema_contract'}
result={'status':'PROGRAM_SCOPE_AND_FINITE_OUTPUT_INVENTORY_REVIEW_NOT_QUALIFICATION','source':git('rev-parse','HEAD').decode().strip(),'tree':git('rev-parse','HEAD^{tree}').decode().strip(),'program_hashes_verified':len(programs),'Python_programs_AST_parsed':parsed,'finite_output_paths':len(artifacts),'all_old_output_paths_preserved':len(old['artifact_paths']),'old_pinned_program_paths_retained':len(old['program_sha256']),'original_requirements':len(definitions(repo)),'R1_case_rows':len(r1_definitions(repo)),'historical_ordinary_counter':len(history['ordinary']),'historical_isolated_names':len(history['ignored']),'new_S2_operator_names':operator_names(),'product_tests_executed':False,'source_or_control_frozen':False}
Path('.dev07-review/R1_PROGRAM_REVIEW_DRAFT.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result))
