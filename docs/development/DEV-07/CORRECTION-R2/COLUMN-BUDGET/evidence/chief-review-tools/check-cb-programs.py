"""Read-only program/output scope review, not native execution or qualification."""
import ast,hashlib,json,os,subprocess,sys
from collections import Counter
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-cb-source').resolve();q=repo/'docs/development/DEV-07/qualification'
count=int(os.environ.get('GIT_CONFIG_COUNT','0'));os.environ['GIT_CONFIG_KEY_'+str(count)]='safe.directory';os.environ['GIT_CONFIG_VALUE_'+str(count)]=repo.as_posix();os.environ['GIT_CONFIG_COUNT']=str(count+1)
def git(*a):return subprocess.check_output(['git','-C',str(repo),*a])
assert not git('status','--porcelain') and not(q/'control_binding.json').exists()
sys.path.insert(0,str(q));sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R1/qualification'));sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R2/qualification'))
from receipts import program_hashes
from inventory import expected
from plan import definitions
from r1_inventory import definitions as r1_definitions
from r2_inventory import definitions as r2_definitions,column_definitions,historical_r2_inventory as historical_inventory
programs=program_hashes(repo);parsed=0
for path,digest in programs.items():
 raw=git('show','HEAD:'+path);assert hashlib.sha256(raw).hexdigest()==digest,path
 if path.endswith('.py'):ast.parse(raw,filename=path);parsed+=1
artifacts=expected(repo);assert len(artifacts)==len(set(artifacts))
control=Path('.dev07-control').resolve()
old=json.loads(subprocess.check_output(['git','-c','safe.directory='+control.as_posix(),'-C',str(control),'show','62d4879805a55b5ae3a649d5d049d0e381597cae:docs/development/DEV-07/qualification/control_binding.json']))
assert not(set(old['artifact_paths'])-set(artifacts)), 'Old expected outputs dropped'
assert not(set(old['program_sha256'])-set(programs)), 'Old pinned programs dropped'
history=historical_inventory(repo)
actual=json.loads(Path('.ci7-r2/success-46971323445/evidence/RESULT.json').read_bytes())
assert Counter(history['ordinary'])==Counter(actual['ordinary_names'])
assert history['isolated_name_executions']==actual['isolated_name_executions']
assert len(definitions(repo))==68 and len(r1_definitions(repo))==21 and len(r2_definitions(repo))==8 and len(column_definitions(repo))==2
assert r2_definitions(repo)==old['r2_admission_requirements']
result={'status':'PROGRAM_SCOPE_AND_FINITE_OUTPUT_INVENTORY_REVIEW_NOT_QUALIFICATION','source':git('rev-parse','HEAD').decode().strip(),'tree':git('rev-parse','HEAD^{tree}').decode().strip(),'program_hashes_verified':len(programs),'Python_programs_AST_parsed':parsed,'finite_output_paths':len(artifacts),'all_old_output_paths_preserved':len(old['artifact_paths']),'old_pinned_program_paths_retained':len(old['program_sha256']),'original_requirements':len(definitions(repo)),'R1_case_rows':len(r1_definitions(repo)),'R2_case_rows':len(r2_definitions(repo)),'column_budget_rows':len(column_definitions(repo)),'historical_ordinary_counter':len(history['ordinary']),'historical_isolated_invocations':sum(history['isolated_name_executions'].values()),'product_tests_executed':False,'source_or_control_frozen':False}
Path('.dev07-review/CB_PROGRAM_REVIEW_DRAFT.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
