"""Metadata-only framework checks; no executable discovery/product/native/full CI."""
import ast,json,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path(__file__).resolve().parents[4]
sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'))
from dev09_common import baseline,safe_path
from dev09_inventory import cases,full_paths,parse_inventory
from dev09_collect import recorded_regression_argv
b=baseline(repo);c=cases(repo);paths=full_paths(repo)
assert len(paths)==len(set(paths))and {x['group']for x in c}==set('ABCDEFGHIJKLMNOPQR')
assert parse_inventory(b'same: test\nsame: test\nother: test\n')=={'other':1,'same':2}
checks=[]
def rejects(name,fn):
 try:fn()
 except (AssertionError,ValueError):checks.append(name)
 else:raise AssertionError('ACCEPTED:'+name)
for value in ['../bad','/absolute','a/../b','a//b','a\\b']:rejects('path:'+value,lambda v=value:safe_path(v))
rejects('empty-discovery',lambda:parse_inventory(b''))
rejects('unrecognized-discovery',lambda:parse_inventory(b'not an inventory\n'))
argv=['/usr/bin/python3','/ci/source/docs/development/DEV-09/qualification/dev09_dev08_adapter.py','run','--repo','/ci/source','--binding','/tmp/control.json','--output','/tmp/out','--qualification-authorized']
recorded_regression_argv(argv)
for name,index,value in [('wrong-program',1,'/other/run.py'),('missing-repo',3,'--missing'),('traversal',4,'/ci/../ci/source'),('duplicate-flag',5,'--repo')]:
 bad=argv.copy();bad[index]=value;rejects(name,lambda v=bad:recorded_regression_argv(v))
for p in (repo/'docs/development/DEV-09/qualification').glob('*.py'):ast.parse(p.read_text())
print(json.dumps({'status':'METADATA_FRAMEWORK_CHECKED_NOT_PRODUCT_QUALIFICATION','old_ordinary':sum(b['ordinary_counter'].values()),'old_isolated':sum(b['isolated_counter'].values()),'old_tamper_names':len(b['dev08_tamper_names']),'case_designs':len(c),'groups':18,'finite_output_paths':len(paths),'negative_metadata_checks':checks,'runtime_native_full_ci':'NOT_RUN'},indent=2))
