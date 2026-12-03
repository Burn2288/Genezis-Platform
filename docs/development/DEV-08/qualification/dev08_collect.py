"""Read-only DEV08 collector scaffold: no producer PASS is semantic evidence."""
import argparse,hashlib,importlib.util,json
from collections import Counter
from pathlib import Path
from dev08_common import *
def validate(repo,output,binding):
 assert binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'
 assert source_tree(repo,binding['source'])==binding['tree']
 assert binding['old_program_sha256']==old_pins(repo,binding['source'])and binding['new_program_sha256']==new_pins(repo,binding['source'])
 child=binding['regression_binding'];assert child['source']==binding['source']and child['tree']==binding['tree']
 old=old_module(repo,'dev08_retained_collector','collect.py').validate(repo,output/'regression',child)
 raw=json.loads((output/'regression/RESULT.json').read_bytes());b=baseline(repo)
 assert not(Counter(b['ordinary'])-Counter(raw['ordinary_names']))
 assert raw['isolated_name_executions']==b['isolated_name_executions']
 for name,count in b['requirements_counts'].items():assert len(child[name])==count
 # New native facts must be independently validated, never accepted from FACTS.json booleans alone.
 path=repo/DEV08/'qualification/dev08_native_facts.py';assert path.is_file(),'MISSING_NATIVE_FACT_VALIDATOR'
 spec=importlib.util.spec_from_file_location('dev08_native_fact_validator',path);module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
 new=module.validate(repo,output/'native',binding)
 result=json.loads((output/'RESULT.json').read_bytes());assert result['source']==binding['source']and result['tree']==binding['tree']and result['status']=='DEV08_ENGINEERING_CHECKS_COMPLETE'
 ids=[row['id']for row in json.loads((output/'REQUIREMENTS_RESULTS.json').read_bytes())];assert len(ids)==len(set(ids))==16 and set(ids)==set(binding['requirement_ids'])
 assert {p.relative_to(output).as_posix()for p in output.rglob('*')if p.is_file()}==set(binding['artifact_paths'])
 for p in output.rglob('*'):assert not p.is_symlink()
 cleanup=json.loads((output/'CLEANUP.json').read_bytes());assert cleanup['status']=='CLEANUP_COMPLETE'and cleanup['private_staging_absent']and not cleanup['residual_resources']
 return {'status':'DEV08_ACTUAL_FACTS_VERIFIED_NOT_INDEPENDENT_AUDIT','source':binding['source'],'tree':binding['tree'],'old_isolated_calls':160,'new':new}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','binding'):p.add_argument('--'+n,type=Path,required=True)
 a=p.parse_args();print(json.dumps(validate(a.repo,a.output,json.loads(a.binding.read_bytes())),sort_keys=True))
