"""Private copied-package tamper checks; no native/product reexecution."""
import sys;sys.dont_write_bytecode=True
import argparse,copy,json,shutil,tempfile
from pathlib import Path
NAMES=('wrong-source','wrong-tree','missing-output','extra-output','wrong-adapter','forged-pin','wrong-counter','missing-requirement','duplicate-requirement','forged-exit','wrong-source-row','false-readiness','boolean-exit')

def check_receipt(receipt):
 assert receipt['status']=='DEV09_PACKAGE_TAMPER_CONTROLS_PASSED'and receipt['product_tests_reexecuted']is False
 assert type(receipt['rejected'])is list and len(receipt['rejected'])==len(NAMES)and set(receipt['rejected'])==set(NAMES)

def selfcheck(repo,output,binding):
 from dev09_collect import validate
 validate(repo,output,binding,require_selfcheck=False);rejected=[]
 with tempfile.TemporaryDirectory(prefix='dev09-tamper-')as tmp:
  target=Path(tmp)/'copy';shutil.copytree(output,target)
  def json_edit(path,fn):
   p=target/path;raw=p.read_bytes();manifest=target/'RESULT.json';previous=manifest.read_bytes();v=json.loads(raw);fn(v);p.write_text(json.dumps(v))
   if path!='RESULT.json':
    import hashlib
    metadata=json.loads(manifest.read_bytes());metadata['output_hashes'][path]=hashlib.sha256(p.read_bytes()).hexdigest();manifest.write_text(json.dumps(metadata))
   def restore():p.write_bytes(raw);manifest.write_bytes(previous)
   return restore
  def reject(name,mutate,control=None):
   restore=mutate()
   try:
    try:validate(repo,target,binding if control is None else control,require_selfcheck=False)
    except (AssertionError,KeyError,ValueError,FileNotFoundError):rejected.append(name)
    else:raise RuntimeError('TAMPER_ACCEPTED:'+name)
   finally:restore()
  for field in ['source','tree']:reject('wrong-'+field,lambda f=field:json_edit('RESULT.json',lambda v:v.update({f:'0'*40})))
  def missing():
   p=target/'commands.json';raw=p.read_bytes();p.unlink();return lambda:p.write_bytes(raw)
  def extra():
   p=target/'unlisted';p.write_text('unlisted');return lambda:p.unlink()
  reject('missing-output',missing);reject('extra-output',extra)
  for name,change in [('wrong-adapter',lambda b:b['adapter_receipt'].update(adapter='unapproved')),('forged-pin',lambda b:b['new_program_sha256'].update({'unlisted':'0'*64})),('wrong-counter',lambda b:b['retained_ordinary_counter'].update({'forged':1}))]:
   bad=copy.deepcopy(binding);change(bad);reject(name,lambda:lambda:None,bad)
  for name,fn in [('missing-requirement',lambda rows:rows.pop()),('duplicate-requirement',lambda rows:rows.append(rows[0])),('forged-exit',lambda rows:rows[0].update(exit_status=99)),('wrong-source-row',lambda rows:rows[0].update(source_sha='0'*40))]:reject(name,lambda fn=fn:json_edit('REQUIREMENTS_RESULTS.json',fn))
  reject('boolean-exit',lambda:json_edit('REQUIREMENTS_RESULTS.json',lambda rows:rows[0].update(exit_status=False)))
  reject('false-readiness',lambda:json_edit('RESULT.json',lambda v:v.update(ready=True)))
 result={'status':'DEV09_PACKAGE_TAMPER_CONTROLS_PASSED','rejected':rejected,'product_tests_reexecuted':False};check_receipt(result);return result
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','binding'):p.add_argument('--'+n,type=Path,required=True)
 a=p.parse_args();print(json.dumps(selfcheck(a.repo.resolve(),a.output,json.loads(a.binding.read_bytes())),sort_keys=True))
