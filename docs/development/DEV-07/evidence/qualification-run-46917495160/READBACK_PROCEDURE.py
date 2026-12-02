import hashlib,json,os,subprocess,sys,zipfile
from pathlib import Path,PurePosixPath
sys.dont_write_bytecode=True
repo=Path('.dev07-next-source').resolve();q=repo/'docs/development/DEV-07/qualification';sys.path.insert(0,str(q))
from privacy import Guard
guard=Guard();binding=Path('.dev07-control/docs/development/DEV-07/qualification/control_binding.json').resolve();b=json.loads(binding.read_bytes());assert b['source']=='47b4d2a5f5d2adaad8f8f586b62a15f5de82e567'
archive=Path('.ci7/exact-46917495160.zip');assert hashlib.sha256(archive.read_bytes()).hexdigest()=='cffddc2cfe87ef55b11a8ea38f96a96b85e84cafd6e7649470cdd06aa89be29c'
out=Path('.ci7/success-46917495160').resolve()
with zipfile.ZipFile(archive)as z:
 names=z.namelist();assert len(names)==len(set(names));expected={'REVIEW_MANIFEST.json'}|{'evidence/'+p for p in b['artifact_paths']};assert set(names)==expected
 for name in names:
  assert not PurePosixPath(name).is_absolute()and '..'not in PurePosixPath(name).parts and ':'not in name and '\\'not in name
  data=z.read(name);guard.inspect(data)
  if(out/name).exists():assert(out/name).read_bytes()==data
  else:guard.persist(out/name,data)
stage=Path('.ci7/validated-46917495160').resolve();assert not stage.exists()
argv=[sys.executable,str(q/'collect.py'),'--repo',str(repo),'--binding',str(binding),'--output',str(out/'evidence'),'--stage',str(stage)]
launcher=Path('.ci7/readback-python/Scripts').resolve();env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1',PATH=str(launcher)+os.pathsep+os.environ.get('PATH',''))
ran=subprocess.run(argv,env=env,capture_output=True)
guard.persist(Path('.ci7/READBACK.stdout.txt'),ran.stdout);guard.persist(Path('.ci7/READBACK.stderr.txt'),ran.stderr)
assert ran.returncode==0,ran.stderr.decode(errors='replace')
assert(out/'REVIEW_MANIFEST.json').read_bytes()==(stage/'REVIEW_MANIFEST.json').read_bytes()
receipt={'status':'READ_ONLY_EXACT_SOURCE_COLLECTOR_PASS','argv':argv,'actual_exit':ran.returncode,'source':b['source'],'tree':b['tree'],'collector_sha256':b['program_sha256']['docs/development/DEV-07/qualification/collect.py'],'stdout_sha256':hashlib.sha256(ran.stdout).hexdigest(),'stderr_sha256':hashlib.sha256(ran.stderr).hexdigest(),'python_version':sys.version,'python3_launcher':'Standard Windows venv executable alias for the actual same CPython3.12.16; source code and historical pins unchanged','product_tests_executed':False,'CI_collection_manifest_identical':True}
Path('.ci7/READBACK_RECEIPT.json').write_bytes((json.dumps(receipt,indent=2)+'\n').encode())
r=json.loads((out/'evidence/RESULT.json').read_bytes());rows=json.loads((out/'evidence/REQUIREMENTS_RESULTS.json').read_bytes());inputs=json.loads((out/'evidence/SOURCE_INPUTS.json').read_bytes())
assert r['workflow_sha']=='5c4c6b66041321c535ca8f27e7c4d23684a4b9c9'and str(r['run_id'])=='46917495160'
assert r['binding_sha256']==hashlib.sha256(binding.read_bytes()).hexdigest()
summary={'status':'ACTUAL_CI_AND_EXACT_SOURCE_COLLECTOR_VERIFIED_NOT_INDEPENDENT_AUDIT','source':r['source'],'tree':r['tree'],'control':r['workflow_sha'],'run_id':r['run_id'],'source_input_entries':len(inputs),'ordinary_executions':len(r['ordinary_names']),'isolated_name_executions':r['isolated_name_executions'],'historical_isolated_invocations':r['historical_isolated_invocations'],'requirement_rows':len(rows),'groups':''.join(sorted({x['group']for x in rows})),'all_requirements_pass':all(x['actual']=='PASS'for x in rows),'legacy_counts':r['legacy_counts'],'old_A_N_rows':r['old_A_N_rows'],'old_R2_rows':r['old_R2_rows'],'cleanup_complete':r['cleanup_complete'],'privacy_blocked':r['privacy_blocked'],'artifact_paths':len(b['artifact_paths']),'artifact_zip_sha256':hashlib.sha256(archive.read_bytes()).hexdigest(),'engineering_delivery':'NOT_CREATED_YET','audit_1':'PENDING','audit_2':'PENDING','achieved_level':'NONE','production_ready':False}
Path('.ci7/SUCCESS_VERIFICATION.json').write_bytes((json.dumps(summary,indent=2)+'\n').encode());print(json.dumps(summary))
