"""Actual proto API/CLI corruption checks on minimal synthetic packages only."""
import sys;sys.dont_write_bytecode=True
import copy,json,os,subprocess,tempfile
from pathlib import Path
from reporting import *
from dev10_preflight import build

def main():
 names=[];repo=Path(__file__).resolve().parents[4];source=git_bytes(repo,'rev-parse','HEAD').decode().strip();tree=git_bytes(repo,'rev-parse','HEAD^{tree}').decode().strip()
 workflow=b'synthetic workflow bytes (not a CI workflow)';program='docs/development/DEV-10/ENGINEER_PROMPT.txt'
 control=dict(schema=VERSION,status='SYNTHETIC_ONLY_NOT_FROZEN',source=source,tree=tree,workflow_sha256=digest(workflow),program_sha256={p:digest(git_bytes(repo,'show',source+':'+p))for p in [program,'docs/development/DEV-10/qualification/reporting.py','docs/development/DEV-10/qualification/dev10_preflight.py','docs/development/DEV-10/qualification/preflight_checks.py']},artifact_paths=['RAW_RESULT.json','nested/MANIFEST.json','PACKAGE.json'],expected_ordinary={'synthetic::ordinary':1},expected_isolated={'synthetic::isolated':1},product_execution='NOT_RUN')
 verify_source(repo,control,workflow);names.append('actual-git-source-pins')
 def reject(name,fn):
  try:fn()
  except (ValueError,KeyError,AttributeError,TypeError,OSError):names.append(name)
  else:raise AssertionError('ACCEPTED:'+name)
 for field in ['source','tree','workflow_sha256']:
  bad=copy.deepcopy(control);bad[field]='0'*(64 if field=='workflow_sha256' else 40);reject('wrong-'+field,lambda bad=bad:verify_source(repo,bad,workflow))
 bad=copy.deepcopy(control);bad['program_sha256'][program]='0'*64;reject('wrong-program-pin',lambda:verify_source(repo,bad,workflow))
 bad=copy.deepcopy(control);bad['status']='FROZEN';reject('synthetic-freeze-forbidden',lambda:validate_control(bad))
 for path in ['.','C:/escape','/root','../escape','a/../b','a\\b','a//b','./a'] :reject('path-'+str(len(names)),lambda path=path:safe_path(path))
 for data in [b'{"x":1,"x":2}',b'{"x":NaN}',b'{"x":Infinity}',b'{} trailing',b'\xff'] :reject('json-'+str(len(names)),lambda data=data:loads(data))
 reject('nested-depth',lambda:loads(b'['*129+b'0'+b']'*129));reject('size-bound',lambda:loads(b'{}',max_bytes=1))
 with tempfile.TemporaryDirectory(prefix='dev10-proto-')as tmp:
  root=Path(tmp);package=root/'package';build(package,control);manifest=verify_package(package,control,Guard());require(type(manifest)is CollectorManifest,'ACTUAL_RETURN_TYPE');names.append('actual-build-collector-return-type')
  reject('int06-compact-is-not-raw',lambda:raw_result(json.loads(encoded(dict(kind='COLLECTOR_MANIFEST',schema=VERSION,source=source,tree=tree,status=manifest.status,verified_groups=[])))))
  reject('int06-no-ordinary-on-compact',lambda:getattr(manifest,'ordinary_counter'))
  baseline={p:regular_bytes(package,p)for p in control['artifact_paths']}
  def edit(name,path,fn,repair=True):
   try:
    p=package/path;v=loads(p.read_bytes());fn(v);p.write_bytes(encoded(v))
    if repair and path!='PACKAGE.json':
     m=loads((package/'PACKAGE.json').read_bytes());m['hashes'][path]=digest(p.read_bytes());(package/'PACKAGE.json').write_bytes(encoded(m))
    reject(name,lambda:verify_package(package,control,Guard()))
   finally:
    for p,data in baseline.items():(package/p).write_bytes(data)
  for field in ['source','tree']:edit('root-'+field,'PACKAGE.json',lambda v,field=field:v.update({field:'0'*40}))
  edit('raw-counter','RAW_RESULT.json',lambda v:v['ordinary_counter'].update({'forged':1}))
  edit('boolean-counter','RAW_RESULT.json',lambda v:v['ordinary_counter'].update({'synthetic::ordinary':True}))
  edit('nested-source','nested/MANIFEST.json',lambda v:v.update(source='0'*40))
  edit('nested-raw-format','nested/MANIFEST.json',lambda v:v.update(kind='RAW_RESULT'))
  edit('hash-corrupt','RAW_RESULT.json',lambda v:v.update(status='PARTIAL'),False)
  for name,fn in [('row-missing',lambda v:v['rows'].pop()),('row-duplicate',lambda v:v['rows'].append(v['rows'][0])),('row-exit',lambda v:v['rows'][0].update(actual_exit=False)),('false-product-pass',lambda v:v['rows'][0].update(status='PASS')),('false-ready',lambda v:v.update(ready=True)),('wrong-result-path',lambda v:v.update(raw_path='nested/MANIFEST.json'))]:edit(name,'PACKAGE.json',fn)
  for kind in ['missing','extra','directory','symlink','fifo']:
   p=package/'RAW_RESULT.json';extra=package/'unlisted'
   try:
    if kind=='missing':p.unlink()
    elif kind=='extra':extra.write_bytes(b'extra')
    elif kind=='directory':extra.mkdir()
    elif kind=='symlink':p.unlink();p.symlink_to('/etc/passwd')
    elif kind=='fifo':
     if not hasattr(os,'mkfifo'):continue
     p.unlink();os.mkfifo(p)
    reject('file-'+kind,lambda:verify_package(package,control,Guard()))
   finally:
    if p.is_symlink()or p.exists()and not p.is_file():p.unlink()
    p.write_bytes(baseline['RAW_RESULT.json'])
    if extra.is_dir():extra.rmdir()
    elif extra.exists():extra.unlink()
  # Exact real CLI imports/paths and actual return JSON, no product body command.
  cli=Path(__file__).with_name('dev10_preflight.py');cp=root/'control.json';cp.write_bytes(encoded(control));outputs=[]
  for mode in ['synthetic-build','synthetic-collect']:
   argv=[sys.executable,str(cli),mode,'--control',str(cp),'--output',str(root/'cli-package')]
   result=subprocess.run(argv,capture_output=True,env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'));require(result.returncode==0 and not result.stderr,'ACTUAL_CLI');require(json.loads(result.stdout)['product_execution']=='NOT_RUN','CLI_SUBJECT');outputs.append(dict(argv=argv,actual_exit=result.returncode,stdout=json.loads(result.stdout)))
  # Failure on the actual CLI boundary, including pre-output malformed control.
  bad=root/'bad-control.json';bad.write_bytes(b'{')
  for cpath,opath,label in [(bad,root/'absent','malformed-control'),(cp,root/'absent','missing-package')]:
   argv=[sys.executable,str(cli),'synthetic-collect','--control',str(cpath),'--output',str(opath)]
   result=subprocess.run(argv,capture_output=True,env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'));require(result.returncode==1 and not result.stderr,'SAFE_CLI_FAILURE');require('error_class'in json.loads(result.stdout),'SAFE_CLI_FAILURE');names.append('actual-cli-failure-'+label)
  actual=run_metadata_cli('synthetic-collect',cp,root/'cli-package');require(actual['actual_exit']==0,'RUNNER_SUCCESS');names.append('actual-runner-success')
  actual=run_metadata_cli('synthetic-collect',cp,root/'missing-package');require(actual['actual_exit']==1 and not actual['stderr'],'RUNNER_FAILURE');names.append('actual-runner-nonzero')
  actual=run_metadata_cli('synthetic-collect',cp,root/'cli-package',timeout=.000001);require(actual['actual_exit']==124,'RUNNER_TIMEOUT');names.append('actual-runner-timeout')
  first=summary('child',124,TimeoutError('private'),None);require(retain_first_failure(first,summary('cleanup',1,OSError('private'),None))is first,'PRIMARY_FAILURE_REPLACED');names.append('primary-failure-retained')
  names.append('actual-cli-build-and-collect')
  for step,error,code in [('prepare',ValueError('private exception message'),1),('child',TimeoutError('private'),124),('postprocess',ValueError('private'),1),('collect',ValueError('private'),1),('cleanup',OSError('private'),1)]:
   value=summary(step,code,error,1);require('private'not in json.dumps(value),'UNSAFE_SUMMARY');names.append('safe-error-'+step)
  partial=publish_partial(package,root/'partial',control,Guard(),summary('postprocess',1,ValueError('private'),0));require(len(partial['hashes'])==3,'PARTIAL_PRESERVE');reject('partial-cannot-pass-full',lambda:verify_package(root/'partial',control,Guard()))
  # Private/symlink/unlisted/false-ready payloads produce metadata only.
  for kind in ['private','symlink','unlisted','ready']:
   p=package/'RAW_RESULT.json';saved=p.read_bytes();other=package/'extra'
   try:
    if kind=='private':p.write_bytes(b'postgresql://synthetic:private@invalid/db')
    elif kind=='symlink':p.unlink();p.symlink_to('/etc/passwd')
    elif kind=='unlisted':other.write_bytes(b'extra')
    else:
     v=loads((package/'PACKAGE.json').read_bytes());v['ready']=True;(package/'PACKAGE.json').write_bytes(encoded(v))
    m=publish_partial(package,root/('partial-'+kind),control,Guard(),summary('privacy',1,ValueError('private'),None));require(m['hashes']=={}and m['reason']=='PAYLOAD_REJECTED_SAFE_METADATA_ONLY','PARTIAL_UNSAFE');names.append('partial-safe-'+kind)
   finally:
    if p.is_symlink():p.unlink()
    p.write_bytes(saved);(package/'PACKAGE.json').write_bytes(baseline['PACKAGE.json'])
    if other.exists():other.unlink()
  absent=publish_partial(root/'not-created',root/'early-partial',control,Guard(),summary('prepare',1,ValueError('private'),3));require(not absent['hashes']and len(absent['missing'])==3,'EARLY_DIAGNOSTIC');names.append('failure-before-output-exists')
 return dict(status='SYNTHETIC_REPORT_PREFLIGHT_VERIFIED',source=source,tree=tree,checks=names,cli=outputs,criteria={g:'NOT_RUN'for g in GROUPS},product_execution='NOT_RUN',native_pg_legacy_bodies='NOT_RUN',linux_only_cases='symlink/FIFO here; portable collect never creates FIFO',ready=False,production_ready=False,achieved_level='NONE')
if __name__=='__main__':print(json.dumps(main(),indent=2))
