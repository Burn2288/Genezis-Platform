"""Independent raw test receipts; producer counters are never execution proof."""
import hashlib,re,subprocess
from collections import Counter

def single_test(data):
 assert re.search(rb'^test result: ok\. 1 passed; 0 failed; 0 ignored;',data,re.M),'RAW_TEST_NOT_PASS'
 names=re.findall(rb'^test (\S+) \.\.\.',data,re.M)
 assert len(names)==1,'RAW_TEST_NAME_COUNT'
 return names[0].decode()
def isolated_counts(output):
 files=[output/'secrets/resolver.stdout.txt',output/'secrets/ttl.stdout.txt']
 for folder in ('startup','r2'):
  files+=sorted((output/folder/'cases').glob('*/stdout.txt'))
 for folder in ('postgres','expired','no_tls'):
  files+=sorted((output/folder/'cases').glob('*/stdout.txt'))
 files+=[output/'s2-operator/logs/actual-S2-ignored.stdout.txt']
 files+=sorted((output/'r1/cases').glob('*/*.stdout.txt'))
 files+=sorted((output/'sql-admission-r2/cases').glob('*/*.stdout.txt'))
 files+=[output/'r1-operator/logs'/name for name in ('r1-s2-catalog.stdout.txt','r1-s2-declared.stdout.txt')if(output/'r1-operator/logs'/name).is_file()]
 counts=Counter()
 for path in files:
  data=path.read_bytes()
  if not data:continue # actual Core CLI has no test harness output
  counts[single_test(data)]+=1
 return dict(counts)
def requirement_rows(rows,binding):
 ids=[row['id']for row in rows]
 assert len(ids)==len(set(ids))==len(binding['requirements']),'DUPLICATE_OR_MISSING_REQUIREMENT'
 assert set(ids)==set(binding['requirements'])
 for row in rows:
  spec=binding['requirements'][row['id']]
  assert row['source']==binding['source']and row['tree']==binding['tree'],'WRONG_ROW_SOURCE'
  assert row['actual']=='PASS'and row['actual_exit']==0,'FORGED_PASS'
  assert row['group']==spec['group']and row['evidence']==spec['evidence']and row['expected']==spec['expected']and row['normative_source']==spec['norm'],'WRONG_ROW_BINDING'
def inventories(output,result):
 for name in ('default-inventory','feature-inventory','default-ignored','feature-ignored'):
  names=re.findall(rb'^(\S+): test$',(output/'logs'/(name+'.stdout.txt')).read_bytes(),re.M)
  assert Counter(n.decode()for n in names)==Counter(result[name.replace('-','_')]),'WRONG_RAW_INVENTORY'
 actual=isolated_counts(output)
 assert actual==result['isolated_name_executions'],'WRONG_RAW_EXECUTION_COUNT'
 return actual

def program_hashes(repo):
 paths=subprocess.check_output(['git','-C',str(repo),'ls-files','-z','--','docs/development/DEV-07/qualification','docs/development/DEV-07/fixtures','crates/runtime/tests/dev07_postgres_real.rs','crates/runtime/tests/dev07_r1_composition.rs','docs/development/DEV-07/CORRECTION-R1/qualification','docs/development/DEV-07/CORRECTION-R1/fixtures','docs/development/DEV-07/CORRECTION-R1/stream-5/HISTORICAL_ACCEPTED_INVENTORY.json','docs/development/DEV-07/CORRECTION-R2/qualification','docs/development/DEV-07/CORRECTION-R2/fixtures','docs/development/DEV-07/CORRECTION-R2/stream-5/HISTORICAL_R1_ACCEPTED_INVENTORY.json','docs/development/DEV-07/CORRECTION-R2/COLUMN-BUDGET/stream-5/HISTORICAL_R2_ACCEPTED_INVENTORY.json']).decode().split('\0')
 return {path:hashlib.sha256((repo/path).read_bytes()).hexdigest()for path in paths if path}
def artifact_hashes(output,hashes):
 for path,digest in hashes.items():
  from pathlib import Path
  assert not Path(path).is_absolute()and '..'not in Path(path).parts
  assert hashlib.sha256((output/path).read_bytes()).hexdigest()==digest,'CHANGED_ARTIFACT'
