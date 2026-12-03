"""Read-only actual-package tamper checks; no native or database reexecution."""
import argparse,json,shutil,tempfile
from pathlib import Path
import sys;sys.dont_write_bytecode=True
from dev08_native_facts import validate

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
 if subset is not None:
  try:validate(repo,output,binding)
  except AssertionError:rejected.append('subset-not-full')
  else:raise RuntimeError('SUBSET_ACCEPTED_AS_FULL')
 return dict(status='DEV08_ACTUAL_PACKAGE_TAMPER_CONTROLS_PASSED',rejected=rejected,product_tests_reexecuted=False)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--cases',nargs='+');a=p.parse_args();r=json.loads((a.output/'RESULT.json').read_bytes());b={k:r[k]for k in ('source','tree')};from dev08_native_facts import cases;b['native_case_ids']=[c['id']for c in cases(a.repo)];print(json.dumps(selfcheck(a.repo,a.output,b,a.cases),sort_keys=True))
