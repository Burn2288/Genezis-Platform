"""Independent read-only actual-fact checks for corrected R1; never audit authority."""
import argparse,hashlib,json,re,sys
from collections import Counter
from pathlib import Path
from r1_inventory import cases,stages,populated,definitions,paths

def validate(repo,output,source,tree,complete=True):
 result=json.loads((output/'RESULT.json').read_bytes());assert result['status']=='R1_TARGETED_ACTUAL_ACCEPTANCE_COMPLETE_NOT_QUALIFICATION'and result['source']==source and result['tree']==tree and result['ready']is False and result['qualification']is False
 all_cases=cases(repo);specs={c['id']:c for c in all_cases};rows=result['cases'];ids=[r['id']for r in rows];assert len(ids)==len(set(ids));assert (set(ids)==set(specs)if complete else set(ids)<=set(specs))
 assert result['uncompleted']==[]
 bindings=json.loads((output/'SIGNED_PUBLIC_BINDINGS.json').read_bytes());assert bindings['phase0_sha256']==hashlib.sha256((Path(repo)/'migrations/phase0.sql').read_bytes()).hexdigest()
 cleanup=json.loads((output/'CLEANUP.json').read_bytes());assert cleanup['status']=='CLEANUP_COMPLETE'and not cleanup['failures']and cleanup['private_host_staging_absent']and cleanup['network_absent'];assert all(x['actual_exit']==x['expected_exit']==1 for x in cleanup['absence_checks'])
 for step in result['steps']:
  expected=[0,1]if step['id'].startswith(('cleanup-volume-','cleanup-container-'))or step['id']=='cleanup-network'else[0]
  assert step['expected_exits']==expected and step['actual_exit']in expected
 assert(output/'logs/pg-version.stdout.txt').read_bytes().strip()==b'160008';assert b'PostgreSQL) 16.8'in(output/'logs/server-version.stdout.txt').read_bytes();assert b'e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33'in(output/'logs/image.stdout.txt').read_bytes()
 counts=Counter()
 for row in rows:
  id=row['id'];spec=specs[id];kind=spec['kind'];logs=output/'logs';folder=output/'cases'/id
  assert row['actual']=='PASS'and row['source']==source and row['tree']==tree and row['kind']==kind and row['stages']==stages(spec)and row['same_database']and row['read_only_facts_unchanged']and row['actual_executor_commit']==populated(spec)
  assert(logs/(id+'-identity-before.stdout.txt')).read_bytes()==(logs/(id+'-identity-after.stdout.txt')).read_bytes()
  assert(logs/(id+'-before-readonly.stdout.txt')).read_bytes()==(logs/(id+'-after-readonly.stdout.txt')).read_bytes()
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
   if kind!='live-lock':assert json.loads((folder/'scope-fence-and-block-observed.json').read_bytes())[-1]['stdout'].strip()=='t'
 if complete:
  expected=set(paths(repo));actual={p.relative_to(output).as_posix()for p in output.rglob('*')if p.is_file()};assert actual==expected,'R1_MISSING_OR_EXTRA_OUTPUT'
 return {'rows':len(rows),'isolated_name_executions':dict(counts),'source':source,'tree':tree,'status':'R1_ACTUAL_FACTS_VERIFIED_NOT_AUDIT'}

if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','source','tree'):p.add_argument('--'+n,required=True)
 p.add_argument('--partial',action='store_true');a=p.parse_args();print(json.dumps(validate(Path(a.repo),Path(a.output),a.source,a.tree,not a.partial),sort_keys=True))
