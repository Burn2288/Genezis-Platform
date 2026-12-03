"""Verify official successful CI ZIP, replay its exact source collector read-only."""
import argparse,hashlib,json,os,stat,subprocess,sys,zipfile
from pathlib import Path,PurePosixPath
sys.dont_write_bytecode=True
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--run',type=int,required=True);p.add_argument('--job',type=int,required=True);a=p.parse_args()
repo=Path('.dev07-cb-source').resolve();control=Path('.dev07-control').resolve();q=repo/'docs/development/DEV-07/qualification'
sys.path.insert(0,str(q));from privacy import Guard
guard=Guard();root=Path('.ci7-cb').resolve();root.mkdir(exist_ok=True);meta=root/('metadata-'+str(a.run));meta.mkdir(exist_ok=True)
def sha(b):return hashlib.sha256(b).hexdigest()
def api(endpoint):return subprocess.check_output(['gh','api','--allow-escape-sequences','repos/Burn2288/Genezis-Platform/'+endpoint])
for name,endpoint in [('RUN.json','actions/runs/'+str(a.run)),('JOBS.json','actions/runs/'+str(a.run)+'/jobs'),('ARTIFACTS.json','actions/runs/'+str(a.run)+'/artifacts'),('JOB.log','actions/jobs/'+str(a.job)+'/logs')]:
 if not(meta/name).exists():guard.persist(meta/name,api(endpoint))
 else:guard.inspect((meta/name).read_bytes())
run=json.loads((meta/'RUN.json').read_bytes());jobs=json.loads((meta/'JOBS.json').read_bytes())['jobs'];artifacts=json.loads((meta/'ARTIFACTS.json').read_bytes())['artifacts']
b=json.loads((control/'docs/development/DEV-07/qualification/control_binding.json').read_bytes())
csha=subprocess.check_output(['git','-c','safe.directory='+control.as_posix(),'-C',str(control),'rev-parse','HEAD']).decode().strip()
assert run['head_sha']==csha and run['event']in('push','workflow_dispatch')and run['conclusion']=='success'
assert len(jobs)==1 and jobs[0]['id']==a.job and jobs[0]['conclusion']=='success'
assert len(artifacts)==1 and not artifacts[0]['expired'];artifact=artifacts[0];digest=artifact['digest'];assert digest.startswith('sha256:')
archive=root/('exact-'+str(a.run)+'.zip')
if not archive.exists():archive.write_bytes(api('actions/artifacts/'+str(artifact['id'])+'/zip'))
assert sha(archive.read_bytes())==digest.split(':',1)[1],'OFFICIAL_ARCHIVE_DIGEST_MISMATCH'
out=root/('success-'+str(a.run));out.mkdir(exist_ok=True)
with zipfile.ZipFile(archive)as z:
 names=z.namelist();assert len(names)==len(set(names));assert set(names)=={'REVIEW_MANIFEST.json'}|{'evidence/'+p for p in b['artifact_paths']}
 for info in z.infolist():
  name=info.filename;assert not PurePosixPath(name).is_absolute()and '..'not in PurePosixPath(name).parts and ':'not in name and '\\'not in name
  assert not stat.S_ISLNK(info.external_attr>>16)
  data=z.read(info);guard.inspect(data)
  if(out/name).exists():assert(out/name).read_bytes()==data
  else:guard.persist(out/name,data)
stage=root/('validated-'+str(a.run));assert not stage.exists()
argv=[sys.executable,str(q/'collect.py'),'--repo',str(repo),'--binding',str(control/'docs/development/DEV-07/qualification/control_binding.json'),'--output',str(out/'evidence'),'--stage',str(stage)]
env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1',PATH=str(Path('.ci7/readback-python/Scripts').resolve())+os.pathsep+os.environ.get('PATH',''))
for name in ('PYTHONOPTIMIZE','PYTHONPATH'):env.pop(name,None)
# This Windows readback crosses the managed sandbox user boundary. Trust only
# this already verified local source clone for child Git processes; no global
# config, repository contents, index/source selection or qualified code changes.
config_count=int(env.get('GIT_CONFIG_COUNT','0'))
env['GIT_CONFIG_KEY_'+str(config_count)]='safe.directory';env['GIT_CONFIG_VALUE_'+str(config_count)]=repo.as_posix();env['GIT_CONFIG_COUNT']=str(config_count+1)
ran=subprocess.run(argv,env=env,capture_output=True)
guard.persist(root/'READBACK.stdout.txt',ran.stdout);guard.persist(root/'READBACK.stderr.txt',ran.stderr)
receipt={'status':'READ_ONLY_EXACT_SOURCE_COLLECTOR_PASS'if ran.returncode==0 else'READ_ONLY_COLLECTOR_FAILED','argv':argv,'actual_exit':ran.returncode,'source':b['source'],'tree':b['tree'],'collector_sha256':b['program_sha256']['docs/development/DEV-07/qualification/collect.py'],'stdout_sha256':sha(ran.stdout),'stderr_sha256':sha(ran.stderr),'python_version':sys.version,'product_tests_reexecuted':False,'launcher':'Existing standard actual CPython3.12 venv python3.exe alias; qualified programs/pins unchanged','Git_readback_trust':'Process-scoped safe.directory for this exact verified source clone only; resolves managed Windows user ownership boundary without global config/source/pin changes'}
(root/'READBACK_RECEIPT.json').write_bytes((json.dumps(receipt,indent=2)+'\n').encode())
assert ran.returncode==0,ran.stderr.decode(errors='replace')
assert(out/'REVIEW_MANIFEST.json').read_bytes()==(stage/'REVIEW_MANIFEST.json').read_bytes()
r=json.loads((out/'evidence/RESULT.json').read_bytes());rows=json.loads((out/'evidence/REQUIREMENTS_RESULTS.json').read_bytes());r1rows=json.loads((out/'evidence/R1_REQUIREMENTS_RESULTS.json').read_bytes());inputs=json.loads((out/'evidence/SOURCE_INPUTS.json').read_bytes());r2rows=json.loads((out/'evidence/R2_ADMISSION_REQUIREMENTS_RESULTS.json').read_bytes())
cbrows=json.loads((out/'evidence/COLUMN_BUDGET_REQUIREMENTS_RESULTS.json').read_bytes())
assert r['source']==b['source']and r['tree']==b['tree']and r['workflow_sha']==csha and str(r['run_id'])==str(a.run)
assert r['binding_sha256']==sha((control/'docs/development/DEV-07/qualification/control_binding.json').read_bytes())
summary={'status':'ACTUAL_COLUMN_BUDGET_CI_AND_EXACT_SOURCE_COLLECTOR_VERIFIED_NOT_INDEPENDENT_AUDIT','source':r['source'],'tree':r['tree'],'control':csha,'run_id':a.run,'job_id':a.job,'artifact_id':artifact['id'],'artifact_zip_sha256':sha(archive.read_bytes()),'source_input_entries':len(inputs),'ordinary_executions':len(r['ordinary_names']),'isolated_name_executions':r['isolated_name_executions'],'historical_isolated_invocations':r['historical_isolated_invocations'],'original_requirement_rows':len(rows),'R1_rows':len(r1rows),'R2_rows':len(r2rows),'column_budget_rows':len(cbrows),'all_requirements_pass':all(x['actual']=='PASS'for x in rows+r1rows+r2rows+cbrows),'legacy_counts':r['legacy_counts'],'old_A_N_rows':r['old_A_N_rows'],'old_R2_rows':r['old_R2_rows'],'cleanup_complete':r['cleanup_complete'],'privacy_blocked':r['privacy_blocked'],'artifact_paths':len(b['artifact_paths']),'actual_runner_stages':len(r['steps']),'CI_collection_manifest_identical':True,'audit1':'CORRECTIONS_REQUIRED','audit2':'CORRECTIONS_REQUIRED','achieved_level':'NONE','production_ready':False}
(root/'SUCCESS_VERIFICATION.json').write_bytes((json.dumps(summary,indent=2)+'\n').encode());print(json.dumps(summary))
