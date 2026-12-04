"""Bounded DEV10 source/pin metadata adaptation; old execution semantics unchanged."""
import sys;sys.dont_write_bytecode=True
import argparse,importlib,json
from pathlib import Path
from reporting import require,digest,encoded
from dev10_source import H9,ROOT,git,scope,head
from dev10_metadata_pins import install_baseline
OLD='docs/development/DEV-09/qualification/'
MODULES=('dev09_common','dev09_binding','dev09_run','dev09_collect','dev09_dev08_adapter')
def load(repo,source,reviewed):
 proof=scope(repo,source,reviewed);sys.path.insert(0,str(repo.joinpath(*Path(OLD).parts)));loaded={}
 # Entire old qualification AND fixtures are protected by H9 scope. Independently
 # match the imported callable modules' bytes before changing one metadata hook.
 for name in MODULES:
  p=OLD+name+'.py';raw=git(repo,'show',H9+':'+p);require((repo/p).read_bytes()==raw,'OLD_PROGRAM_CHANGED')
  module=importlib.import_module(name);require(Path(module.__file__).resolve()==(repo/p).resolve(),'FOREIGN_IMPORT')
  loaded[name]=module
 pin_mapping=install_baseline(repo,source,reviewed,loaded)
 install_nested_metadata_route(repo,loaded)
 def source_tree(actual_repo,actual_source):
  require(Path(actual_repo).resolve()==repo.resolve()and actual_source==source,'ADAPTER_SUBJECT')
  return scope(repo,source,reviewed)['tree']
 for name,module in loaded.items():
  require(callable(getattr(module,'source_tree',None)),'METADATA_HOOK_MISSING');module.source_tree=source_tree
 return loaded,dict(adapter='DEV10_H9_EXACT_SOURCE_METADATA_ONLY_V1',source=source,tree=proof['tree'],replaced_callable='source_tree',bounded_metadata_pin_mapping=pin_mapping,nested_metadata_launcher=ROOT+'qualification/dev10_dev08_metadata.py',old_program_sha256={OLD+n+'.py':digest((repo/(OLD+n+'.py')).read_bytes())for n in MODULES},reviewed_delta_sha256=digest(encoded(reviewed)),execution_semantics_unchanged=True)
def install_nested_metadata_route(repo,modules):
 # The old runner records this same mutable argv AFTER run(), so the actual new
 # launcher path is recorded truthfully. All other subprocesses are untouched.
 old_path=str(repo/'docs/development/DEV-09/qualification/dev09_dev08_adapter.py')
 new_path=str(repo/ROOT/'qualification/dev10_dev08_metadata.py')
 runner=modules['dev09_run'];collector=modules['dev09_collect']
 original_check=getattr(collector.recorded_regression_argv,'_dev10_original',collector.recorded_regression_argv)
 def checked_argv(argv):
  require(type(argv)is list and len(argv)==10 and argv[1]==new_path,'NESTED_METADATA_ROUTE')
  checked=list(argv);checked[1]=old_path;original_check(checked)
 checked_argv._dev10_original=original_check;collector.recorded_regression_argv=checked_argv
 base=getattr(runner.subprocess,'_dev10_original',runner.subprocess)
 class ProcessRoute:
  _dev10_original=base
  def __getattr__(self,key):return getattr(base,key)
  def run(self,argv,*args,**kwargs):
   if type(argv)is list and len(argv)>1 and argv[1]==old_path:
    original_check(argv);argv[1]=new_path
   return base.run(argv,*args,**kwargs)
 runner.subprocess=ProcessRoute()
def propose(repo,source,inventories,reviewed):
 modules,receipt=load(repo,source,reviewed);return modules['dev09_binding'].propose(repo,source,inventories),receipt
def collect(repo,output,binding,reviewed):
 modules,receipt=load(repo,binding['source'],reviewed)
 return modules['dev09_collect'].validate(repo,output,binding),receipt
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['run','collect'])
 for n in ('repo','binding','reviewed-delta','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args();repo=a.repo.resolve();b=json.loads(a.binding.read_bytes());reviewed=json.loads(a.reviewed_delta.read_bytes());modules,receipt=load(repo,b['source'],reviewed)
 if a.mode=='run':
  require(a.qualification_authorized,'EXECUTION_NOT_AUTHORIZED')
  # This is unchanged ACTUAL DEV09 producer on actual Source10 compiled inputs,
  # never old C3 retained verification or a prior result copied under a new SHA.
  raise SystemExit(modules['dev09_run'].main(repo,a.binding,a.output))
 manifest=modules['dev09_collect'].validate(repo,a.output,b)
 print(json.dumps(dict(manifest=manifest,adapter=receipt),sort_keys=True))
