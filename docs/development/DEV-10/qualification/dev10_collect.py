"""Full actual Source10 collector; compact output NEVER masquerades as raw RESULT."""
import sys;sys.dont_write_bytecode=True
import argparse,importlib,json,re,shutil,tempfile
from collections import Counter
from pathlib import Path
from reporting import require,encoded,digest,Guard,finite_files,regular_bytes,loads
from dev10_source import scope,H9,git
from dev10_control import validate as validate_binding
from dev10_dev09_adapter import collect as old_collect

def metadata(output,binding,synthetic=False):
 require(finite_files(output,binding['artifact_paths'])==set(binding['artifact_paths']),'OUTPUT_SET')
 guard=Guard()
 for p in binding['artifact_paths']:guard.inspect(regular_bytes(output,p))
 r=loads(regular_bytes(output,'RESULT.json'),max_bytes=32*1024*1024)
 require(r['schema']=='DEV10_FULL_RESULT_V1'and r['status']==('SYNTHETIC_FULL_IO_NOT_PRODUCT'if synthetic else'EXECUTION_COMPLETE_PENDING_DELIVERY'),'PRODUCER_NOT_COMPLETE')
 require(r['source']==binding['source']and r['tree']==binding['tree'],'RESULT_SUBJECT')
 require(r['ready']is False and r['production_ready']is False and r['achieved_level']=='NONE'and r['missing']==[],'FALSE_READY')
 require(r['binding_sha256']==digest(encoded(binding)),'BINDING_DIGEST')
 require(set(r['hashes'])==set(binding['artifact_paths'])-{'RESULT.json'},'HASH_SET')
 for p,h in r['hashes'].items():require(digest(regular_bytes(output,p))==h,'HASH')
 require(r['steps']==json.loads(regular_bytes(output,'commands.json')),'COMMANDS')
 require([v['id']for v in r['steps']]==['dev09-body','locked-build','identity-module','dev10-native'],'STEP_SET')
 for step in r['steps']:require(type(step['actual_exit'])is int and step['actual_exit']==0,'ACTUAL_EXIT')
 rows=loads(regular_bytes(output,'REQUIREMENTS_RESULTS.json'),max_bytes=8*1024*1024);require([v['id']for v in rows]==binding['criteria'],'CRITERIA')
 for i,row in enumerate(rows):
  if synthetic:
   require(row['execution_source']is None and row['status']=='NOT_RUN'and row['actual_exit']is None,'SYNTHETIC_CANNOT_PASS');continue
  require(row['execution_source']==binding['source'],'ROW_SOURCE')
  if i==18:require(row['status']=='NOT_RUN'and row['actual_exit']is None,'DELIVERY_NOT_EXECUTED')
  else:require(row['status']=='PASS'and type(row['actual_exit'])is int and row['actual_exit']==0,'ROW_EXIT')
 return r,rows

def observations(repo,output,binding):
 # This module must be S5's exact, reviewed independent actual DB/wire observer,
 # implemented against the published S4 facade; absence is a closed dependency.
 name='dev10_native_facts';path=repo/'docs/development/DEV-10/qualification'/ (name+'.py')
 require(path.is_file(),'NATIVE_OBSERVER_UNAVAILABLE');module=importlib.import_module(name)
 require(Path(module.__file__).resolve()==path.resolve(),'FOREIGN_NATIVE_OBSERVER')
 value=module.validate(repo,output/'native',binding['native_contract'],binding['source'])
 require(value['status']=='DEV10_ACTUAL_NATIVE_OBSERVATIONS_VERIFIED'and value['execution_source']==binding['source'],'NATIVE_SUBJECT')
 require(value['criteria']==['DEV10-'+g for g in 'BCDEFGHIJKLMNOPQ'],'NATIVE_CRITERIA')
 return value

def semantic(repo,output,binding):
 old_manifest,adapter=old_collect(repo,output/'regression',binding['regression_binding'],binding['reviewed_delta'])
 require(old_manifest['source']==binding['source']and old_manifest['tree']==binding['tree'],'OLD_EXECUTION_SUBJECT')
 require(adapter==binding['adapter_receipt'],'ADAPTER_RECEIPT')
 # The old validator has checked this raw result. The compact old manifest is not
 # a raw result and carries no ordinary_names or isolated_name_executions fields.
 raw=json.loads(regular_bytes(output,'regression/regression/RESULT.json'))
 base=json.loads(git(repo,'show',H9+':docs/development/DEV-09/evidence/final/original-c2/regression/RESULT.json'))
 require(not(Counter(base['ordinary_names'])-Counter(raw['ordinary_names'])),'LOST_DEV09_ORDINARY')
 require(not(Counter(base['isolated_name_executions'])-Counter(raw['isolated_name_executions'])),'LOST_DEV09_ISOLATED')
 module=regular_bytes(output,'logs/identity-module.stdout.txt');actual=Counter(n.decode()for n in re.findall(rb'^test (\S+) \.\.\. ok$',module,re.M))
 expected={n:c for n,c in binding['inventories']['profiles']['dev10-module']['counter'].items()if n.startswith('identity::')and n not in binding['inventories']['profiles']['dev10-module']['ignored_counter']}
 require(dict(actual)==expected and actual,'IDENTITY_ACTUAL_COUNTER')
 build=[json.loads(line)for line in regular_bytes(output,'logs/locked-build.stdout.txt').splitlines()if line.startswith(b'{')]
 require(any(v.get('reason')=='build-finished'and v.get('success')is True for v in build),'ACTUAL_LOCKED_BUILD')
 native=observations(repo,output,binding)
 require(json.loads(regular_bytes(output,'NATIVE_RECEIPT.json'))==native,'NATIVE_RECEIPT')
 require(json.loads(regular_bytes(output,'ADAPTER_RECEIPT.json'))==adapter,'ADAPTER_OUTPUT')
 clean=json.loads(regular_bytes(output,'CLEANUP.json'));require(clean==dict(status='CLEANUP_COMPLETE',private_absent=True,regression_complete=True,native_complete=True),'CLEANUP')
 proof=json.loads(regular_bytes(output,'SOURCE_DIFF_VERIFICATION.json'));require(proof==dict(source=binding['source'],tree=binding['tree'],input_inventory_sha256=digest(encoded(binding['input_inventory'])),reviewed_delta=binding['reviewed_delta'],delivery='NOT_RUN'),'INPUT_APPLICABILITY')
 return native

def validate(repo,output,binding):
 validate_binding(repo,binding);r,rows=metadata(output,binding);semantic(repo,output,binding)
 receipt=json.loads(regular_bytes(output,'SELF_CHECK.json'));require(receipt['status']=='DEV10_PACKAGE_METADATA_CONTROLS_VERIFIED'and receipt['product_bodies_reexecuted']is False,'PACKAGE_SELF_CHECK')
 from dev10_selfcheck import NAMES
 require(receipt['rejected']==list(NAMES),'PACKAGE_CONTROLS')
 return dict(schema='DEV10_COLLECTOR_MANIFEST_V1',status='DEV10_ACTUAL_EXECUTION_VERIFIED_DELIVERY_NOT_RUN',source=binding['source'],tree=binding['tree'],criteria=rows,delivery='NOT_RUN',ready=False,production_ready=False,achieved_level='NONE')
if __name__=='__main__':
 from dev10_diagnostics import failure
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','binding'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--stage',type=Path);a=p.parse_args()
 try:
  binding=json.loads(a.binding.read_bytes());result=validate(a.repo.resolve(),a.output,binding)
  if a.stage is not None:
   require(not a.stage.exists(),'STAGE_EXISTS');g=Guard()
   # Large original raw files remain original bytes in this finite CI artifact;
   # never re-embed/normalize huge legacy RESULT into a new metadata document.
   for path in binding['artifact_paths']:g.persist(a.stage/'evidence'/path,regular_bytes(a.output,path))
   g.persist(a.stage/'REVIEW_MANIFEST.json',encoded(result))
  print(json.dumps(result,sort_keys=True))
 except Exception as e:print(json.dumps(failure('collect',1,e)));raise SystemExit(1)
