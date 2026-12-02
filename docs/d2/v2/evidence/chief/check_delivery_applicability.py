"""Prove Git-input applicability from a tested source to a report-only delivery.

No product/runtime imports. Report classifications and the input inventory require
human review; this checker does not infer semantic coverage or installed packages.
"""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import subprocess

p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--repo', type=Path, required=True)
p.add_argument('--source-sha', required=True)
p.add_argument('--delivery-sha', required=True)
p.add_argument('--report-paths', type=Path, required=True,
               help='JSON object with explicit report_only_paths; no wildcards')
p.add_argument('--inputs', type=Path, required=True,
               help='JSON object: checks[{id,inputs:[path|{path,sha256}]}], external_dependencies')
p.add_argument('--output', type=Path, required=True)
a = p.parse_args()
repo = a.repo.resolve()
git = ['git', '-c', 'safe.directory=' + repo.as_posix(), '-C', str(repo)]


def run(*args):
    return subprocess.check_output(git + list(args))


def commit(ref):
    return run('rev-parse', '--verify', '--end-of-options', ref + '^{commit}').decode().strip()


def tree(ref):
    result = {}
    for row in run('ls-tree', '-r', '-z', ref).split(b'\0'):
        if row:
            header, rawpath = row.split(b'\t', 1)
            result[rawpath.decode()] = tuple(header.decode().split())
    return result


def path(value):
    q = PurePosixPath(value)
    if (not value or '\\' in value or q.is_absolute() or
            any(x in value for x in '*?[') or
            any(x in ('', '.', '..') for x in value.split('/')) or ':' in value):
        raise ValueError('Not an explicit repository path: ' + value)
    return q.as_posix()


source, delivery = commit(a.source_sha), commit(a.delivery_sha)
before, after = tree(source), tree(delivery)
failures = []
if subprocess.run(git + ['merge-base', '--is-ancestor', source, delivery],
                  capture_output=True).returncode:
    failures.append({'kind': 'SOURCE_NOT_ANCESTOR'})
report_spec = json.loads(a.report_paths.read_text(encoding='utf-8-sig'))
declared_reports = [path(x) for x in report_spec['report_only_paths']]
if len(declared_reports) != len(set(declared_reports)):
    failures.append({'kind': 'DUPLICATE_REPORT_CLASSIFICATION'})
reports = set(declared_reports)
for item in sorted(reports):
    parts = PurePosixPath(item).parts
    if (PurePosixPath(item).suffix not in ('.md', '.json', '.csv', '.txt') or
            'schemas' in parts or 'examples' in parts or 'checks' in parts or
            item.endswith('.schema.json') or PurePosixPath(item).name == 'AGENTS.md' or
            '/OWNER_DIRECTIVES/' in item):
        failures.append({'kind': 'NOT_REPORT_ONLY_PATH', 'path': item})

inventory = json.loads(a.inputs.read_text(encoding='utf-8-sig'))
checks = inventory['checks']
if not checks or len({c['id'] for c in checks}) != len(checks):
    failures.append({'kind': 'MISSING_OR_DUPLICATE_CHECK_IDS'})
input_paths = set()
observations = []
pending = []
for check in checks:
    if not check['inputs']:
        failures.append({'kind': 'EMPTY_CHECK_INPUT_SET', 'check': check['id']})
    for item in check['inputs']:
        row = {'path': item} if isinstance(item, str) else item
        name = path(row['path'])
        input_paths.add(name)
        if name in reports:
            failures.append({'kind': 'REPORT_IS_USED_INPUT', 'check': check['id'], 'path': name})
        if name not in before or before.get(name) != after.get(name):
            failures.append({'kind': 'CHECK_INPUT_CHANGED_OR_MISSING', 'check': check['id'], 'path': name})
            continue
        mode, kind, oid = before[name]
        if kind != 'blob':
            failures.append({'kind': 'UNSUPPORTED_INPUT_KIND', 'path': name})
            continue
        pending.append((check['id'], name, mode, oid, 'sha256' in row, row.get('sha256')))

# One raw batch avoids a native Git process per input, especially on Windows.
# Framing uses byte lengths, so embedded newlines/NUL and empty blobs are safe.
oids = sorted({row[3] for row in pending})
digests = {}
if oids:
    payload = subprocess.run(git + ['cat-file', '--batch'],
                             input=('\n'.join(oids) + '\n').encode('ascii'),
                             capture_output=True, check=True).stdout
    cursor = 0
    for oid in oids:
        end = payload.index(b'\n', cursor)
        header = payload[cursor:end].split()
        if len(header) != 3 or header[0].decode('ascii') != oid or header[1] != b'blob':
            raise ValueError('Unexpected raw Git batch header')
        size = int(header[2])
        start = end + 1
        stop = start + size
        if size < 0 or stop >= len(payload) or payload[stop:stop + 1] != b'\n':
            raise ValueError('Truncated raw Git blob')
        digests[oid] = hashlib.sha256(payload[start:stop]).hexdigest()
        cursor = stop + 1
    if cursor != len(payload):
        raise ValueError('Unexpected trailing raw Git batch data')
for check_id, name, mode, oid, has_expected, expected in pending:
    digest = digests[oid]
    if has_expected and expected != digest:
        failures.append({'kind': 'DECLARED_INPUT_HASH_MISMATCH', 'path': name})
    observations.append({'check': check_id, 'path': name,
                         'mode': mode, 'git_blob': oid, 'sha256': digest})

changed = sorted(k for k in set(before) | set(after) if before.get(k) != after.get(k))
for name in changed:
    if name not in reports:
        failures.append({'kind': 'UNCLASSIFIED_DELIVERY_CHANGE', 'path': name})
    if name not in after or after[name][1] != 'blob' or after[name][0] not in ('100644', '100755'):
        failures.append({'kind': 'REPORT_DELETED_OR_NONREGULAR', 'path': name})
checker_path = 'docs/d2/v2/evidence/chief/check_delivery_applicability.py'
checker_hash = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
if (checker_path not in before or before.get(checker_path) != after.get(checker_path) or
        hashlib.sha256(run('cat-file', 'blob', before[checker_path][2])).hexdigest() != checker_hash):
    failures.append({'kind': 'APPLICABILITY_CHECKER_NOT_SAME_TESTED_GIT_INPUT'})

result = {'result': 'NOT_APPLICABLE' if failures else 'APPLICABLE_WITHIN_DECLARED_SCOPE',
          'source_sha': source, 'delivery_sha': delivery,
          'source_tree': run('rev-parse', source + '^{tree}').decode().strip(),
          'delivery_tree': run('rev-parse', delivery + '^{tree}').decode().strip(),
          'checker_sha256': checker_hash,
          'report_classification_sha256': hashlib.sha256(a.report_paths.read_bytes()).hexdigest(),
          'input_inventory_sha256': hashlib.sha256(a.inputs.read_bytes()).hexdigest(),
          'changes': changed, 'report_only_paths': sorted(reports),
          'unique_declared_inputs': len(input_paths), 'checked_inputs': observations,
          'nonreport_repository_entries_unchanged': all(
              before.get(k) == after.get(k) for k in set(before) | set(after) if k not in reports),
          'external_dependencies': inventory.get('external_dependencies', []),
          'failures': failures, 'runtime': 'NOT_RUN',
          'limits': 'Whole-Git non-report entry equality plus declared input hashes. '
                    'Does not establish completeness of semantic review, truth of report-only '
                    'classification, external-package immutability or independent acceptance. '
                    'Generated fixtures and consumed reports are inputs and must be frozen in source.'}
a.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print(json.dumps({k: result[k] for k in ('result', 'source_sha', 'delivery_sha',
                                      'unique_declared_inputs', 'nonreport_repository_entries_unchanged')},
                 ensure_ascii=False))
raise SystemExit(bool(failures))
