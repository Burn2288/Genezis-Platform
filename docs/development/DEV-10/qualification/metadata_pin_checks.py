"""Metadata-only positive/negative checks; no subprocess/product execution."""
import sys;sys.dont_write_bytecode=True
import json,copy,types
from pathlib import Path
from reporting import require,digest
from dev10_source import scope,head,H9,git
from dev10_metadata_pins import ANCHOR,CURRENT,PATH,mapping,derive_inventory,admit_inventory
from dev10_dev09_adapter import load,install_nested_metadata_route
def rejected(fn):
 try:fn()
 except (AssertionError,KeyError,ValueError):return
 raise AssertionError('NEGATIVE_ACCEPTED')
def checks(repo,raw):
 source=head(repo);proof=scope(repo,source);reviewed=proof['reviewed_delta']
 record,approved=mapping(repo,source,reviewed)
 modules,receipt=load(repo,source,reviewed)
 baseline=modules['dev09_common'].baseline
 old=baseline(repo)
 require(old['program_sha256'][PATH]==ANCHOR,'HISTORICAL_PIN_REWRITTEN')
 for name in ('dev09_common','dev09_binding','dev09_run','dev09_collect','dev09_dev08_adapter'):
  require(modules[name].baseline is baseline,'DIFFERENT_NESTED_MAPPING')
 modules['dev09_dev08_adapter'].receipt(repo,source)
 old_modules,_=modules['dev09_dev08_adapter'].load(repo,source)
 require(old_modules['dev08_common'].new_pins(repo,source)[PATH]==CURRENT,'CURRENT_PIN_NOT_TRUTHFUL')
 sha=baseline.__globals__['sha']
 require(sha(approved)==ANCHOR and sha(approved+b'\n')==digest(approved+b'\n')and sha(b'other')==digest(b'other'),'UNBOUNDED_SHA_MAPPING')
 bad=copy.deepcopy(reviewed);bad[PATH]['after'][2]='0'*40
 rejected(lambda:mapping(repo,source,bad))
 value=derive_inventory(repo,source,raw);admitted=admit_inventory(repo,source,value)
 require(admitted['profiles']==json.loads(raw)['profiles']and admitted['execution_source']==json.loads(raw)['source'],'RAW_INVENTORY_REWRITTEN')
 bad=copy.deepcopy(value);bad['proof']['all_non_metadata_entries_sha256']='0'*64
 rejected(lambda:admit_inventory(repo,source,bad))
 rejected(lambda:derive_inventory(repo,source,raw+b'\n'))
 calls=[]
 fake=types.SimpleNamespace(run=lambda argv,*a,**kw:calls.append(list(argv)))
 runner=types.SimpleNamespace(subprocess=fake)
 collector=types.SimpleNamespace(recorded_regression_argv=modules['dev09_collect'].recorded_regression_argv._dev10_original)
 install_nested_metadata_route(repo,{'dev09_run':runner,'dev09_collect':collector})
 argv=[sys.executable,str(repo/'docs/development/DEV-09/qualification/dev09_dev08_adapter.py'),'run','--repo',str(repo),'--binding','/tmp/binding.json','--output','/tmp/output','--qualification-authorized']
 runner.subprocess.run(argv);require(calls==[argv]and argv[1]==str(repo/'docs/development/DEV-10/qualification/dev10_dev08_metadata.py'),'FALSE_RECORDED_ARGV')
 collector.recorded_regression_argv(argv)
 bad=list(argv);bad[1]='/tmp/arbitrary.py';rejected(lambda:collector.recorded_regression_argv(bad))
 require(all((repo/( 'docs/development/DEV-09/qualification/'+n+'.py')).read_bytes()==git(repo,'show',H9+':docs/development/DEV-09/qualification/'+n+'.py')for n in modules),'OLD_PROGRAM_CHANGED')
 return dict(status='METADATA_PIN_CHECKS_PASSED',source=source,tree=proof['tree'],bounded_mapping=record,negative_controls=['unreviewed_blob','changed_approved_bytes_not_mapped','other_bytes_not_mapped','forged_applicability','changed_raw_inventory','arbitrary_nested_launcher'],nested_actual_argv_checked=True,old_programs_unchanged=True,build_list_executions=0,product_bodies=0)
if __name__=='__main__':
 print(json.dumps(checks(Path.cwd(),Path(sys.argv[1]).read_bytes()),indent=2))
