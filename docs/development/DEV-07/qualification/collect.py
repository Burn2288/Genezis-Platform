"""Read-only DEV07 final collector. No test execution or audit verdict."""
import argparse,hashlib,importlib.util,json,re,subprocess,sys
from collections import Counter
from pathlib import Path
from privacy import Guard
BASE='06dd02ce55f27cd5c202ab285d6942adb286bc2a'
def validate(repo,output,binding):
 assert binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'
 assert binding['requirements']==__import__('plan').definitions(repo)
 sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R1/qualification'))
 from r1_inventory import definitions as r1_definitions,historical_inventory
 assert binding['r1_requirements']==r1_definitions(repo)and binding['historical_dev07_inventory']==historical_inventory(repo)
 sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R2/qualification'))
 from r2_inventory import definitions as r2_definitions,historical_inventory as r2_historical,column_definitions,historical_r2_inventory,rollback_sql
 assert binding['r2_admission_requirements']==r2_definitions(repo)and binding['historical_R1_inventory']==r2_historical(repo)
 assert binding['column_budget_requirements']==column_definitions(repo)and binding['historical_R2_inventory']==historical_r2_inventory(repo)
 from receipts import program_hashes
 assert binding['program_sha256']==program_hashes(repo)
 assert len(binding['requirement_ids'])==len(set(binding['requirement_ids']))==len(binding['requirements'])
 assert set(binding['requirement_ids'])==set(binding['requirements'])
 source=binding['source'];tree=binding['tree']
 git=lambda *args:subprocess.check_output(['git','-C',str(repo),*args])
 assert git('rev-parse',source+'^{tree}').decode().strip()==tree
 r=json.loads((output/'RESULT.json').read_bytes());assert r['status']=='DEV07_ENGINEERING_CHECKS_COMPLETE'
 assert r['source']==source and r['tree']==tree and r['ready']is False and r['production_ready']is False and r['achieved_level']=='NONE'
 historical=json.loads(git('show',BASE+':docs/development/DEV-06/evidence/final/RESULT.json'))
 old=historical['rust_tests']['ordinary_names'];assert len(old)==257
 assert not(Counter(old)-Counter(r['ordinary_names']))
 assert Counter(r['default_inventory'])==Counter(binding['default_inventory']) and Counter(r['feature_inventory'])==Counter(binding['feature_inventory'])
 assert Counter(r['ordinary_names'])==Counter(r['default_inventory'])-Counter(r['default_ignored'])
 assert not(Counter(binding['historical_dev07_inventory']['ordinary'])-Counter(r['ordinary_names']))
 assert set(binding['historical_dev07_inventory']['ignored'])<=set(r['isolated_name_executions'])
 assert not(Counter(binding['historical_R1_inventory']['ordinary'])-Counter(r['ordinary_names']))
 assert not(Counter(binding['historical_R2_inventory']['ordinary'])-Counter(r['ordinary_names']))
 assert set(binding['historical_R2_inventory']['isolated_names'])==set(r['isolated_name_executions'])
 assert set(binding['historical_R1_inventory']['isolated_names'])<=set(r['isolated_name_executions'])
 assert set(r['isolated_name_executions'])==set(r['default_ignored'])|set(r['feature_ignored'])
 assert all(count>0 for count in r['isolated_name_executions'].values())
 assert r['legacy_counts']=={'cli':89,'audit':9,'extra':31,'accepted_rust':209,'dev03_variants':66,'dev02_vectors':151,'findings':12,'audit86':86,'utc':106,'directory':49,'path':35}
 assert r['historical_isolated_invocations']==17 and r['old_A_N_rows']==35 and r['old_R2_rows']==14
 rows=json.loads((output/'REQUIREMENTS_RESULTS.json').read_bytes());assert {x['group']for x in rows}==set('ABCDEFGHIJKLMNOPQR')
 from receipts import requirement_rows,inventories
 requirement_rows(rows,binding)
 inventories(output,r)
 assert all(x['actual']=='PASS'and x['actual_exit']==0 and x['evidence']for x in rows)
 for step in r['steps']:assert step['actual_exit']==step['expected_exit']==(101 if step['id']=='feature-release-denial'else 0)
 assert b'dev07-isolated-harness is forbidden in non-debug builds'in(output/'logs/feature-release-denial.stderr.txt').read_bytes()
 assert r['cleanup_complete']is True and r['privacy_blocked']is False
 from inventory import expected
 assert set(binding['artifact_paths'])==set(expected(repo))
 source_rows=json.loads((output/'SOURCE_INPUTS.json').read_bytes());entries={}
 for raw in git('ls-tree','-r','-z',source).split(b'\0'):
  if raw:
   meta,path=raw.split(b'\t');mode,kind,oid=meta.decode().split();entries[path.decode()]={'mode':mode,'type':kind,'git_blob':oid}
 assert len(source_rows)==len(entries)and {row['path']for row in source_rows}==set(entries)
 cache={};oids=sorted({e['git_blob']for e in entries.values()})
 for start in range(0,len(oids),128):
  batch=oids[start:start+128];raw=subprocess.check_output(['git','-C',str(repo),'cat-file','--batch'],input=('\n'.join(batch)+'\n').encode());pos=0
  for expected_oid in batch:
   end=raw.index(b'\n',pos);oid,kind,size=raw[pos:end].decode().split();size=int(size);assert oid==expected_oid and kind=='blob';data=raw[end+1:end+1+size];assert raw[end+1+size:end+2+size]==b'\n';cache[oid]=hashlib.sha256(data).hexdigest();pos=end+2+size
  assert pos==len(raw)
 for row in source_rows:
  e=entries[row['path']];assert all(row[k]==e[k]for k in e)
  assert cache[e['git_blob']]==row['sha256']
 raw=(output/'logs/workspace-tests.stdout.txt').read_bytes()
 assert Counter(name.decode()for name in re.findall(rb'^test (\S+) \.\.\. ok$',raw,re.M))==Counter(r['ordinary_names'])
 old35=json.loads((output/'OLD_35_ROWS.json').read_bytes());old14=json.loads((output/'OLD_14_ROWS.json').read_bytes())
 assert len(old35)==35 and all(row['actual']=='PASS'and not row['missing_bindings']for row in old35)
 assert len(old14)==14 and all(row['actual']=='PASS'and row['executed_bindings']for row in old14)
 assert next(row for row in old14 if row['id']=='A2-01-T06')['executed_bindings']==['legacy:89CLI+9audit+31extra']
 legacy=json.loads((output/'legacy/RESULT.json').read_bytes());assert legacy['status']=='S5_DEV05_R1_ENGINEERING_CHECKS_COMPLETE'
 def old_module(name,path):
  spec=importlib.util.spec_from_file_location(name,path);obj=importlib.util.module_from_spec(spec);spec.loader.exec_module(obj);return obj
 oldbase=repo/'docs/development/DEV-06/evidence'
 startup=json.loads((output/'startup/RESULT.json').read_bytes());secrets=json.loads((output/'secrets/RESULT.json').read_bytes());r2=json.loads((output/'r2/RESULT.json').read_bytes())
 calculated=old_module('retained_matrix',oldbase/'qualification_matrix.py').evaluate(repo/'docs/development/DEV-06/fixtures/requirements.json',r['ordinary_names']+['PRIVACY_GUARD','ALL209_AND_DISCOVERED_TESTS','LEGACY_COUNTS','SOURCE_TREE_VERIFIED'],startup,secrets)
 assert old35==calculated
 assert old14==old_module('retained_r2',oldbase/'r2_acceptance.py').evaluate_r2(r2,r['legacy_counts'])
 verified=subprocess.check_output(['python3',str(repo/'docs/development/DEV-07/qualification/legacy_summary.py'),'--repo',str(repo),'--receipt',str(output/'legacy/RESULT.json')])
 assert json.loads(verified)==r['legacy_counts']

 def nested(record,folder):
  assert record['source_sha']==source and record['source_tree']==tree
  for path,digest in record.get('output_hashes',{}).items():assert hashlib.sha256((folder/path).read_bytes()).hexdigest()==digest
  for step in record.get('steps',[]):
   assert step['actual_exit']==step['expected_exit']
   if'matched'in step:assert step['matched']
  if'clean_regression'in record:nested(record['clean_regression'],folder/'regression')
 nested(legacy,output/'legacy')
 cases=json.loads((repo/'docs/development/DEV-07/fixtures/cases.json').read_bytes());seen=[]
 for name in ('postgres','expired','no_tls'):
  sub=json.loads((output/name/'RESULT.json').read_bytes());cleanup=json.loads((output/name/'CLEANUP.json').read_bytes())
  assert sub['status']=='TARGETED_REAL_POSTGRES_CASES_COMPLETE_NOT_FULL_QUALIFICATION'and sub['source_checkout']==source and sub['source_tree']==tree and sub['tools_image_id']==legacy['clean_regression']['installed_CLI']['image_id']
  assert not sub['uncompleted_cases'] and sub['privacy_blocked']is False
  assert cleanup['status']=='CLEANUP_COMPLETE'and not cleanup['failures']and cleanup['private_host_staging_absent']and cleanup['network_absent']
  assert all(row['actual_exit']==row['expected_exit']==1 for row in cleanup['absence_checks'])
  assert (output/name/'logs/pg-version.stdout.txt').read_bytes().strip()==b'160008'
  assert b'PostgreSQL) 16.8'in(output/name/'logs/server-version.stdout.txt').read_bytes()
  assert b'sha256:e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33'in(output/name/'logs/image.stdout.txt').read_bytes()
  for step in sub['steps']:
   assert step['actual_exit']in step['expected_exits']
   expected=[3]if step['id'].endswith('-reject')or step['id'].endswith('-failed-tx')else[0,1]if step['id'].startswith(('cleanup-container-','cleanup-volume-'))or step['id']=='cleanup-network'else[0]
   assert step['expected_exits']==expected
  for row in sub['cases']:
   assert row['source']==source and row['actual']=='PASS';seen.append(row['id']);spec=next(c for c in cases if c['id']==row['id'])
   if row['id']=='M-rollback':
    signed_rollback=json.loads((output/name/'M-rollback-signed-bindings.json').read_bytes())
    assert signed_rollback['step1_sha256']==hashlib.sha256(rollback_sql(repo)).hexdigest()
    assert all(re.fullmatch('[0-9a-f]{64}',signed_rollback[k])for k in ('authorization_hex','plan_hex','manifest_sha256'))
    assert(output/name/'logs/M-rollback-before-catalog-ledger.stdout.txt').read_bytes()==(output/name/'logs/M-rollback-after-catalog-ledger.stdout.txt').read_bytes()
    assert(output/name/'logs/atomic-rollback-proof.stdout.txt').read_bytes().splitlines()==[b'0',b't']
    assert(output/name/'logs/M-rollback-second-preserved.stdout.txt').read_bytes().strip()==b't'
    pg_error=b''.join((output/name/'logs'/('M-rollback-postgresql-error-log.'+stream+'.txt')).read_bytes()for stream in ('stdout','stderr'))
    assert b'relation \"dev07_fixture_second\" already exists'in pg_error
    assert b'dev07_fixture_second'in(output/name/'logs/M-rollback-before-catalog-ledger.stdout.txt').read_bytes()
   if spec['kind'].startswith('operator_'):
    kind=spec['kind'];id=spec['id'];logs=output/name/'logs'
    if kind in ('operator_pk','operator_fk','operator_unique','operator_check','operator_rollback'):
     suffix='failed-tx'if kind=='operator_rollback'else'reject'
     state={'operator_pk':b'23505','operator_unique':b'23505','operator_fk':b'23503','operator_check':b'23514','operator_rollback':b'23514'}[kind]
     assert state in(logs/(id+'-'+suffix+'.stderr.txt')).read_bytes()
    if kind=='operator_rollback':assert(logs/(id+'-proof.stdout.txt')).read_bytes().strip()==b'0'
    if kind=='operator_namespace':assert(logs/(id+'-two-sessions.stdout.txt')).read_bytes().splitlines()==[b't',b'f']
    if kind=='operator_inventory':assert set((logs/(id+'-catalog.stdout.txt')).read_text().splitlines())=={'schema_migrations','bootstrap_metadata','installation_permit_consumption','config_revision','active_config','process_config_application','config_audit','crypto_key_generation'}
    continue
   stdout=(output/name/'cases'/row['id']/'stdout.txt').read_bytes();trace=(output/name/'cases'/row['id']/'syscalls.txt').read_text()
   if spec['kind'].startswith('cli'):
    assert not stdout
   else:assert b'test result: ok. 1 passed; 0 failed; 0 ignored;'in stdout
   if spec['kind']=='ambient':assert b'DEV07_AMBIENT_CHALLENGE_PRESENT true'in stdout
   if spec['kind'].startswith('cli'):pass
   elif spec['kind']=='s1_native':assert b'S1_REAL_PG16_8_TLS_POSITIVE_CLOSE_WRONG_CA_NAME_CREDENTIAL_VERIFIED'in stdout
   else:assert ('DEV07_CASE_PASS '+row['id']).encode()in stdout
   assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1
   assert not re.search(r'\b(?:bind|listen|accept4?)\(',trace)
   if spec['kind']in ('startup_mismatch','phase0_tamper','cli_mismatch','cli_invalid_config','cli_no_policy'):assert 'run/dev07/secrets'not in trace
 assert Counter(seen)==Counter(c['id']for c in cases)
 s2=json.loads((output/'s2-operator/RESULT.json').read_bytes());assert s2['status']=='S2_ACTUAL_OPERATOR_TEST_COMPLETE_NOT_TLS_ADMISSION'
 assert s2['source']==source and s2['tree']==tree
 assert json.loads((output/'s2-operator/CLEANUP.json').read_bytes())['status']=='CLEANUP_COMPLETE'
 assert b'1 passed; 0 failed; 0 ignored;'in(output/'s2-operator/logs/actual-S2-ignored.stdout.txt').read_bytes()
 assert set(r['output_hashes'])==set(binding['artifact_paths'])-{'RESULT.json'}
 from r1_collect import validate as r1_validate,validate_operator
 assert r1_validate(repo,output/'r1',source,tree)==r['r1_actual_receipt']
 assert validate_operator(repo,output/'r1-operator',source,tree)==r['r1_operator_receipt']
 r1rows=json.loads((output/'R1_REQUIREMENTS_RESULTS.json').read_bytes());assert len(r1rows)==len({row['id']for row in r1rows})==len(binding['r1_requirements'])
 assert {row['id']for row in r1rows}==set(binding['r1_requirements'])
 for row in r1rows:assert row==dict(id=row['id'],source=source,tree=tree,actual='PASS',actual_exit=0,definition=binding['r1_requirements'][row['id']])
 assert b'R1_ACTUAL_PACKAGE_TAMPER_SELFCHECK_PASS'in(output/'logs/r1-selfcheck.stdout.txt').read_bytes()
 from r2_collect import validate as r2_validate
 r2receipt=r2_validate(repo,output/'sql-admission-r2',source,tree);assert r2receipt==r['r2_admission_receipt']
 assert dict(Counter(r['isolated_name_executions'])-Counter(r2receipt['isolated_name_executions']))==binding['historical_R1_inventory']['isolated_name_executions']
 assert dict(Counter(r['isolated_name_executions'])-Counter(r2receipt['column_budget_name_executions']))==binding['historical_R2_inventory']['isolated_name_executions']
 rows2=json.loads((output/'R2_ADMISSION_REQUIREMENTS_RESULTS.json').read_bytes());assert len(rows2)==len({row['id']for row in rows2})==len(binding['r2_admission_requirements'])
 assert {row['id']for row in rows2}==set(binding['r2_admission_requirements'])
 for row in rows2:assert row==dict(id=row['id'],source=source,tree=tree,actual='PASS',actual_exit=0,definition=binding['r2_admission_requirements'][row['id']])
 rowscb=json.loads((output/'COLUMN_BUDGET_REQUIREMENTS_RESULTS.json').read_bytes());assert len(rowscb)==len({row['id']for row in rowscb})==2 and {row['id']for row in rowscb}==set(binding['column_budget_requirements'])
 for row in rowscb:assert row==dict(id=row['id'],source=source,tree=tree,actual='PASS',actual_exit=0,definition=binding['column_budget_requirements'][row['id']])
 assert b'R2_ACTUAL_PACKAGE_TAMPER_SELFCHECK_PASS'in(output/'logs/r2-admission-selfcheck.stdout.txt').read_bytes()
 from receipts import artifact_hashes
 artifact_hashes(output,r['output_hashes'])
 return r
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for name in ('repo','output','binding','stage'):p.add_argument('--'+name,type=Path,required=True)
 a=p.parse_args();binding=json.loads(a.binding.read_bytes());r=validate(a.repo,a.output,binding);guard=Guard()
 assert not a.stage.exists();a.stage.mkdir(parents=True)
 for path in binding['artifact_paths']:
  file=a.output/path;assert file.is_file()and not file.is_symlink();data=file.read_bytes();guard.persist(a.stage/'evidence'/path,data)
 guard.persist(a.stage/'REVIEW_MANIFEST.json',(json.dumps({'status':'DEV07_ACTUAL_RESULTS_VERIFIED_AUDITOR_VERDICT_PENDING','source':binding['source'],'tree':binding['tree'],'artifacts':len(binding['artifact_paths']),'ready':False},indent=2)+'\n').encode())
 print('DEV07_ACTUAL_RESULTS_VERIFIED_AUDITOR_VERDICT_PENDING')
