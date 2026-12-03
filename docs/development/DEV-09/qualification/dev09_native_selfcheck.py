"""Read-only copied native-package semantic tamper probes; no native/PG reexecution."""
import sys;sys.dont_write_bytecode=True
import argparse,json,shutil,tempfile
from pathlib import Path
from dev09_native_facts import validate
NAMES=('native-wrong-source','native-wrong-tree','native-missing-case','native-duplicate-case','native-forged-facts','native-handler-counter','native-selected-child','native-schema-digest','native-output-shape','native-payload-corruption','native-partial-audit','native-contract-version','native-replay-timestamp','native-commit-knowledge','native-backend-left','native-extra-output','native-pg-version','native-cleanup','native-forged-expected-exit')

def check_receipt(receipt):
 assert receipt['status']=='DEV09_NATIVE_TAMPER_CONTROLS_PASSED'and receipt['product_tests_reexecuted']is False
 assert type(receipt['rejected'])is list and len(receipt['rejected'])==len(NAMES)and set(receipt['rejected'])==set(NAMES)

def selfcheck(repo,output,binding):
 validate(repo,output,binding);rejected=[]
 with tempfile.TemporaryDirectory(prefix='dev09-native-tamper-')as tmp:
  copy=Path(tmp)/'native';shutil.copytree(output,copy)
  def edit(path,fn):
   p=copy/path;raw=p.read_bytes();p.write_bytes(fn(raw));return lambda:p.write_bytes(raw)
  def js(path,fn):
   def changed(raw):
    v=json.loads(raw);fn(v);return(json.dumps(v)+'\n').encode()
   return lambda:edit(path,changed)
  def obs(id,fn):
   import re
   def changed(raw):
    matches=list(re.finditer(rb'DEV09_OBSERVATIONS (.+)$',raw,re.M));assert len(matches)==1;m=matches[0];v=json.loads(m[1]);fn(v)
    return raw[:m.start(1)]+json.dumps(v).encode()+raw[m.end(1):]
   return lambda:edit('cases/'+id+'/stdout.txt',changed)
  def reject(name,mutate):
   restore=mutate()
   try:
    try:validate(repo,copy,binding)
    except (AssertionError,KeyError,ValueError,FileNotFoundError,IndexError,TypeError):rejected.append(name)
    else:raise RuntimeError('TAMPER_ACCEPTED:'+name)
   finally:restore()
  for key in ('source','tree'):reject('native-wrong-'+key,js('RESULT.json',lambda v,k=key:v.update({k:'0'*40})))
  reject('native-missing-case',js('RESULT.json',lambda v:v['cases'].pop()))
  reject('native-duplicate-case',js('RESULT.json',lambda v:v['cases'].append(v['cases'][0])))
  reject('native-forged-facts',js('cases/G-selected-echo/FACTS.json',lambda v:v.update(native_executions=99)))
  reject('native-handler-counter',obs('K-denied',lambda v:v['observations'][0].update(handler_calls=1)))
  reject('native-selected-child',obs('G-selected-echo',lambda v:v['observations'][0]['selected'].update(child='dev09.fixture.extension.v1')))
  reject('native-schema-digest',obs('H-selected-result',lambda v:v['observations'][0]['selected'].update(result_sha256='0'*64)))
  reject('native-output-shape',obs('G-selected-echo',lambda v:v['observations'][0]['wire']['result'].update(extra='unlisted')))
  reject('native-payload-corruption',js('cases/N-commit/after.json',lambda v:v['tables']['record'][0].update(payload_sha256='0'*64)))
  reject('native-partial-audit',js('cases/N-commit/after.json',lambda v:v['tables']['audit_event'].pop()))
  reject('native-contract-version',js('cases/N-commit/after.json',lambda v:v['tables']['idempotency_record'][0].update(contract_version=2)))
  def extend_replay(v):
   from datetime import datetime,timedelta
   row=v['tables']['idempotency_record'][0]
   for field in ('created_at','updated_at','expires_at'):row[field]=(datetime.fromisoformat(row[field])+timedelta(hours=1)).isoformat()
  reject('native-replay-timestamp',js('cases/N-replay/after.json',extend_replay))
  reject('native-commit-knowledge',obs('N-commit-rejected',lambda v:v['observations'][0].update(commit_status='NotConfirmed')))
  reject('native-backend-left',js('cases/G-selected-echo/BACKEND_ABSENCE.json',lambda v:v[-1].update(count=1)))
  reject('native-pg-version',lambda:edit('logs/pg-version.stdout.txt',lambda raw:b'150001\n'))
  reject('native-cleanup',js('CLEANUP.json',lambda v:v.update(network_absent=False)))
  reject('native-forged-expected-exit',js('RESULT.json',lambda v:v['steps'][0].update(actual_exit=99,expected_exits=[99])))
  def extra():
   p=copy/'unlisted';p.write_text('unlisted');return lambda:p.unlink()
  reject('native-extra-output',extra)
 result={'status':'DEV09_NATIVE_TAMPER_CONTROLS_PASSED','rejected':rejected,'product_tests_reexecuted':False};check_receipt(result);return result
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output'):p.add_argument('--'+n,type=Path,required=True)
 a=p.parse_args();binding=json.loads((a.output/'RESULT.json').read_bytes());print(json.dumps(selfcheck(a.repo.resolve(),a.output,binding),sort_keys=True))
