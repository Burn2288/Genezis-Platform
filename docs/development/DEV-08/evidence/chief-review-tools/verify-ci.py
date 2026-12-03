"""Verify official DEV08 CI artifact and rerun only its exact-source read-only collector."""
import argparse,hashlib,json,os,stat,subprocess,sys,zipfile
from pathlib import Path,PurePosixPath
sys.dont_write_bytecode=True
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--run',type=int,required=True);p.add_argument('--job',type=int,required=True)
a=p.parse_args();repo=Path('.dev08-source').resolve();control=Path('.dev08-control').resolve();root=Path('.ci8').resolve();root.mkdir(exist_ok=True)
q=repo/'docs/development/DEV-08/qualification';sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'))
from privacy import Guard
guard=Guard();sha=lambda b:hashlib.sha256(b).hexdigest()
def git(folder,*args):return subprocess.check_output(['git','-c','safe.directory='+folder.as_posix(),'-C',str(folder),*args])
def api(endpoint):return subprocess.check_output(['gh','api','--allow-escape-sequences','repos/Burn2288/Genezis-Platform/'+endpoint])
meta=root/('metadata-'+str(a.run));meta.mkdir(exist_ok=True)
for name,endpoint in [('RUN.json',f'actions/runs/{a.run}'),('JOBS.json',f'actions/runs/{a.run}/jobs'),('ARTIFACTS.json',f'actions/runs/{a.run}/artifacts'),('JOB.log',f'actions/jobs/{a.job}/logs')]:
 if not(meta/name).exists():guard.persist(meta/name,api(endpoint))
 else:guard.inspect((meta/name).read_bytes())
run=json.loads((meta/'RUN.json').read_bytes());jobs=json.loads((meta/'JOBS.json').read_bytes())['jobs'];artifacts=json.loads((meta/'ARTIFACTS.json').read_bytes())['artifacts']
binding_path=control/'docs/development/DEV-08/qualification/control_binding.json';b=json.loads(binding_path.read_bytes());csha=git(control,'rev-parse','HEAD').decode().strip()
assert run['head_sha']==csha and run['event']=='push' and run['conclusion']=='success'
assert run['head_branch']=='auditor/dev08-approved-qualification'
assert len(jobs)==1 and jobs[0]['id']==a.job and jobs[0]['conclusion']=='success'
assert len(artifacts)==1 and not artifacts[0]['expired'];artifact=artifacts[0]
assert artifact['name']==f'dev08-exact-{a.run}-{run["run_attempt"]}'
archive=root/('exact-'+str(a.run)+'.zip')
if not archive.exists():archive.write_bytes(api('actions/artifacts/'+str(artifact['id'])+'/zip'))
assert artifact['digest']=='sha256:'+sha(archive.read_bytes())
out=root/('success-'+str(a.run));out.mkdir(exist_ok=True)
with zipfile.ZipFile(archive)as z:
 names=z.namelist();assert len(names)==len(set(names));assert set(names)=={'REVIEW_MANIFEST.json'}|{'evidence/'+x for x in b['artifact_paths']}
 for info in z.infolist():
  name=info.filename;assert not PurePosixPath(name).is_absolute()and '..'not in PurePosixPath(name).parts and ':'not in name and '\\'not in name
  assert not stat.S_ISLNK(info.external_attr>>16);data=z.read(info);guard.inspect(data)
  if(out/name).exists():assert(out/name).read_bytes()==data
  else:guard.persist(out/name,data)
assert git(repo,'rev-parse','HEAD').decode().strip()==b['source']and git(repo,'rev-parse','HEAD^{tree}').decode().strip()==b['tree']
assert not git(repo,'status','--porcelain')
stage=root/('validated-'+str(a.run));assert not stage.exists()
argv=[sys.executable,str(q/'dev08_collect.py'),'--repo',str(repo),'--binding',str(binding_path),'--output',str(out/'evidence'),'--stage',str(stage)]
env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1',PATH=str(Path('.ci7/readback-python/Scripts').resolve())+os.pathsep+os.environ.get('PATH',''))
for name in ('PYTHONOPTIMIZE','PYTHONPATH'):env.pop(name,None)
n=int(env.get('GIT_CONFIG_COUNT','0'));env['GIT_CONFIG_KEY_'+str(n)]='safe.directory';env['GIT_CONFIG_VALUE_'+str(n)]=repo.as_posix();env['GIT_CONFIG_COUNT']=str(n+1)
ran=subprocess.run(argv,env=env,capture_output=True)
guard.persist(root/'READBACK.stdout.txt',ran.stdout);guard.persist(root/'READBACK.stderr.txt',ran.stderr)
receipt=dict(status='READ_ONLY_EXACT_SOURCE_COLLECTOR_PASS'if ran.returncode==0 else'READ_ONLY_COLLECTOR_FAILED',argv=argv,actual_exit=ran.returncode,source=b['source'],tree=b['tree'],collector_sha256=b['new_program_sha256']['docs/development/DEV-08/qualification/dev08_collect.py'],stdout_sha256=sha(ran.stdout),stderr_sha256=sha(ran.stderr),python_version=sys.version,product_tests_reexecuted=False)
(root/'READBACK_RECEIPT.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf-8');assert ran.returncode==0,ran.stderr.decode(errors='replace')
assert(out/'REVIEW_MANIFEST.json').read_bytes()==(stage/'REVIEW_MANIFEST.json').read_bytes()
r=json.loads((out/'evidence/RESULT.json').read_bytes());rows=json.loads((out/'evidence/REQUIREMENTS_RESULTS.json').read_bytes());old=json.loads((out/'evidence/regression/RESULT.json').read_bytes())
assert r['source']==b['source']and r['tree']==b['tree']and r['workflow_sha']==csha and r['control_sha256']==sha(binding_path.read_bytes())
assert len(rows)==16 and all(x['actual']=='PASS'for x in rows)
summary=dict(status='ACTUAL_DEV08_CI_AND_EXACT_SOURCE_COLLECTOR_VERIFIED_NOT_INDEPENDENT_AUDIT',source=b['source'],tree=b['tree'],control=csha,run_id=a.run,job_id=a.job,artifact_id=artifact['id'],artifact_zip_sha256=sha(archive.read_bytes()),artifact_paths=len(b['artifact_paths']),requirement_rows=len(rows),all_requirements_pass=True,CI_collection_manifest_identical=True,old_isolated_name_executions=r['old_isolated_name_executions'],new_isolated_name_executions=r['new_isolated_name_executions'],ordinary_executions=len(r['ordinary_names']),feature_only_ordinary=b['feature_only_ordinary'],old_result=old,production_ready=False,achieved_level='NONE')
(root/'SUCCESS_VERIFICATION.json').write_text(json.dumps(summary,indent=2)+'\n',encoding='utf-8');print(json.dumps({k:v for k,v in summary.items()if k!='old_result'}))
