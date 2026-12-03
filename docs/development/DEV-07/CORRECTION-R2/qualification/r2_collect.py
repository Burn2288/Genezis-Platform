"""Read-only actual signed admission/physical identity validation; never audit authority."""
import argparse,hashlib,json,re,shutil,subprocess,tempfile
from collections import Counter
from pathlib import Path
from r2_inventory import R2,cases,stages,paths,CB_IDS,source_order

def validate(repo,output,source,tree,subset=None):
 assert subprocess.check_output(['git','-C',str(repo),'rev-parse',source+'^{tree}']).decode().strip()==tree
 for path in ((R2/'fixtures/r2_cases.json').as_posix(),'migrations/phase0.sql'):
  assert(Path(repo)/path).read_bytes()==subprocess.check_output(['git','-C',str(repo),'show',source+':'+path])
 for file in output.rglob('*'):assert not file.is_symlink()
 r=json.loads((output/'RESULT.json').read_bytes());assert r['status']=='R2_TARGETED_ACTUAL_ACCEPTANCE_COMPLETE_NOT_QUALIFICATION'and r['source']==source and r['tree']==tree and r['ready']is False and r['qualification']is False and not r['uncompleted']
 assert r['targeted_subset']==subset
 specs={c['id']:c for c in cases(repo,subset)};ids=[row['id']for row in r['cases']];assert len(ids)==len(set(ids))==len(specs)and set(ids)==set(specs)
 public=json.loads((output/'SIGNED_PUBLIC_BINDINGS.json').read_bytes());assert set(public['cases'])==set(specs);assert public['phase0_sha256']==hashlib.sha256((Path(repo)/'migrations/phase0.sql').read_bytes()).hexdigest()
 counts=Counter();column_counts=Counter()
 for row in r['cases']:
  id=row['id'];c=specs[id];folder=output/'cases'/id;logs=output/'logs';signed=public['cases'][id];checksum=hashlib.sha256(c['sql'].encode()).hexdigest()
  assert row['source']==source and row['tree']==tree and row['actual']=='PASS'and row['accept']==c['accept']and row['same_database']and row['signed_sql_sha256']==checksum and row['stages']==stages(c)
  assert signed['sql_sha256']==checksum and signed['sql']==c['sql']and signed['table']==c['table']and signed['column']==c['column'];assert signed['table_bytes']==len(c['table'].encode())and signed['column_bytes']==len(c['column'].encode())
  assert(logs/(id+'-blank-ledger.stdout.txt')).read_bytes().strip()==b'0';assert(logs/(id+'-identity-before.stdout.txt')).read_bytes()==(logs/(id+'-identity-after.stdout.txt')).read_bytes()
  if c['accept']:
   proof=(logs/(id+'-actual-commit.stdout.txt')).read_text().splitlines();assert proof[0]=='1|'+checksum+'|'+public['release_id']+'|APPLIED|t';assert proof[1]==c['table']+'|'+str(len(c['table'].encode()));assert c['column']+'|'+str(len(c['column'].encode()))in proof[2:]
   if id in CB_IDS:
    assert proof[2:]==[name+'|'+str(len(name.encode()))for name in c['columns']]
    columns=(logs/(id+'-all-columns.stdout.txt')).read_text().splitlines();assert len(columns)==256 and columns==[str(i+1)+'|'+name+'|integer|f'for i,name in enumerate(c['columns'])]
   assert(logs/(id+'-before-startup.stdout.txt')).read_bytes()==(logs/(id+'-after-startup.stdout.txt')).read_bytes();assert row['startup_readonly']and row['refusal_unchanged']is False
  else:
   assert(logs/(id+'-before-readonly.stdout.txt')).read_bytes()==(logs/(id+'-after-admission.stdout.txt')).read_bytes()==(logs/(id+'-after-readonly.stdout.txt')).read_bytes();assert row['refusal_unchanged']and row['startup_readonly']is False
   if id in CB_IDS:assert(logs/(id+'-explicit-absence.stdout.txt')).read_text().splitlines()==['t','0']
  for stage in stages(c):
   stdout=(folder/(stage+'.stdout.txt')).read_bytes();trace=(folder/(stage+'.syscalls.txt')).read_text()
   assert b'1 passed; 0 failed; 0 ignored;'in stdout and re.findall(rb'^test (\S+) \.\.\.',stdout,re.M)==[b'dev07_r1_composition'];counts['dev07_r1_composition']+=1
   if id in CB_IDS:column_counts['dev07_r1_composition']+=1
   assert ('R1_STAGE_PASS '+stage).encode()in stdout;assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1 and not re.search(r'\b(?:bind|listen|accept4?)\(',trace)
   if stage=='baseline':assert b'runtime_privileges=WithinObservedProfile issues=none'in stdout
   elif stage=='r2-admission':assert ('R2_ADMISSION outcome='+c['expected']+' release_verified=true').encode()in stdout and ('R2_ADMISSION_CASE_PASS '+id).encode()in stdout
   else:assert b'blocker=DatabaseAuthorityUnavailable progress=PrerequisitesVerified'in stdout and b'ready=false snapshot_published=false'in stdout and ('R1_CASE_PASS '+id).encode()in stdout
 for step in r['steps']:
  expected=[0,1]if step['id'].startswith(('cleanup-volume-','cleanup-container-'))or step['id']=='cleanup-network'else[0];assert step['expected_exits']==expected and step['actual_exit']in expected
 cleanup=json.loads((output/'CLEANUP.json').read_bytes());assert cleanup['status']=='CLEANUP_COMPLETE'and not cleanup['failures']and cleanup['private_host_staging_absent']and cleanup['network_absent'];assert all(x['actual_exit']==x['expected_exit']==1 for x in cleanup['absence_checks'])
 assert(output/'logs/pg-version.stdout.txt').read_bytes().strip()==b'160008';assert b'PostgreSQL) 16.8'in(output/'logs/server-version.stdout.txt').read_bytes();assert b'e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33'in(output/'logs/image.stdout.txt').read_bytes()
 assert {p.relative_to(output).as_posix()for p in output.rglob('*')if p.is_file()}==set(paths(repo,subset))
 order=source_order(repo,source)
 return {'source_order':order,'status':'R2_ACTUAL_SIGNED_ADMISSION_FACTS_VERIFIED','source':source,'tree':tree,'rows':len(ids),'isolated_name_executions':dict(counts),'column_budget_name_executions':dict(column_counts)}

def selfcheck(repo,output,source,tree,subset=None):
 validate(repo,output,source,tree,subset);checks=[]
 with tempfile.TemporaryDirectory(prefix='r2-private-tamper-')as tmp:
  copy=Path(tmp)/'out';shutil.copytree(output,copy)
  def reject(name,mutate):
   restore=mutate()
   try:
    try:validate(repo,copy,source,tree,subset)
    except (AssertionError,FileNotFoundError):checks.append(name)
    else:raise RuntimeError('TAMPER_ACCEPTED:'+name)
   finally:restore()
  def edit(path,fn):
   file=copy/path;raw=file.read_bytes();file.write_bytes(fn(raw));return lambda:file.write_bytes(raw)
  def rowchange(field,value):
   def mutate(raw):
    r=json.loads(raw);r['cases'][0][field]=value;return json.dumps(r).encode()
   return lambda:edit('RESULT.json',mutate)
  for field,value in [('source','0'*40),('tree','1'*40),('actual','FAIL'),('same_database',False),('accept',False),('signed_sql_sha256','0'*64)]:reject('wrong-'+field,rowchange(field,value))
  def duplicate(raw):
   r=json.loads(raw);r['cases'].append(r['cases'][0]);return json.dumps(r).encode()
  reject('duplicate-id',lambda:edit('RESULT.json',duplicate))
  def missing_case(raw):
   r=json.loads(raw);r['cases'].pop();return json.dumps(r).encode()
  reject('missing-id',lambda:edit('RESULT.json',missing_case))
  if subset is not None:
   try:validate(repo,copy,source,tree)
   except AssertionError:checks.append('targeted-not-full')
   else:raise RuntimeError('TARGETED_ACCEPTED_AS_FULL')
  for invalid in [list(CB_IDS[:1]),list(CB_IDS)+[CB_IDS[0]],['R2-table63','R2-table64']]:
   try:cases(repo,invalid)
   except AssertionError:pass
   else:raise RuntimeError('INVALID_SUBSET_ACCEPTED')
  checks.append('invalid-subsets')
  positive=next(c['id']for c in cases(repo,subset)if c['accept']);negative=next(c['id']for c in cases(repo,subset)if not c['accept'])
  reject('raw-failed',lambda:edit('cases/'+positive+'/r2-admission.stdout.txt',lambda raw:raw.replace(b'1 passed; 0 failed;',b'0 passed; 1 failed;')))
  reject('wrong-startup-id',lambda:edit('cases/'+positive+'/startup.stdout.txt',lambda raw:raw.replace(('R1_CASE_PASS '+positive).encode(),b'R1_CASE_PASS wrong-id')))
  reject('truncated-name-proof',lambda:edit('logs/'+positive+'-actual-commit.stdout.txt',lambda raw:raw.replace(b'|63',b'|62')if b'|63'in raw else raw+b'forged-name|62\n'))
  if 'R2-columns256'in {c['id']for c in cases(repo,subset)}:
   reject('column-count',lambda:edit('logs/R2-columns256-all-columns.stdout.txt',lambda raw:b'\n'.join(raw.splitlines()[:-1])+b'\n'))
   reject('column-truncation',lambda:edit('logs/R2-columns256-all-columns.stdout.txt',lambda raw:raw.replace(b'c255',b'c25')))
   reject('column-type',lambda:edit('logs/R2-columns256-all-columns.stdout.txt',lambda raw:raw.replace(b'integer',b'bigint',1)))
   reject('refusal-absence',lambda:edit('logs/R2-columns257-explicit-absence.stdout.txt',lambda raw:b'f\n1\n'))
  reject('refusal-write',lambda:edit('logs/'+negative+'-after-admission.stdout.txt',lambda raw:raw+b'mutated\n'))
  reject('startup-write',lambda:edit('logs/'+positive+'-after-startup.stdout.txt',lambda raw:raw+b'mutated\n'))
  def missing():
   file=copy/'logs/pg-version.stdout.txt';raw=file.read_bytes();file.unlink();return lambda:file.write_bytes(raw)
  reject('missing-version',missing)
  def extra():
   file=copy/'unlisted';file.write_text('unlisted');return lambda:file.unlink()
  reject('extra-output',extra)
 return {'status':'R2_ACTUAL_PACKAGE_TAMPER_SELFCHECK_PASS','rejected':checks,'product_tests_reexecuted':False}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','source','tree'):p.add_argument('--'+n,required=True)
 p.add_argument('--cases',nargs='+');p.add_argument('--selfcheck',action='store_true');a=p.parse_args();print(json.dumps(selfcheck(Path(a.repo),Path(a.output),a.source,a.tree,a.cases)if a.selfcheck else validate(Path(a.repo),Path(a.output),a.source,a.tree,a.cases),sort_keys=True))
