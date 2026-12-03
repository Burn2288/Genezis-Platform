"""Minimal finite synthetic IO preflight of ACTUAL complete native validator.
Only Git metadata context is substituted. No product/PG/build bodies execute.
Synthetic receipts return no product criteria and cannot pass outer collector.
"""
import sys;sys.dont_write_bytecode=True
import copy,json,tempfile
from pathlib import Path
from unittest.mock import patch
from collections import Counter
from reporting import require,encoded,digest
import dev10_native_facts as facts
from dev10_native_suite import validate_contract

def write(root,path,value):
 p=root/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(encoded(value))

def package(root,contract):
 source='a'*40;tree='b'*40;binary_sha='c'*64;ctx=dict(tree=tree,program_sha256={'synthetic.py':'d'*64},schema_sha256='e'*64,routes=contract['reviewed_routes'],reviewed_routes=contract['reviewed_routes'],rust_sha256={'Cargo.toml':'f'*64})
 build=dict(source=source,tree=tree,actual_exit=0,binaries=[dict(path='/synthetic/probe',sha256=binary_sha)],pins=ctx['rust_sha256'],argv=['cargo','test','--test','dev10_identity_real','--locked','--no-run'],selected_environment=dict(RUSTFLAGS='--cfg dev10_real_qualification --check-cfg=cfg(dev10_real_qualification)'))
 write(root,'BUILD_APPLICABILITY.json',build);build_hash=digest((root/'BUILD_APPLICABILITY.json').read_bytes());ids=[r['id']for r in contract['cases']]
 listing=digest(b'dev10_identity_real: test\n');commands=[dict(argv=['/synthetic/probe',*args],actual_exit=0,stdout_sha256=listing,stderr_sha256=digest(b''))for args in (['--list','--format','terse'],['--ignored','--list','--format','terse'])]+[dict(case=c,actual_exit=0)for c in ids]
 write(root,'COMMANDS.json',commands);write(root,'CASE_INVENTORY.json',dict(source=source,cases=ids,ignored_target_counter={'dev10_identity_real':1},actual_binary_sha256=binary_sha));write(root,'CLEANUP.json',dict(status='CLEANUP_COMPLETE',case_count=len(ids)))
 write(root,'RESULT.json',dict(schema='DEV10_NATIVE_SUITE_RESULT_V1',status='EXECUTION_COMPLETE_REQUIRES_INDEPENDENT_NATIVE_VALIDATOR',source=source,tree=tree,case_rows=[dict(case=c,actual_exit=0,status='AVAILABLE_CASE_OBSERVED_NOT_FULL_QUALIFICATION')for c in ids],planned_case_count=len(ids),failure=None,ready=False,production_ready=False,achieved_level='NONE'))
 for rule in contract['cases']:
  c=rule['id'];p='cases/'+c+'/'
  v=dict(schema=rule['facts_schema'],case=c,status=rule['facts_status'],checks=rule['expected_checks'],tables=rule['expected_tables'],production_ready=False,achieved_level='NONE')
  for key in rule['facts_keys']:
   if key=='setup_checks':v[key]=rule['expected_setup_checks']
   elif key=='runtime_uid':v[key]=10001
   elif key in ('criteria','criteria_status'):v[key]='NOT_RUN_PENDING_COMPLETE_NATIVE_CONTRACT'
  require(sorted(v)==rule['facts_keys'],'SYNTHETIC_FACT_SHAPE');write(root,p+'FACTS.json',v)
  write(root,p+'RESULT.json',dict(schema='DEV10_PARTIAL_NATIVE_RESULT_V1',status='AVAILABLE_CASE_OBSERVED_NOT_FULL_QUALIFICATION',case=c,execution_source=source,execution_tree=tree,failure=None,probe_actual_exit=0,criteria={'DEV10-'+g:'NOT_RUN'for g in 'ABCDEFGHIJKLMNOPQRS'},ready=False,production_ready=False,achieved_level='NONE'))
  write(root,p+'SUBJECT.json',dict(schema='DEV10_PARTIAL_NATIVE_SUBJECT_V1',case=c,execution_source=source,execution_tree=tree,binary_sha256=binary_sha,binary_build_source=source,binary_build_tree=tree,build_record_sha256=build_hash,rust_input_pins_verified=1,images={'postgres:16.8-alpine':'sha256:'+'1'*64,'debian:trixie-slim':'sha256:'+'2'*64},program_sha256=ctx['program_sha256'],schema_sha256=ctx['schema_sha256'],native_contract='PARTIAL_NOT_FROZEN',achieved_level='NONE',production_ready=False))
  write(root,p+'CLEANUP.json',dict(status='CLEANUP_COMPLETE',containers_absent=True,private_directory_absent=True,network_absent=True,no_host_port=True));write(root,p+'ACTUAL_REFUSAL_FACTS.json',None);write(root,p+'SNAPSHOT_COMPARISON.json',dict(synthetic=True))
  stdout=b'\nrunning 1 test\ntest dev10_identity_real ... DEV10_S5_SYNTHETIC_IO\nok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n\n'
  (root/(p+'probe.stdout.txt')).write_bytes(stdout);(root/(p+'probe.stderr.txt')).write_bytes(b'')
  step_counts={'image-pin':2,'ca-generate':1,'leaf-generate':1,'leaf-sign':1,'network-create':1,'pg-create':1,'pg-copy-server.key':1,'pg-copy-server.crt':1,'pg-start':1,'tcp-ready':1,'schema':1,'probe-create':1,'binary-copy':1,'ca-copy':1,'probe-start':1,'private-provision':1,'probe':1,'facts-private-read':1,'fixed-failure-observation-read':1,'remove-container':2,'remove-network':1,'container-absent':2,'network-absent':1}
  rows=[]
  for step,count in step_counts.items():
   for _ in range(count):rows.append(dict(step=step,argv=['docker','exec','--user','10001:10001','synthetic','/probe','--exact','dev10_identity_real','--ignored','--nocapture','--test-threads=1']if step=='probe'else['docker','synthetic'],actual_exit=1 if step in {'container-absent','network-absent'}else 0,stdout_sha256=digest(stdout)if step=='probe'else digest(b''),stderr_sha256=digest(b'')))
  write(root,p+'commands.json',rows)
 module='\n'.join('test '+name+' ... ok'for name in contract['required_module_tests'])+'\ntest result: ok. 26 passed; 0 failed;\n';(root.parent/'logs').mkdir();(root.parent/'logs/identity-module.stdout.txt').write_text(module)
 write(root.parent,'regression/RESULT.json',dict(status='DEV09_ENGINEERING_EXECUTION_COMPLETE_PENDING_DELIVERY',source=source,tree=tree,steps=[dict(actual_exit=0)]))
 return ctx,source

def check():
 repo=Path(__file__).resolve().parents[4];contract=json.loads((repo/'docs/development/DEV-10/fixtures/native_contract.json').read_bytes());validate_contract(contract);checks=['actual-complete-contract-api']
 with tempfile.TemporaryDirectory(prefix='dev10-native-facts-')as tmp:
  root=Path(tmp)/'native';root.mkdir();ctx,source=package(root,contract)
  with patch.object(facts,'source_context',return_value=ctx):
   result=facts.validate(repo,root,contract,source,synthetic=True);require(result['criteria']==[]and result['status']=='DEV10_NATIVE_FACTS_SYNTHETIC_API_VERIFIED_NOT_PRODUCT','SYNTHETIC_FALSE_PASS');checks.append('actual-full-fifty-case-validator-api-synthetic-io')
   def reject(name,path,change,raw=False):
    p=root/path;saved=p.read_bytes()
    try:
     p.write_bytes(change(saved)if raw else encoded(change(json.loads(saved))))
     try:facts.validate(repo,root,contract,source,synthetic=True)
     except (ValueError,KeyError):checks.append(name)
     else:raise ValueError('CORRUPTION_ACCEPTED:'+name)
    finally:p.write_bytes(saved)
   case=contract['cases'][0]['id'];prefix='cases/'+case+'/'
   def updated(v,**kw):v.update(kw);return v
   reject('stale-case-source',prefix+'RESULT.json',lambda v:updated(v,execution_source='f'*40))
   reject('false-exit-type',prefix+'RESULT.json',lambda v:updated(v,probe_actual_exit=False))
   reject('predicate-deletion',prefix+'FACTS.json',lambda v:updated(v,checks=v['checks'][:-1]))
   def bad_table(v):v['tables'][0]['before_count']=False;return v
   reject('coerced-table-counter',prefix+'FACTS.json',bad_table)
   field='criteria_status'if 'criteria_status'in contract['cases'][0]['facts_keys']else'criteria'
   reject('per-case-false-pass',prefix+'FACTS.json',lambda v:updated(v,**{field:'PASS'}))
   reject('private-unknown-field',prefix+'FACTS.json',lambda v:updated(v,provider_subject='synthetic-private-value'))
   reject('wrong-binary',prefix+'SUBJECT.json',lambda v:updated(v,binary_sha256='f'*64))
   reject('zero-actual-body',prefix+'probe.stdout.txt',lambda v:v.replace(b'1 passed',b'0 passed'),True)
   reject('unbounded-native-output',prefix+'probe.stdout.txt',lambda v:v+b'synthetic-private-cookie\n',True)
   reject('missing-module-proof','../logs/identity-module.stdout.txt',lambda v:v.replace(contract['required_module_tests'][0].encode(),b'missing_witness'),True)
   reject('retained-subject-not-current','../regression/RESULT.json',lambda v:updated(v,source='f'*40))
   reject('bad-cleanup',prefix+'CLEANUP.json',lambda v:updated(v,network_absent=False))
 return dict(status='DEV10_COMPLETE_NATIVE_FACTS_SYNTHETIC_API_PREFLIGHT_VERIFIED',checks=checks,body_processes_executed=0,native_db_execution=False,criteria='NOT_RUN',achieved_level='NONE',production_ready=False)
if __name__=='__main__':print(json.dumps(check(),indent=2))
