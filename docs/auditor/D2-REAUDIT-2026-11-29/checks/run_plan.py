import concurrent.futures
import hashlib
import importlib.metadata
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time

REPO = Path('/workspace/scratch/79af9559e060/d2-final-review-subject')
ROOT = Path('/workspace/scratch/79af9559e060/d2-final-source-snapshot')
OUT = Path('/workspace/scratch/79af9559e060/d2-reaudit-work/plan-results')
SOURCE = '3526a68cbd9c2b83ef27125fd4b48d080ed3c950'
PLAN = ROOT / 'evidence/stream-5/RESUME_01_FINAL_CHECK_PLAN.json'
OUT.mkdir(parents=True, exist_ok=True)
plan = json.loads(PLAN.read_text())
environment = dict(os.environ, PYTHONDONTWRITEBYTECODE='1')
def run(step):
    args = [arg.replace('{R}', str(ROOT)).replace('{X}', SOURCE).replace('{O}', str(OUT)).replace('{T}', str(OUT)) for arg in step['args']]
    command = [sys.executable, str(ROOT / 'evidence/stream-5/checks' / step['script']), *args]
    start = time.monotonic()
    process = subprocess.run(command, cwd=REPO, env=environment, text=True, capture_output=True, timeout=900)
    (OUT / (step['id'] + '.stdout.txt')).write_text(process.stdout)
    (OUT / (step['id'] + '.stderr.txt')).write_text(process.stderr)
    row = dict(id=step['id'], exit_code=process.returncode, seconds=round(time.monotonic()-start, 2), command=command, stdout_tail=process.stdout[-1200:], stderr_tail=process.stderr[-1200:])
    print(json.dumps({k:row[k] for k in ['id','exit_code','seconds','stdout_tail','stderr_tail']},ensure_ascii=False), flush=True)
    return row
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
    rows = list(pool.map(run, plan['steps']))
deps = {}
for name in ['jsonschema','referencing','attrs','rpds-py','idna']:
    try: deps[name]=importlib.metadata.version(name)
    except importlib.metadata.PackageNotFoundError: deps[name]='ABSENT'
summary = dict(source_sha=SOURCE, delivery_sha='5d1c3262e936c5a2bb3f8cdb1743cee099103842', plan_sha256=hashlib.sha256(PLAN.read_bytes()).hexdigest(), python=sys.version, platform=platform.platform(), packages=deps, steps=rows, passed=sum(r['exit_code']==0 for r in rows), total=len(rows), boundary='Independent reexecution of source-contained documentary checks in auditor environment. No product execution or identity of engineer environment claimed.')
(OUT / 'INDEPENDENT_PLAN_REPLAY.json').write_text(json.dumps(summary,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({'passed':summary['passed'],'total':summary['total']}),flush=True)
