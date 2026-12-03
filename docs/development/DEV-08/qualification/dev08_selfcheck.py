"""Read-only actual-package tamper checks; no native or database reexecution."""
import argparse,json,re,shutil,tempfile
from datetime import datetime,timedelta
from pathlib import Path
import sys;sys.dont_write_bytecode=True
from dev08_native_facts import validate

# S5 full collector must require this exact named subset, not only a count.
MANDATORY_HARDENING_TAMPER_NAMES=(
 'wrong-commit-knowledge','replay-timestamp-extension','exceeded-cleanup-budget',
 'cleanup-timeout-over-cap','cleanup-timeout-over-remaining','cleanup-nonfinite-elapsed',
 'cleanup-attempt-sequence','missing-uow-timing-deadline','forged-uow-timing-deadline',
 'missing-uow-timing-cancellation','forged-uow-timing-cancellation',
 'duplicate-uow-timing-deadline','unexpected-uow-timing',
)

MANDATORY_FULL_TAMPER_NAMES=(
 'wrong-source','wrong-tree','wrong-status','duplicate-case','missing-case',
 'raw-test-failed','extra-exec','listener','wrong-database','truncated-authority-column',
 'forged-facts-count','runtime-root','backend-left','cleanup-false','wrong-pg-version',
 'missing-output','extra-output','lost-update-version','payload-corruption','partial-audit',
 'wrong-scope-join','wrong-safe-result-version','ack-not-held','false-confirmed-after-ack-loss',
)+MANDATORY_HARDENING_TAMPER_NAMES

def selfcheck(repo,output,binding,subset=None):
 validate(repo,output,binding,subset);rejected=[]
 with tempfile.TemporaryDirectory(prefix='dev08-private-tamper-')as tmp:
  copy=Path(tmp)/'out';shutil.copytree(output,copy)
  def edit(path,fn):
   p=copy/path;raw=p.read_bytes();p.write_bytes(fn(raw));return lambda:p.write_bytes(raw)
  def reject(name,mutate):
   restore=mutate()
   try:
    try:validate(repo,copy,binding,subset)
    except (AssertionError,KeyError,FileNotFoundError,IndexError,ValueError):rejected.append(name)
    else:raise RuntimeError('TAMPER_ACCEPTED:'+name)
   finally:restore()
  def js(path,fn):
   def change(raw):
    v=json.loads(raw);fn(v);return(json.dumps(v)+'\n').encode()
   return lambda:edit(path,change)
  for field,value in [('source','0'*40),('tree','1'*40),('status','FORGED_PASS')]:reject('wrong-'+field,js('RESULT.json',lambda v,f=field,x=value:v.update({f:x})))
  reject('duplicate-case',js('RESULT.json',lambda v:v['cases'].append(v['cases'][0])))
  reject('missing-case',js('RESULT.json',lambda v:v['cases'].pop()))
  id=json.loads((copy/'RESULT.json').read_bytes())['cases'][0]['id'];base='cases/'+id+'/'
  reject('raw-test-failed',lambda:edit(base+'stdout.txt',lambda raw:raw.replace(b'1 passed; 0 failed;',b'0 passed; 1 failed;')))
  reject('extra-exec',lambda:edit(base+'syscalls.txt',lambda raw:raw+b'\nexecve("wrong",[],[]) = 0\n'))
  reject('listener',lambda:edit(base+'syscalls.txt',lambda raw:raw+b'\nbind(1, NULL, 0) = 0\n'))
  reject('wrong-database',js(base+'after.json',lambda v:v.update(database_oid=999999)))
  reject('truncated-authority-column',js(base+'after.json',lambda v:v['tables']['authority'][0].pop('expires_at')))
  reject('forged-facts-count',js(base+'FACTS.json',lambda v:v.update(native_executions=99)))
  reject('runtime-root',js('logs/'+id+'-native.stdout.txt',lambda v:v.update(uid=0)))
  reject('backend-left',js(base+'BACKEND_ABSENCE.json',lambda v:v[-1].update(count=1)))
  reject('cleanup-false',js('CLEANUP.json',lambda v:v.update(network_absent=False)))
  reject('wrong-pg-version',lambda:edit('logs/pg-version.stdout.txt',lambda raw:b'150001\n'))
  def missing():
   p=copy/'logs/pg-version.stdout.txt';raw=p.read_bytes();p.unlink();return lambda:p.write_bytes(raw)
  reject('missing-output',missing)
  def extra():
   p=copy/'unlisted';p.write_text('unlisted');return lambda:p.unlink()
  reject('extra-output',extra)
  positives=[r['id']for r in json.loads((copy/'RESULT.json').read_bytes())['cases']if json.loads((copy/'cases'/r['id']/'after.json').read_bytes())['tables']['record']]
  if positives:
   id=positives[0];base='cases/'+id+'/'
   reject('lost-update-version',js(base+'after.json',lambda v:v['tables']['record'][0].update(version=999)))
   reject('payload-corruption',js(base+'after.json',lambda v:v['tables']['record'][0].update(payload_sha256='0'*64)))
   reject('partial-audit',js(base+'after.json',lambda v:v['tables']['audit_event'].pop()))
   reject('wrong-scope-join',js(base+'after.json',lambda v:v['tables']['mutation_receipt'][0].update(scope_id='foreign-scope')))
   reject('wrong-safe-result-version',js(base+'after.json',lambda v:v['tables']['idempotency_record'][0]['result'].update(version=999)))
  if (copy/'cases/L-commit-ack-loss/ack-held-after-durable.json').exists():
   reject('ack-not-held',js('cases/L-commit-ack-loss/ack-held-after-durable.json',lambda v:v.update(held_bytes=0)))
   reject('false-confirmed-after-ack-loss',lambda:edit('cases/L-commit-ack-loss/stdout.txt',lambda raw:raw.replace(b'NotConfirmed',b'Confirmed')))
  # These controls mutate a private package copy only. Each is mandatory in full
  # mode; a truthful targeted subset runs only controls with real input cases.
  available={row['id']for row in json.loads((copy/'RESULT.json').read_bytes())['cases']}
  def strict_edit(path,fn):
   def changed(raw):
    modified=fn(raw);assert modified!=raw,'TAMPER_DID_NOT_CHANGE_INPUT';return modified
   return edit(path,changed)
  def wrong_status(raw):
   def changed(match):
    outcomes=json.loads(match[1]);errors=[v for v in outcomes if v['outcome']=='Error'];assert errors
    errors[0]['commit_status']='Confirmed'if errors[0]['commit_status']!='Confirmed'else'NotAttempted'
    return b'DEV08_OUTCOMES '+json.dumps(outcomes,separators=(',',':')).encode()
   return re.sub(rb'DEV08_OUTCOMES (\[.*\])',changed,raw,count=1)
  error_cases=[id for id in sorted(available)if any(v.get('outcome')=='Error'for v in json.loads(re.search(rb'DEV08_OUTCOMES (\[.*\])',(copy/'cases'/id/'stdout.txt').read_bytes())[1]))]
  if error_cases:reject('wrong-commit-knowledge',lambda:strict_edit('cases/'+error_cases[0]+'/stdout.txt',wrong_status))
  if 'G-original-replay'in available:
   def extend_replay(snapshot):
    rows=snapshot['tables']['idempotency_record'];assert rows
    for row in rows:
     for field in ('created_at','updated_at','expires_at'):row[field]=(datetime.fromisoformat(row[field])+timedelta(hours=1)).isoformat()
   reject('replay-timestamp-extension',js('cases/G-original-replay/after.json',extend_replay))
  probe_path='cases/'+sorted(available)[0]+'/BACKEND_ABSENCE.json'
  reject('exceeded-cleanup-budget',js(probe_path,lambda rows:rows[-1].update(elapsed_seconds=5.1)))
  reject('cleanup-timeout-over-cap',js(probe_path,lambda rows:rows[0].update(query_timeout_seconds=1.1)))
  def wrong_remaining(rows):
   rows[:]=[{'attempt':0,'count':1,'query_timeout_seconds':1.0,'elapsed_seconds':4.8},
            {'attempt':1,'count':0,'query_timeout_seconds':1.0,'elapsed_seconds':4.9}]
  reject('cleanup-timeout-over-remaining',js(probe_path,wrong_remaining))
  reject('cleanup-nonfinite-elapsed',js(probe_path,lambda rows:rows[0].update(elapsed_seconds=float('nan'))))
  reject('cleanup-attempt-sequence',js(probe_path,lambda rows:rows[0].update(attempt=1)))
  for id,mode in [('L-deadline','deadline'),('L-cancellation','cancellation')]:
   if id in available:
    path='cases/'+id+'/stdout.txt'
    reject('missing-uow-timing-'+mode,lambda path=path:strict_edit(path,lambda raw:re.sub(rb'(?m)^DEV08_UOW_TIMING[^\r\n]*\r?\n?',b'',raw)))
    reject('forged-uow-timing-'+mode,lambda path=path:strict_edit(path,lambda raw:re.sub(rb'(DEV08_UOW_TIMING scope=execute_fixture mode=(?:deadline|cancellation) elapsed_us=)[0-9]+',rb'\g<1>2000000',raw,count=1)))
  if 'L-deadline'in available:
   def duplicate_timing(raw):
    lines=[line for line in raw.splitlines()if b'DEV08_UOW_TIMING'in line];assert len(lines)==1
    return raw+b'\n'+lines[0]+b'\n'
   reject('duplicate-uow-timing-deadline',lambda:strict_edit('cases/L-deadline/stdout.txt',duplicate_timing))
  ordinary=sorted(available-{'L-deadline','L-cancellation'})
  if ordinary:reject('unexpected-uow-timing',lambda:strict_edit('cases/'+ordinary[0]+'/stdout.txt',lambda raw:raw+b'\nDEV08_UOW_TIMING scope=execute_fixture mode=deadline elapsed_us=1 bound_us=2000000\n'))
 if subset is None:assert len(rejected)==len(MANDATORY_FULL_TAMPER_NAMES)and set(rejected)==set(MANDATORY_FULL_TAMPER_NAMES),'MANDATORY_FULL_TAMPER_CONTROL_MISMATCH'
 if subset is not None:
  try:validate(repo,output,binding)
  except AssertionError:rejected.append('subset-not-full')
  else:raise RuntimeError('SUBSET_ACCEPTED_AS_FULL')
 return dict(status='DEV08_ACTUAL_PACKAGE_TAMPER_CONTROLS_PASSED',rejected=rejected,product_tests_reexecuted=False)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--cases',nargs='+');a=p.parse_args();r=json.loads((a.output/'RESULT.json').read_bytes());b={k:r[k]for k in ('source','tree')};from dev08_native_facts import cases;b['native_case_ids']=[c['id']for c in cases(a.repo)];print(json.dumps(selfcheck(a.repo,a.output,b,a.cases),sort_keys=True))
