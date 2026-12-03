"""Verify official reporting-only CI identity, actual ZIP and finite raw bytes.

This verifies transport and provenance only. The exact controlled semantic
collector and an independent Windows readback remain mandatory afterwards.
"""
import argparse, hashlib, json, stat, subprocess, sys, zipfile
from pathlib import Path, PurePosixPath
sys.dont_write_bytecode = True
from current_roles import roles
from git_evidence import git

p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--run', required=True, type=int)
p.add_argument('--job', required=True, type=int)
p.add_argument('--artifact-name', required=True)
p.add_argument('--allowlist', required=True, type=Path)
a = p.parse_args()
r = roles()
assert a.run == r['run'] and a.job == r['job']
assert r['execution_source'] == '184a89c53557f676407c2e6328dbc9571a63876e'
assert r['source'] != r['execution_source']
allowed = json.loads(a.allowlist.read_bytes())
assert isinstance(allowed, list) and allowed and len(allowed) == len(set(allowed))
assert len({x.casefold() for x in allowed}) == len(allowed)
def safe(name):
    q = PurePosixPath(name)
    assert name and str(q) == name and not q.is_absolute() and '..' not in q.parts
    assert not any(c in name for c in ('\\', ':', '\x00', '\r', '\n'))
for name in allowed: safe(name)
root = Path(r['artifact_root'])
metadata = root / ('metadata-' + str(a.run))
metadata.mkdir(exist_ok=True, parents=True)
sys.path.insert(0, str(Path('.dev09-source/docs/development/DEV-07/qualification').resolve()))
from privacy import Guard
guard = Guard()
sha = lambda data: hashlib.sha256(data).hexdigest()
def api(endpoint):
    return subprocess.check_output(['gh', 'api', '--allow-escape-sequences',
        'repos/Burn2288/Genezis-Platform/' + endpoint])
for name, endpoint in [('RUN.json', f'actions/runs/{a.run}'),
                       ('JOBS.json', f'actions/runs/{a.run}/jobs'),
                       ('ARTIFACTS.json', f'actions/runs/{a.run}/artifacts'),
                       ('JOB.log', f'actions/jobs/{a.job}/logs')]:
    dest = metadata / name
    if not dest.exists(): guard.persist(dest, api(endpoint))
    else: guard.inspect(dest.read_bytes())
read = lambda name: json.loads((metadata/name).read_bytes())
run, jobs, artifacts = read('RUN.json'), read('JOBS.json')['jobs'], read('ARTIFACTS.json')['artifacts']
assert run['head_sha'] == r['control'] and run['head_branch'] == r['control_ref']
assert run['event'] == 'push' and run['status'] == 'completed' and run['conclusion'] == 'success'
assert len(jobs) == 1 and jobs[0]['id'] == a.job and jobs[0]['conclusion'] == 'success'
assert all(s['conclusion'] in ('success', 'skipped') for s in jobs[0]['steps'])
assert len(artifacts) == 1 and not artifacts[0]['expired']
artifact = artifacts[0]
assert artifact['name'] == a.artifact_name
archive = root / ('completion-' + str(a.run) + '.zip')
if not archive.exists(): archive.write_bytes(api(f'actions/artifacts/{artifact["id"]}/zip'))
digest = sha(archive.read_bytes())
assert artifact['digest'] == 'sha256:' + digest, 'OFFICIAL_ACTUAL_ZIP_DIGEST_MISMATCH'
out = root / ('success-' + str(a.run))
out.mkdir(exist_ok=True)
rows = []
with zipfile.ZipFile(archive) as z:
    assert len(z.namelist()) == len(set(z.namelist()))
    assert set(z.namelist()) == set(allowed), 'OFFICIAL_PACKAGE_NOT_FINITE_APPROVED_SET'
    assert sum(i.file_size for i in z.infolist()) < 512 * 1024 * 1024
    for info in z.infolist():
        safe(info.filename)
        assert stat.S_IFMT(info.external_attr >> 16) in (0, stat.S_IFREG)
        data = z.read(info)
        guard.inspect(data)
        dest = out / info.filename
        if dest.exists(): assert dest.read_bytes() == data
        else: guard.persist(dest, data)
        rows.append(dict(path=info.filename, bytes=len(data), sha256=sha(data)))
assert {f.relative_to(out).as_posix() for f in out.rglob('*') if f.is_file()} == set(allowed)
result = dict(status='OFFICIAL_READ_ONLY_CI_AND_ACTUAL_FINITE_ZIP_VERIFIED_SEMANTIC_READBACK_PENDING',
    source=r['source'], tree=r['tree'], candidate_source=r['source'], candidate_tree=r['tree'],
    execution_source=r['execution_source'], execution_tree=git('rev-parse', r['execution_source']+'^{tree}').decode().strip(),
    control=r['control'], control_tree=git('rev-parse', r['control']+'^{tree}').decode().strip(),
    run_id=a.run, job_id=a.job, run_attempt=run['run_attempt'], artifact_id=artifact['id'],
    artifact_name=artifact['name'], artifact_zip_sha256=digest, artifact_files=len(rows), files=sorted(rows,key=lambda x:x['path']),
    CI_mode='READ_ONLY_RETAINED_EXECUTION_REPORT_COMPLETION', product_bodies_executed=False,
    actual_C2_run_conclusion='failure', original_C2_RESULT='PARTIAL',
    independent_audit=False, achieved_level='NONE', production_ready=False)
guard.persist(root/'OFFICIAL_CI_VERIFICATION.json', (json.dumps(result, indent=2)+'\n').encode())
print(json.dumps({k:v for k,v in result.items() if k != 'files'}))
