"""Independent read-only actual-fact checks for corrected R1; never audit authority."""
import argparse,hashlib,json,re,shutil,subprocess,sys,tempfile
from collections import Counter
from pathlib import Path
from r1_inventory import cases,stages,populated,definitions,paths,signed_step1_sql,operator_names,operator_paths

def validate(repo,output,source,tree,complete=True):
 assert subprocess.check_output(['git','-C',str(repo),'rev-parse',source+'^{tree}']).decode().strip()==tree
 for path in ('docs/development/DEV-07/CORRECTION-R1/fixtures/r1_cases.json','docs/development/DEV-07/fixtures/release.py','migrations/phase0.sql'):
  assert(Path(repo)/path).read_bytes()==subprocess.check_output(['git','-C',str(repo),'show',source+':'+path]),'R1_CHECKER_INPUT_SOURCE_MISMATCH'
 assert not output.is_symlink()
 for file in output.rglob('*'):
  assert not file.is_symlink(),'SYMLINK_OUTPUT'
 result=json.loads((output/'RESULT.json').read_bytes());assert result['status']=='R1_TARGETED_ACTUAL_ACCEPTANCE_COMPLETE_NOT_QUALIFICATION'and result['source']==source and result['tree']==tree and result['ready']is False and result['qualification']is False
 all_cases=cases(repo);specs={c['id']:c for c in all_cases};rows=result['cases'];ids=[r['id']for r in rows];assert len(ids)==len(set(ids));assert (set(ids)==set(specs)if complete else set(ids)<=set(specs))
 assert result['uncompleted']==[]
 bindings=json.loads((output/'SIGNED_PUBLIC_BINDINGS.json').read_bytes());assert bindings['step1_sha256']==hashlib.sha256(signed_step1_sql(repo)).hexdigest();assert bindings['phase0_sha256']==hashlib.sha256((Path(repo)/'migrations/phase0.sql').read_bytes()).hexdigest()
 cleanup=json.loads((output/'CLEANUP.json').read_bytes());assert cleanup['status']=='CLEANUP_COMPLETE'and not cleanup['failures']and cleanup['private_host_staging_absent']and cleanup['network_absent'];assert all(x['actual_exit']==x['expected_exit']==1 for x in cleanup['absence_checks'])
 for step in result['steps']:
  expected=[0,1]if step['id'].startswith(('cleanup-volume-','cleanup-container-'))or step['id']=='cleanup-network'else[0]
  assert step['expected_exits']==expected and step['actual_exit']in expected
 assert(output/'logs/pg-version.stdout.txt').read_bytes().strip()==b'160008';assert b'PostgreSQL) 16.8'in(output/'logs/server-version.stdout.txt').read_bytes();assert b'e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33'in(output/'logs/image.stdout.txt').read_bytes()
 counts=Counter()
 for row in rows:
  id=row['id'];spec=specs[id];kind=spec['kind'];logs=output/'logs';folder=output/'cases'/id
  assert row['actual']=='PASS'and row['source']==source and row['tree']==tree and row['kind']==kind and row['requirement']==spec['requirement']and row['stages']==stages(spec)and row['same_database']and row['read_only_facts_unchanged']and row['actual_executor_commit']==populated(spec)
  assert(logs/(id+'-identity-before.stdout.txt')).read_bytes()==(logs/(id+'-identity-after.stdout.txt')).read_bytes()
  assert(logs/(id+'-before-readonly.stdout.txt')).read_bytes()==(logs/(id+'-after-readonly.stdout.txt')).read_bytes()
  facts=(logs/(id+'-before-readonly.stdout.txt')).read_text()
  if kind=='normal':assert 'dev07_fixture_first|id|bigint|t'in facts and 'dev07_fixture_first_pkey|PRIMARY KEY (id)'in facts
  if kind in ('unknown','unknown-nonempty'):assert 'r1_unknown'in facts
  if kind=='missing':assert 'dev07_fixture_first'not in facts
  if kind=='type':assert 'dev07_fixture_first|id|text|t'in facts
  if kind=='primary-key':assert 'dev07_fixture_first_pkey'not in facts
  if kind=='missing-column':assert 'dev07_fixture_first|id|'not in facts
  if kind=='future':assert 'dev07_fixture_second'in facts
  if kind=='checksum':assert 'b'*64 in facts
  if kind=='sequence':assert '"version":2'in facts
  if kind=='deployment':assert 'wrong-deployment'in facts
  if kind=='phase0-checksum':assert 'c'*64 in facts
  if populated(spec):
   assert(logs/(id+'-blank-ledger.stdout.txt')).read_bytes().strip()==b'0'
   assert(logs/(id+'-actual-commit.stdout.txt')).read_text().splitlines()==['9','1|'+bindings['step1_sha256']+'|'+bindings['release_id']+'|APPLIED|t']
  for stage in stages(spec):
   stdout=(folder/(stage+'.stdout.txt')).read_bytes();trace=(folder/(stage+'.syscalls.txt')).read_text()
   assert b'test result: ok. 1 passed; 0 failed; 0 ignored;'in stdout
   assert re.findall(rb'^test (\S+) \.\.\.',stdout,re.M)==[b'dev07_r1_composition'];counts['dev07_r1_composition']+=1
   assert ('R1_STAGE_PASS '+stage).encode()in stdout
   assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1 and not re.search(r'\b(?:bind|listen|accept4?)\(',trace)
   if stage=='baseline':assert b'runtime_privileges=WithinObservedProfile issues=none'in stdout
   elif stage=='migration':assert b'R1_REAL_SIGNED_INSTALLED_VERIFICATION true'in stdout and b'R1_REAL_EXECUTOR_COMMITTED version=1 state=Applied compatible=true'in stdout
   elif stage=='cancel':assert b'R1_ACTUAL_CANCELLATION'in stdout
   else:
    expected='DatabaseAuthorityUnavailable'if stage=='after-release'else spec['expected_blocker'];progress='PrerequisitesVerified'if expected=='DatabaseAuthorityUnavailable'else'Connected'
    assert ('blocker='+expected+' progress='+progress).encode()in stdout and b'ready=false snapshot_published=false'in stdout
    assert ('R1_CASE_PASS '+id).encode()in stdout
    if kind=='deadline':
     ms=int(re.search(rb'elapsed_ms=(\d+)',stdout)[1]);assert 29000<=ms<34000
  if kind in ('live-lock','cancel','deadline'):
   held=json.loads((folder/'holder-observed.json').read_bytes());released=json.loads((folder/'backend-and-fence-released.json').read_bytes());assert held[-1]['stdout'].strip()=='t'and released[-1]['stdout'].splitlines()==['0','0']
   assert json.loads((folder/'cleanup-order.json').read_bytes())['backend_absence_observed']is True
   assert released[-1]['elapsed_seconds']<10
   if kind!='live-lock':assert json.loads((folder/'scope-fence-and-block-observed.json').read_bytes())[-1]['stdout'].strip()=='t'
 if complete:
  expected=set(paths(repo));actual={p.relative_to(output).as_posix()for p in output.rglob('*')if p.is_file()};assert actual==expected,'R1_MISSING_OR_EXTRA_OUTPUT'
 return {'rows':len(rows),'isolated_name_executions':dict(counts),'source':source,'tree':tree,'status':'R1_ACTUAL_FACTS_VERIFIED_NOT_AUDIT'}

def validate_operator(repo,output,source,tree):
 assert subprocess.check_output(['git','-C',str(repo),'rev-parse',source+'^{tree}']).decode().strip()==tree
 path='crates/runtime/src/postgres/inspection_tests.rs';assert(Path(repo)/path).read_bytes()==subprocess.check_output(['git','-C',str(repo),'show',source+':'+path])
 r=json.loads((output/'RESULT.json').read_bytes());assert r['status']=='R1_S2_ACTUAL_OPERATOR_TESTS_COMPLETE_NOT_TLS_ADMISSION'and r['source']==source and r['tree']==tree and r['operator_names']==operator_names()and r['ready']is False
 c=json.loads((output/'CLEANUP.json').read_bytes());assert c['status']=='CLEANUP_COMPLETE'and not c['failures']and c['private_host_staging_absent']and c['network_absent'];assert all(x['actual_exit']==x['expected_exit']==1 for x in c['absence_checks'])
 assert(output/'logs/pg-version.stdout.txt').read_bytes().strip()==b'160008'
 counts={}
 for label,name in operator_names().items():
  raw=(output/'logs'/(label+'.stdout.txt')).read_bytes();assert b'1 passed; 0 failed; 0 ignored;'in raw and re.findall(rb'^test (\S+) \.\.\.',raw,re.M)==[name.encode()];counts[name]=1
 for step in r['steps']:
  expected=[0,1]if step['id'].startswith(('cleanup-volume-','cleanup-container-'))or step['id']=='cleanup-network'else[0]
  assert step['expected_exits']==expected and step['actual_exit']in expected
 assert b'PostgreSQL) 16.8'in(output/'logs/server-version.stdout.txt').read_bytes()
 assert b'e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33'in(output/'logs/image.stdout.txt').read_bytes()
 assert {p.relative_to(output).as_posix()for p in output.rglob('*')if p.is_file()}==set(operator_paths())
 return {'source':source,'tree':tree,'isolated_name_executions':counts,'status':'R1_S2_OPERATOR_ACTUAL_FACTS_VERIFIED'}

def selfcheck(repo,output,source,tree):
 validate(repo,output,source,tree)
 checks=[]
 with tempfile.TemporaryDirectory(prefix='r1-private-tamper-')as tmp:
  copy=Path(tmp)/'actual';shutil.copytree(output,copy)
  def reject(name,mutation):
   restore=mutation()
   try:
    try:validate(repo,copy,source,tree)
    except (AssertionError,FileNotFoundError):checks.append(name)
    else:raise RuntimeError('TAMPER_ACCEPTED:'+name)
   finally:restore()
  def edit(path,change):
   file=copy/path;raw=file.read_bytes();file.write_bytes(change(raw));return lambda:file.write_bytes(raw)
  def row_change(field,value):
   def mutate(raw):
    r=json.loads(raw);r['cases'][0][field]=value;return json.dumps(r).encode()
   return lambda:edit('RESULT.json',mutate)
  for field,value in [('source','0'*40),('tree','1'*40),('actual','FAIL'),('same_database',False),('read_only_facts_unchanged',False),('stages',[])]:reject('wrong-'+field,row_change(field,value))
  def duplicate(raw):
   r=json.loads(raw);r['cases'].append(r['cases'][0]);return json.dumps(r).encode()
  reject('duplicate-id',lambda:edit('RESULT.json',duplicate))
  first=cases(repo)[0]['id']
  reject('raw-failed',lambda:edit('cases/'+first+'/startup.stdout.txt',lambda raw:raw.replace(b'1 passed; 0 failed;',b'0 passed; 1 failed;')))
  reject('wrong-commit-checksum',lambda:edit('logs/'+first+'-actual-commit.stdout.txt',lambda raw:raw.replace(raw.splitlines()[1].split(b'|')[1],b'0'*64)))
  reject('startup-write',lambda:edit('logs/'+first+'-after-readonly.stdout.txt',lambda raw:raw+b'changed\n'))
  def missing():
   file=copy/'logs/pg-version.stdout.txt';raw=file.read_bytes();file.unlink();return lambda:file.write_bytes(raw)
  reject('missing-log',missing)
  def extra():
   file=copy/'unlisted.txt';file.write_text('unlisted');return lambda:file.unlink()
  reject('extra-output',extra)
  def symlink():
   file=copy/'logs/pg-version.stdout.txt';raw=file.read_bytes();file.unlink();file.symlink_to(output/'logs/pg-version.stdout.txt')
   def restore():file.unlink();file.write_bytes(raw)
   return restore
  reject('symlink-output',symlink)
 return {'status':'R1_ACTUAL_PACKAGE_TAMPER_SELFCHECK_PASS','rejected':checks,'product_tests_reexecuted':False}

if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','source','tree'):p.add_argument('--'+n,required=True)
 p.add_argument('--selfcheck',action='store_true');p.add_argument('--partial',action='store_true');a=p.parse_args();print(json.dumps(selfcheck(Path(a.repo),Path(a.output),a.source,a.tree)if a.selfcheck else validate(Path(a.repo),Path(a.output),a.source,a.tree,not a.partial),sort_keys=True))
