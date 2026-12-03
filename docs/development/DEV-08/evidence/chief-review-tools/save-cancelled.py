"""Preserve official cancelled-attempt facts; never claim it qualified or cleaned up."""
import json,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev08-source').resolve();sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'));from privacy import Guard
guard=Guard();out=Path('.ci8/cancelled-47111479585');out.mkdir(exist_ok=True)
for name,endpoint in [('RUN.json','actions/runs/47111479585'),('JOBS.json','actions/runs/47111479585/jobs'),('ARTIFACTS.json','actions/runs/47111479585/artifacts'),('JOB.log','actions/jobs/144271088110/logs')]:
 if not(out/name).exists():guard.persist(out/name,subprocess.check_output(['gh','api','--allow-escape-sequences','repos/Burn2288/Genezis-Platform/'+endpoint]))
run=json.loads((out/'RUN.json').read_bytes());jobs=json.loads((out/'JOBS.json').read_bytes())['jobs'];artifacts=json.loads((out/'ARTIFACTS.json').read_bytes())['artifacts']
assert run['head_sha']=='f3e97405c668c2b746da801d5402fdf5c19096ee'and run['conclusion']=='cancelled'
assert len(jobs)==1 and jobs[0]['id']==144271088110 and jobs[0]['conclusion']=='cancelled'and not artifacts
receipt=dict(status='CANCELLED_UNQUALIFIED_ATTEMPT_PRESERVED',run_id=47111479585,job_id=144271088110,source='e7da725af1834bb63df1e0fa9bf07620dda6418b',control=run['head_sha'],reason='DEV08-INT-03: collector compared original absolute producer path with relative/local readback root',runner_step='cancelled',collection='skipped',artifacts=0,qualification_complete=False,product_test_PASS_claimed=False,cleanup_complete_claimed=False,environment='Disposable GitHub-hosted runner; cancelled attempt is not accepted cleanup evidence')
guard.persist(out/'DISPOSITION.json',(json.dumps(receipt,indent=2)+'\n').encode());print(json.dumps(receipt))
