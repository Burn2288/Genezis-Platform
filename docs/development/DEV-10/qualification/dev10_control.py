"""Actual full-run control proposal. No freeze API and no fabricated inventory."""
import sys;sys.dont_write_bytecode=True
import argparse,copy,json,re
from pathlib import Path
from reporting import require,digest,encoded,loads,safe_path
from dev10_source import *
from dev10_dev09_adapter import propose as old_propose
from dev10_metadata_pins import admit_inventory
SCHEMA='DEV10_FULL_QUALIFICATION_V1'
NATIVE_CONTRACT=ROOT+'fixtures/native_contract.json'
FACT_VALIDATOR=ROOT+'qualification/dev10_native_facts.py'
REQUIRED=[ROOT+'qualification/'+n+'.py'for n in ('dev10_source','dev10_control','dev10_dev09_adapter','dev10_inventory','dev10_run','dev10_collect','dev10_diagnostics','dev10_native_suite','reporting')]
PROFILES={'default','feature','module','native','dev10-module','dev10-native'}
OWN_OUTPUTS=['logs/locked-build.stdout.txt','logs/locked-build.stderr.txt','RESULT.json','REQUIREMENTS_RESULTS.json','SOURCE_DIFF_VERIFICATION.json','commands.json','CLEANUP.json','ADAPTER_RECEIPT.json','NATIVE_RECEIPT.json','SELF_CHECK.json','logs/dev09-body.stdout.txt','logs/dev09-body.stderr.txt','logs/identity-module.stdout.txt','logs/identity-module.stderr.txt','logs/dev10-native.stdout.txt','logs/dev10-native.stderr.txt']
def check_inventory(inv,source,source_tree):
 require(inv['source']==source and inv['tree']==source_tree and inv['test_bodies_executed']is False,'INVENTORY_SUBJECT')
 require(set(inv['profiles'])==PROFILES,'INVENTORY_PROFILES')
 for name,p in inv['profiles'].items():
  for field in ('counter','ignored_counter'):
   require(type(p[field])is dict and all(type(n)is str and n and type(c)is int and c>0 for n,c in p[field].items()),'INVENTORY_COUNTER_TYPE')
  require(all(p['counter'].get(n,0)>=c for n,c in p['ignored_counter'].items()),'IGNORED_INVENTORY_NOT_SUBSET')
  require(type(p['build_exit'])is int and p['build_exit']==0 and p['executables'],'INVENTORY_BUILD')
  require('--locked'in p['build_argv']and '--no-run'in p['build_argv'],'UNLOCKED_INVENTORY')
  for exe in p['executables']:
   require(re.fullmatch('[0-9a-f]{64}',exe['binary_sha256'])is not None and len(exe['listings'])==2,'INVENTORY_BINARY')
   for row,ignored in zip(exe['listings'],[False,True]):require(row['ignored_only']is ignored and type(row['actual_exit'])is int and row['actual_exit']==0,'INVENTORY_LIST')
 require(inv['profiles']['dev10-native']['counter']=={'dev10_identity_real':1}and inv['profiles']['dev10-native']['ignored_counter']=={'dev10_identity_real':1},'NATIVE_INVENTORY')
 require(any(n.startswith('identity::')for n in inv['profiles']['dev10-module']['counter']),'EMPTY_IDENTITY_INVENTORY')
 from native_contract_constants import REQUIRED_MODULE_TESTS
 require(all(inv['profiles']['dev10-module']['counter'].get(n)==1 and n not in inv['profiles']['dev10-module']['ignored_counter']for n in REQUIRED_MODULE_TESTS),'MISSING_ACTUAL_MODULE_WITNESS_INVENTORY')
def propose(repo,source,inv):
 inventory_input=inv;inv=admit_inventory(repo,source,inv)
 proof=scope(repo,source);inventory_entries=proof['entries']
 for p in REQUIRED+[WORKFLOW,NATIVE_CONTRACT,FACT_VALIDATOR,'crates/runtime/tests/dev10_identity_real.rs']:
  require(p in inventory_entries and inventory_entries[p][:2]==['100644','blob'],'MISSING_FULL_INTERFACE:'+p)
 import_map=imports(repo,source);require(set(REQUIRED)<=set(import_map),'MISSING_IMPORT_CLOSURE')
 check_inventory(inv,source,proof['tree'])
 legacy_inv=dict(source=source,tree=proof['tree'],test_bodies_executed=False,profiles={n:inv['profiles'][n]for n in ('default','feature','module','native')})
 if 'inventory_applicability'in inv:
  legacy_inv.update({k:inv[k]for k in ('execution_source','execution_tree','original_inventory_sha256','inventory_applicability')})
 old,adapter=old_propose(repo,source,legacy_inv,proof['reviewed_delta'])
 contract=json.loads(git(repo,'show',source+':'+NATIVE_CONTRACT));require(contract['schema']=='DEV10_NATIVE_FACT_CONTRACT_V1','NATIVE_CONTRACT')
 require(contract['status']=='IMPLEMENTED_WITH_EXACT_S4_API'and contract['cases'],'NATIVE_PRODUCER_UNAVAILABLE')
 from dev10_native_suite import validate_contract as validate_native_contract,failure_paths as native_failure_paths
 validate_native_contract(contract)
 from dev10_native_facts import source_context as native_source_context
 native_context=native_source_context(repo,source,contract['route_review_source'])
 require(native_context['routes']==native_context['reviewed_routes']==contract['reviewed_routes'],'UNREVIEWED_NATIVE_ROUTE_BYTES')
 caseids=[c['id']for c in contract['cases']];require(len(caseids)==len(set(caseids)),'DUPLICATE_NATIVE_CASE')
 artifacts=list(OWN_OUTPUTS)+['regression/'+p for p in old['artifact_paths']]+['native/'+p for p in contract['artifact_paths']]
 require(len(artifacts)==len(set(artifacts)),'DUPLICATE_OUTPUT')
 for p in artifacts:safe_path(p)
 return dict(schema=SCHEMA,status='PROPOSED_NOT_FROZEN',source=source,tree=proof['tree'],base=H9,d2_tree=D2,input_inventory=proof['entries'],reviewed_delta=proof['reviewed_delta'],program_sha256=pins(repo,source),import_inventory=import_map,workflow_sha256=digest(git(repo,'show',source+':'+WORKFLOW)),regression_binding=old,adapter_receipt=adapter,inventories=inventory_input,native_contract=contract,artifact_paths=artifacts,failure_artifact_paths=sorted(set(artifacts)|{'native/'+p for p in native_failure_paths()}),criteria=['DEV10-'+g for g in 'ABCDEFGHIJKLMNOPQRS'],product_execution='REQUIRED_NEW_ACTUAL_SOURCE10',ready=False,production_ready=False,achieved_level='NONE')
def validate_source_binding(repo,binding):
 """Actual metadata-only slice shared by full validation and tiny preflight."""
 proof=scope(repo,binding['source'],binding['reviewed_delta'])
 require(binding['tree']==proof['tree']and binding['input_inventory']==proof['entries'],'INPUT_INVENTORY_MISMATCH')
 require(binding['program_sha256']and binding['program_sha256']==pins(repo,binding['source']),'PROGRAM_PIN_MISMATCH')
 require(binding['import_inventory']and binding['import_inventory']==imports(repo,binding['source']),'IMPORT_INVENTORY_MISMATCH')
 require(binding['workflow_sha256']==digest(git(repo,'show',binding['source']+':'+WORKFLOW)),'WORKFLOW_BYTE_PIN')
 return proof

def frozen_copy(value):
 v=copy.deepcopy(value);v['status']='FROZEN_FOR_SINGLE_QUALIFICATION'
 if 'regression_binding'in v:v['regression_binding']=frozen_copy(v['regression_binding'])
 return v
def validate(repo,binding):
 require(binding['schema']==SCHEMA and binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION','CONTROL_NOT_FROZEN')
 validate_source_binding(repo,binding)
 require(binding==frozen_copy(propose(repo,binding['source'],binding['inventories'])),'CONTROL_CANONICAL_MISMATCH')
 return binding
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','inventories','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--source',required=True);a=p.parse_args()
 try:
  v=propose(a.repo.resolve(),a.source,json.loads(a.inventories.read_bytes()));require(not a.output.exists(),'OUTPUT_EXISTS');a.output.write_bytes(encoded(v))
 except Exception as e:print(json.dumps(dict(status='PROPOSAL_REJECTED',failure_class=type(e).__name__,reason='MISSING_OR_INVALID_FULL_INTERFACE_OR_INVENTORY',product_execution='NOT_RUN')));raise SystemExit(1)
