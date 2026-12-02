"""Exercise actual old/new failure stage on a bounded synthetic partial failure.
No product execution and no synthetic qualification PASS.
"""
import argparse,hashlib,json,os,subprocess,sys,tempfile,time
from datetime import datetime,timezone
from pathlib import Path
from inventory import legacy_failure_inventory
from privacy import Guard
p=argparse.ArgumentParser(description=__doc__)
for name in ('repo','binding','output'):p.add_argument('--'+name,type=Path,required=True)
a=p.parse_args();repo=a.repo.resolve();assert not a.output.exists();a.output.mkdir(parents=True);guard=Guard();policy=legacy_failure_inventory(repo)
leaf='legacy/'+'regression/'*7
result_path=leaf+'RESULT.json';stderr_path=leaf+'logs/release_build.stderr.txt';assert result_path in policy and stderr_path in policy
reason='SYNTHETIC_PARTIAL_FAILURE_SENTINEL: root cause must survive before flattening'
with tempfile.TemporaryDirectory(prefix='dev07-failure-selfcheck-')as tmp:
 root=Path(tmp);out=root/'actual';out.mkdir();safe={result_path:(json.dumps({'status':'CHANGES_REQUIRED','failure':{'class':'AssertionError','detail':reason}})+'\n').encode(),stderr_path:(reason+'\n').encode()}
 for path,data in safe.items():
  file=out/path;file.parent.mkdir(parents=True,exist_ok=True);file.write_bytes(data)
 blocked=leaf+'logs/release_build.stdout.txt';assert blocked in policy;(out/blocked).write_bytes(b'DEV07_PRIVATE_FORBIDDEN_TEST_VALUE')
 # Unlisted material/source/arbitrary log and a ninth regression depth cannot enter publication.
 decoys=[leaf+'source/RESULT.json',leaf+'private/material.json',leaf+'logs/unlisted.stderr.txt',leaf+'regression/RESULT.json']
 for path in decoys:
  file=out/path;file.parent.mkdir(parents=True,exist_ok=True);file.write_text('UNLISTED_DO_NOT_PUBLISH')
 outside=root/'outside';outside.mkdir();(outside/'full_regression.stdout.txt').write_text('SYMLINK_DO_NOT_PUBLISH');(out/'legacy/logs').symlink_to(outside,target_is_directory=True)
 receipts=[]
 for name,script in [('old',repo/'docs/development/DEV-07/qualification/stage_failure.py'),('new',Path(__file__).with_name('stage_failure.py'))]:
  stage=root/name;argv=[sys.executable,str(script),'--repo',str(repo),'--binding',str(a.binding.resolve()),'--output',str(out),'--stage',str(stage)];start=datetime.now(timezone.utc).isoformat();clock=time.monotonic();ran=subprocess.run(argv,env={**os.environ,'PYTHONDONTWRITEBYTECODE':'1'},capture_output=True,timeout=60)
  guard.persist(a.output/(name+'.stdout.txt'),ran.stdout);guard.persist(a.output/(name+'.stderr.txt'),ran.stderr);assert ran.returncode==0
  manifest=json.loads((stage/'FAILURE_MANIFEST.json').read_bytes());receipts.append({'stage':name,'argv':argv,'started_at_UTC':start,'elapsed_seconds':round(time.monotonic()-clock,6),'actual_exit':ran.returncode,'script_sha256':hashlib.sha256(script.read_bytes()).hexdigest(),'published':len(manifest['safe_hashes'])})
  if name=='old':assert result_path not in manifest['safe_hashes']and stderr_path not in manifest['safe_hashes']
  else:
   assert blocked in manifest['blocked'];assert 'legacy/logs/full_regression.stdout.txt'in manifest['blocked']
   assert not(set(decoys)&set(manifest['safe_hashes']))
   for path,data in safe.items():assert(stage/'diagnostics'/path).read_bytes()==data and manifest['safe_hashes'][path]==hashlib.sha256(data).hexdigest()
   assert manifest['status']=='FAILED_OR_PARTIAL_DIAGNOSTICS_NOT_QUALIFICATION'and manifest['audit_verdict_granted']is False
  for path in stage.rglob('*'):
   if path.is_file():guard.persist(a.output/name/path.relative_to(stage),path.read_bytes())
 result={'status':'PARTIAL_NESTED_FAILURE_PRESERVATION_SELFTEST_PASS','product_tests_executed':False,'old_stage_lost_cause':True,'new_stage_preserved_exact_cause':True,'guard_blocked_private_output':True,'symlink_blocked':True,'unlisted_source_material_and_extra_depth_excluded':True,'policy_paths':len(policy),'known_depths':sorted({v['depth']for v in policy.values()}),'receipts':receipts}
 guard.persist(a.output/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode());print(json.dumps({k:v for k,v in result.items()if k!='receipts'}))
