"""Verify a raw Git snapshot's delivery manifest and preserved source history."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--repo', type=Path, required=True)
parser.add_argument('--snapshot', type=Path, required=True)
parser.add_argument('--ref', required=True)
parser.add_argument('--output', type=Path, required=True)
args = parser.parse_args()
repo, snapshot = args.repo.resolve(), args.snapshot.resolve()
git = ['git', '-c', 'safe.directory=' + repo.as_posix(), '-C', str(repo)]

def run(*items):
    return subprocess.check_output(git + list(items))

def tree(ref):
    result = {}
    for row in run('ls-tree', '-r', '-z', ref).split(b'\0'):
        if row:
            header, path = row.split(b'\t', 1)
            mode, kind, oid = header.decode().split()
            result[path.decode()] = (mode, kind, oid)
    return result

sha = run('rev-parse', '--verify', '--end-of-options', args.ref + '^{commit}').decode().strip()
head, baseline = tree(sha), tree('ea3167e7b4751532341fb3df81c72e1861ae2130')
owner_sha = '8f8a08cf593b5a858bf1b907b5c8930bc57c5a71'
owner = tree(owner_sha)
manifest_path = 'docs/d2/v2/MANIFEST.json'
extras = {'docs/d2/INDEX.md', 'AGENTS.md',
          'docs/auditor/OWNER_DIRECTIVES/2026-11-28_NO_SUBAGENTS.md'}
source_pins = {p: owner_sha for p in extras - {'docs/d2/INDEX.md'}}
resume_path = 'docs/auditor/OWNER_DIRECTIVES/2026-11-29_D2-RESUME-01.txt'
resume_source = '64daa4a8ed9c5bb80f74681c426bc3b0b0d2bb2a'
if resume_path in head:
    extras.add(resume_path)
    source_pins[resume_path] = resume_source
    source_pins['AGENTS.md'] = resume_source
if 'CURRENT_D2R1_TASK.md' in head:
    extras.add('CURRENT_D2R1_TASK.md')
    source_pins['CURRENT_D2R1_TASK.md'] = 'cd4096ba08bf4c8bb325a7682feb438eb55160f8'
if 'CURRENT_D2R1_RECOVERY_TASK.md' in head:
    extras.add('CURRENT_D2R1_RECOVERY_TASK.md')
    source_pins['CURRENT_D2R1_RECOVERY_TASK.md'] = 'b32429d07bd99ed9bd5a1184bd885f2258651f5c'
payloads = {p for p in head if p.startswith('docs/d2/v2/') or p in extras} - {manifest_path}
manifest_bytes = (snapshot / manifest_path).read_bytes()
assert manifest_bytes == run('show', sha + ':' + manifest_path)
manifest = json.loads(manifest_bytes)
failures = []
listed = [r['path'] for r in manifest['files']]
if len(listed) != len(set(listed)) or set(listed) != payloads:
    failures.append({'kind': 'MANIFEST_PATH_SET', 'missing': sorted(payloads - set(listed)),
                     'extra': sorted(set(listed) - payloads)})
for row in manifest['files']:
    path = (snapshot / row['path']).resolve()
    if not path.is_relative_to(snapshot) or not path.is_file():
        failures.append({'kind': 'MISSING_OR_UNSAFE_PATH', 'path': row['path']})
        continue
    data = path.read_bytes()
    oid = hashlib.sha1(b'blob ' + str(len(data)).encode() + b'\0' + data).hexdigest()
    actual = (len(data), hashlib.sha256(data).hexdigest(), oid)
    expected = (row['bytes'], row['sha256'], row['git_blob_sha'])
    if actual != expected or head.get(row['path'], ('', '', ''))[2] != oid:
        failures.append({'kind': 'PAYLOAD_BYTES_OR_GIT_BLOB', 'path': row['path']})
for path, identity in baseline.items():
    if head.get(path) != identity:
        failures.append({'kind': 'HISTORICAL_TREE_ENTRY_CHANGED', 'path': path})
unlisted_new = set(head) - set(baseline) - payloads - {manifest_path}
if unlisted_new:
    failures.append({'kind': 'NEW_FILES_OUTSIDE_DELIVERY_SCOPE', 'paths': sorted(unlisted_new)})
for path, source in source_pins.items():
    source_tree = owner if source == owner_sha else tree(source)
    if head.get(path) != source_tree.get(path):
        failures.append({'kind': 'PINNED_SOURCE_CHANGED', 'path': path, 'source_commit': source})
index = json.loads((snapshot / 'docs/d2/v2/MACHINE_READABLE_INDEX.json').read_bytes())
if set(index['files']) != payloads | {manifest_path} or len(index['files']) != len(payloads) + 1:
    failures.append({'kind': 'MACHINE_INDEX_PATH_SET'})
result = {'source_commit': sha, 'source_tree': run('rev-parse', sha + '^{tree}').decode().strip(),
          'checker_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
          'scope': 'EXACT_RAW_GIT_PAYLOADS_AND_HISTORY_MODE_KIND_BLOB',
          'manifest_status': manifest['status'], 'manifest_self_excluded': manifest_path,
          'payloads': len(payloads), 'historical_entries_preserved': len(baseline),
          'owner_directive_source': owner_sha, 'failures': failures,
          'runtime': 'NOT_RUN', 'limits': 'Bytes, path sets, Git modes/kinds/blobs only; no semantic or execution acceptance.'}
args.output.parent.mkdir(parents=True, exist_ok=True)
args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print(json.dumps(result, ensure_ascii=False))
raise SystemExit(bool(failures))
