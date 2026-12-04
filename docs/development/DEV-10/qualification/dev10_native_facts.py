"""Independent full native artifact validator. No DB/provider/cookie values exposed.
Native predicates run privately in the pinned producer. This validator binds every
closed predicate/count/exit to actual one-test execution, modules, Source and routes.
"""
import sys;sys.dont_write_bytecode=True
import json,re
from pathlib import Path
from collections import Counter
from reporting import require,loads,regular_bytes,digest,encoded,Guard,finite_files
from dev10_source import ROOT,git,tree,entries
from dev10_partial_native import ALL_CASES
from dev10_private_snapshot import TABLES
from native_contract_constants import REQUIRED_MODULE_TESTS,ROUTE_PATHS,NATIVE_CRITERIA
NATIVE_CRITERIA_GROUPS=set(NATIVE_CRITERIA)
STEPS={'image-pin','ca-generate','leaf-generate','leaf-sign','network-create','pg-create','pg-copy-server.key','pg-copy-server.crt','pg-start','tcp-ready','schema','probe-create','binary-copy','ca-copy','probe-start','private-provision','private-phase-read','private-phase-wire-read','shorten-access-private-fixture','install-real-transaction-fault','install-real-refresh-fault','install-real-access-audit-fault','private-phase-ack','probe','fixed-failure-observation-read','facts-private-read','wire-private-read','remove-container','remove-network','container-absent','network-absent'}

def validate_contract(contract):
 require(contract['schema']=='DEV10_NATIVE_FACT_CONTRACT_V1'and contract['status']=='IMPLEMENTED_WITH_EXACT_S4_API'and contract['coverage_complete']is True and contract['coverage_gaps']==[],'NATIVE_CONTRACT')
 require([r['id']for r in contract['cases']]==sorted(ALL_CASES),'NATIVE_CASES')
 require(contract['required_module_tests']==list(REQUIRED_MODULE_TESTS),'MODULE_WITNESSES')
 require(set(contract['reviewed_routes'])==set(ROUTE_PATHS),'REVIEWED_ROUTES')
 require(contract['runtime_uid']==10001 and contract['ignored_target_counter']=={'dev10_identity_real':1}and type(contract['ignored_target_counter']['dev10_identity_real'])is int,'ACTUAL_PROFILE')
 require(set(contract['criteria_coverage'])=={g[-1]for g in NATIVE_CRITERIA},'CRITERION_COVERAGE')
 for group,row in contract['criteria_coverage'].items():
  require(row['native_cases']and set(row['native_cases'])<=ALL_CASES and row['module_tests']==list(REQUIRED_MODULE_TESTS),'CRITERION_WITNESSES')
 for row in contract['cases']:
  require(row['facts_schema'].startswith('DEV10_')and row['expected_checks']and all(type(v)is str and v for v in row['expected_checks']),'EMPTY_OR_DUPLICATE_PREDICATES')
  require([v['table']for v in row['expected_tables']]==list(TABLES),'COMPLETE_TABLE_PROFILE')
  for v in row['expected_tables']:require(type(v['before_count'])is int and v['before_count']>=0 and type(v['after_count'])is int and v['after_count']>=0 and type(v['full_rows_equal'])is bool,'TABLE_PREDICATES')
 return contract

def source_context(repo,source,review_source):
 available=entries(repo,source);programs={Path(p).name:digest(git(repo,'show',source+':'+p))for p in available if p.startswith(ROOT+'qualification/')and p.endswith('.py')}
 return dict(tree=tree(repo,source),program_sha256=programs,schema_sha256=digest(git(repo,'show',source+':'+ROOT+'migrations/001_isolated_identity_session.sql')),routes={p:digest(git(repo,'show',source+':'+p))for p in ROUTE_PATHS},reviewed_routes={p:digest(git(repo,'show',review_source+':'+p))for p in ROUTE_PATHS},rust_sha256={p:digest(git(repo,'show',source+':'+p))for p in available if(p.startswith('crates/')and p.endswith(('.rs','.toml')))or p in {'Cargo.toml','Cargo.lock','rust-toolchain.toml'}})

def validate_case(root,rule,source,context,binary_sha,build_hash,pin_count):
 def read(path):return loads(regular_bytes(root,path),max_bytes=32*1024*1024)
 result=read('RESULT.json');require(result['schema']=='DEV10_PARTIAL_NATIVE_RESULT_V1'and result['status']=='AVAILABLE_CASE_OBSERVED_NOT_FULL_QUALIFICATION'and result['case']==rule['id'],'CASE_NOT_EXECUTED')
 require(result['execution_source']==source and result['execution_tree']==context['tree']and result['failure']is None and type(result['probe_actual_exit'])is int and result['probe_actual_exit']==0,'CASE_SUBJECT_EXIT')
 require(result['ready']is False and result['production_ready']is False and result['achieved_level']=='NONE'and result['criteria']=={'DEV10-'+g:'NOT_RUN'for g in 'ABCDEFGHIJKLMNOPQRS'},'CASE_FALSE_QUALIFICATION')
 subject=read('SUBJECT.json');require(set(subject)=={'schema','case','execution_source','execution_tree','binary_sha256','binary_build_source','binary_build_tree','build_record_sha256','rust_input_pins_verified','images','program_sha256','schema_sha256','native_contract','achieved_level','production_ready'},'CLOSED_SUBJECT_FIELDS');require(subject['schema']=='DEV10_PARTIAL_NATIVE_SUBJECT_V1'and subject['case']==rule['id']and subject['execution_source']==source and subject['execution_tree']==context['tree'],'SUBJECT')
 require(subject['binary_sha256']==binary_sha and subject['binary_build_source']==source and subject['binary_build_tree']==context['tree'],'ACTUAL_BUILT_BINARY')
 require(subject['build_record_sha256']==build_hash and type(subject['rust_input_pins_verified'])is int and subject['rust_input_pins_verified']==pin_count and set(subject['images'])=={'postgres:16.8-alpine','debian:trixie-slim'}and all(re.fullmatch('sha256:[0-9a-f]{64}',v)is not None for v in subject['images'].values())and subject['native_contract']=='PARTIAL_NOT_FROZEN'and subject['production_ready']is False and subject['achieved_level']=='NONE','SUBJECT_PROFILE_AND_ACTUAL_BUILD')
 require(subject['program_sha256']==context['program_sha256']and subject['schema_sha256']==context['schema_sha256'],'CONSUMED_NATIVE_BYTES')
 facts=read('FACTS.json');require(sorted(facts)==rule['facts_keys']and facts['schema']==rule['facts_schema']and facts['status']==rule['facts_status']and facts['case']==rule['id'],'CLOSED_NATIVE_FACTS')
 require(facts['checks']==rule['expected_checks']and facts.get('setup_checks')==rule['expected_setup_checks']and facts['tables']==rule['expected_tables'],'ACTUAL_PRIVATE_PREDICATES')
 require(facts['production_ready']is False and facts['achieved_level']=='NONE','FACTS_FALSE_PRODUCTION')
 if 'runtime_uid'in facts:require(type(facts['runtime_uid'])is int and facts['runtime_uid']==10001,'ACTUAL_RUNTIME_UID')
 for field in ('criteria','criteria_status'):
  if field in facts:require(facts[field]=='NOT_RUN_PENDING_COMPLETE_NATIVE_CONTRACT','CASE_FALSE_CRITERION_PASS')
 for row in facts['tables']:require(set(row)=={'table','before_count','after_count','full_rows_equal'}and type(row['before_count'])is int and type(row['after_count'])is int and type(row['full_rows_equal'])is bool,'PRIVATE_ROW_EXPORT_OR_COUNTER_TYPE')
 stdout=regular_bytes(root,'probe.stdout.txt');stderr=regular_bytes(root,'probe.stderr.txt')
 require(not stderr and re.search(rb'^test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;',stdout,re.M)is not None and stdout.count(b'test dev10_identity_real ... ')==1,'ACTUAL_ONE_TEST_BODY')
 require(all(not line or line.startswith((b'running 1 test',b'test dev10_identity_real ... DEV10_S5_',b'ok',b'test result: ok.'))for line in stdout.splitlines()),'UNBOUNDED_PROBE_OUTPUT')
 commands=read('commands.json');probes=[]
 for row in commands:
  require(set(row)=={'step','argv','actual_exit','stdout_sha256','stderr_sha256'}and row['step']in STEPS and type(row['actual_exit'])is int,'COMMAND_RECORD')
  require(type(row['argv'])is list and row['argv']and all(type(v)is str and '\x00'not in v for v in row['argv']),'COMMAND_ARGV')
  for field in ('stdout_sha256','stderr_sha256'):require(re.fullmatch('[0-9a-f]{64}',row[field])is not None,'COMMAND_HASH')
  if row['step']=='probe':probes.append(row)
  elif row['step']in {'container-absent','network-absent'}:require(row['actual_exit']!=0,'RESOURCE_STILL_PRESENT')
  elif row['step']not in {'tcp-ready','private-phase-read','fixed-failure-observation-read'}:require(row['actual_exit']==0,'COMMAND_FAILED')
 counts=Counter(r['step']for r in commands)
 for step,count in {'image-pin':2,'ca-generate':1,'leaf-generate':1,'leaf-sign':1,'network-create':1,'pg-create':1,'pg-copy-server.key':1,'pg-copy-server.crt':1,'pg-start':1,'schema':1,'probe-create':1,'binary-copy':1,'ca-copy':1,'probe-start':1,'private-provision':1,'probe':1,'facts-private-read':1,'fixed-failure-observation-read':1,'remove-container':2,'remove-network':1,'container-absent':2,'network-absent':1}.items():require(counts[step]==count,'ACTUAL_CASE_LIFECYCLE_COMMANDS')
 require(any(r['step']=='tcp-ready'and r['actual_exit']==0 for r in commands),'ACTUAL_PRIMARY_READY')
 require(len(probes)==1,'PROBE_COMMAND_COUNT');p=probes[0]
 require(p['actual_exit']==0 and p['argv'][:4]==['docker','exec','--user','10001:10001']and p['argv'][-6:]==['/probe','--exact','dev10_identity_real','--ignored','--nocapture','--test-threads=1'],'PROBE_ACTUAL_UID_AND_SELECTION')
 require(p['stdout_sha256']==digest(stdout)and p['stderr_sha256']==digest(stderr),'PROBE_RAW_BYTES')
 cleanup=read('CLEANUP.json');require(cleanup==dict(status='CLEANUP_COMPLETE',containers_absent=True,private_directory_absent=True,network_absent=True,no_host_port=True),'CLEANUP')
 refusal=read('ACTUAL_REFUSAL_FACTS.json')
 if refusal is not None:require(set(refusal)=={'code','handler_calls','commit'}and refusal['code']in {'InvalidRequest','NotFound','Forbidden','TemporarilyUnavailable','VersionConflict','IdempotencyConflict','AuditUnavailable'}and type(refusal['handler_calls'])is int and refusal['handler_calls']in (0,1)and refusal['commit']in {'NotAttempted','Rejected','Confirmed','NotConfirmed'},'PRIVATE_FAILURE_EXPORT')
 return dict(case=rule['id'],actual_exit=0,predicate_count=len(facts['checks']),source=source)

def validate(repo,output,contract,source,synthetic=False):
 from dev10_native_suite import paths
 validate_contract(contract);require(contract['artifact_paths']==paths(),'NATIVE_OUTPUT_CONTRACT');context=source_context(repo,source,contract['route_review_source'])
 require(context['routes']==context['reviewed_routes']==contract['reviewed_routes'],'REVIEWED_ROUTE_BYTES_CHANGED')
 require(finite_files(output,contract['artifact_paths'])==set(contract['artifact_paths']),'FINITE_NATIVE_SET')
 guard=Guard()
 for p in contract['artifact_paths']:guard.inspect(regular_bytes(output,p))
 def read(path):return loads(regular_bytes(output,path),max_bytes=32*1024*1024)
 result=read('RESULT.json');require(result['schema']=='DEV10_NATIVE_SUITE_RESULT_V1'and result['status']=='EXECUTION_COMPLETE_REQUIRES_INDEPENDENT_NATIVE_VALIDATOR'and result['source']==source and result['tree']==context['tree']and result['failure']is None and result['ready']is False and result['production_ready']is False and result['achieved_level']=='NONE','SUITE_SUBJECT_STATUS')
 ids=[r['id']for r in contract['cases']];require(result['planned_case_count']==len(ids)and result['case_rows']==[dict(case=c,actual_exit=0,status='AVAILABLE_CASE_OBSERVED_NOT_FULL_QUALIFICATION')for c in ids],'ACTUAL_CASE_COUNTER')
 build=read('BUILD_APPLICABILITY.json');require(build['source']==source and build['tree']==context['tree']and type(build['actual_exit'])is int and build['actual_exit']==0 and len(build['binaries'])==1,'BUILD_SUBJECT')
 require(build['pins']==context['rust_sha256']and '--locked'in build['argv']and '--no-run'in build['argv']and '--test'in build['argv']and 'dev10_identity_real'in build['argv']and '--cfg dev10_real_qualification'in build['selected_environment']['RUSTFLAGS'],'ACTUAL_LOCKED_SOURCE_BUILD')
 binary_sha=build['binaries'][0]['sha256'];require(type(binary_sha)is str and re.fullmatch('[0-9a-f]{64}',binary_sha)is not None,'BUILT_BINARY_HASH_TYPE');inventory=read('CASE_INVENTORY.json');require(inventory==dict(source=source,cases=ids,ignored_target_counter={'dev10_identity_real':1},actual_binary_sha256=binary_sha)and type(inventory['ignored_target_counter']['dev10_identity_real'])is int,'ACTUAL_NATIVE_INVENTORY')
 commands=read('COMMANDS.json');require(len(commands)==len(ids)+2 and [r['case']for r in commands[2:]]==ids and all(type(r['actual_exit'])is int and r['actual_exit']==0 for r in commands),'SUITE_COMMANDS')
 expected_listing=digest(b'dev10_identity_real: test\n')
 for row,args in zip(commands[:2],(['--list','--format','terse'],['--ignored','--list','--format','terse'])):require(row['argv'][1:]==args and row['stdout_sha256']==expected_listing and row['stderr_sha256']==digest(b''),'ACTUAL_LISTING')
 case_rows=[validate_case(output/'cases'/r['id'],r,source,context,binary_sha,digest(regular_bytes(output,'BUILD_APPLICABILITY.json')),len(build['pins']))for r in contract['cases']]
 require(read('CLEANUP.json')==dict(status='CLEANUP_COMPLETE',case_count=len(ids)),'SUITE_CLEANUP')
 module=regular_bytes(output.parent,'logs/identity-module.stdout.txt');passed=Counter(n.decode()for n in re.findall(rb'^test (\S+) \.\.\. ok$',module,re.M))
 require(all(passed[n]==1 for n in REQUIRED_MODULE_TESTS),'ACTUAL_REQUIRED_MODULE_WITNESSES')
 require(re.search(rb'test result: ok\. [1-9][0-9]* passed; 0 failed;',module)is not None,'ACTUAL_MODULE_EXIT_SUMMARY')
 # The unchanged old semantic collector is called by the outer collector before
 # and after this validator. Keep its actual X10 subject; never replay C3 metadata.
 legacy=json.loads(regular_bytes(output.parent,'regression/RESULT.json'))
 require(legacy['status']=='DEV09_ENGINEERING_EXECUTION_COMPLETE_PENDING_DELIVERY'and legacy['source']==source and legacy['tree']==context['tree'],'INHERITED_ACTUAL_SOURCE10_REGRESSION')
 require(all(type(s['actual_exit'])is int and s['actual_exit']==0 for s in legacy['steps']),'INHERITED_ACTUAL_EXITS')
 status='DEV10_NATIVE_FACTS_SYNTHETIC_API_VERIFIED_NOT_PRODUCT'if synthetic else'DEV10_ACTUAL_NATIVE_OBSERVATIONS_VERIFIED'
 return dict(status=status,execution_source=source,tree=context['tree'],criteria=[]if synthetic else list(NATIVE_CRITERIA),case_counter={r['case']:1 for r in case_rows},actual_case_count=len(case_rows),ignored_target_counter={'dev10_identity_real':1},module_witness_count=len(REQUIRED_MODULE_TESTS),uncertainty='INHERITED_ACTUAL_DEV09_KERNEL_CASE_PLUS_NEW_SESSION_EXECUTIONS_AND_REVIEWED_RECEIPT_GATED_ROUTE',new_session_lost_ack='NOT_EXECUTED_NOT_REQUIRED',reviewed_route_sha256=context['routes'],production_ready=False,achieved_level='NONE')
