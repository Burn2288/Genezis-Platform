"""Explicit DEV09 metadata-guard adapter; all DEV08 execution/semantic bytes unchanged."""
import argparse,importlib,sys,json
from pathlib import Path
sys.dont_write_bytecode=True
from dev09_common import ROOT,git,sha,baseline,source_tree
OLD=Path('docs/development/DEV-08/qualification')
MODULES=('dev08_common','dev08_control_proposal','dev08_run','dev08_collect')

def receipt(repo,source):
 baseline(repo)
 for p in [ROOT/'qualification/dev09_dev08_adapter.py',ROOT/'qualification/dev09_common.py']:
  assert (repo/p).read_bytes()==git(repo,'show',source+':'+p.as_posix()),'UNCOMMITTED_ADAPTER_INPUT'
 return dict(adapter='dev09_dev08_source_scope_v1',adapter_sha256=sha((repo/ROOT/'qualification/dev09_dev08_adapter.py').read_bytes()),guard_sha256=sha((repo/ROOT/'qualification/dev09_common.py').read_bytes()),old_module_sha256={name:sha((repo/OLD/(name+'.py')).read_bytes())for name in MODULES},source=source,tree=source_tree(repo,source),replaced_callable='source_tree',unchanged_execution_and_semantics=True)

def load(repo,source):
 proof=receipt(repo,source)
 sys.path.insert(0,str(repo/OLD))
 loaded={}
 for name in MODULES:
  module=importlib.import_module(name)
  assert Path(module.__file__).resolve()==(repo/OLD/(name+'.py')).resolve()
  # The ONLY reassignment to old modules. Wildcard imports copied this callable,
  # so its binding is replaced in each actual importing module explicitly.
  assert callable(module.source_tree)
  module.source_tree=source_tree
  loaded[name]=module
 return loaded,proof

def propose(repo,source,default,feature,default_ignored,feature_ignored):
 modules,proof=load(repo,source)
 return modules['dev08_control_proposal'].propose(repo,source,default,feature,default_ignored,feature_ignored),proof

def collect(repo,output,binding):
 modules,proof=load(repo,binding['source'])
 return modules['dev08_collect'].validate(repo,output,binding),proof

if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['run','collect'])
 for n in ('repo','binding','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args();repo=a.repo.resolve();b=json.loads(a.binding.read_bytes())
 modules,proof=load(repo,b['source'])
 if a.mode=='run':
  assert a.qualification_authorized
  raise SystemExit(modules['dev08_run'].main(repo,a.binding,a.output))
 result=modules['dev08_collect'].validate(repo,a.output,b);print(json.dumps({'receipt':proof,'result':result},sort_keys=True))
