"""Offline synthetic Git controls for the documentary applicability checker."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--workspace', type=Path, required=True)
p.add_argument('--output', type=Path, required=True)
a = p.parse_args()
workspace = a.workspace.resolve()
temp = Path(tempfile.mkdtemp(prefix='.d2-applicability-', dir=workspace)).resolve()
assert temp.is_relative_to(workspace)
repo, controls = temp / 'repo', temp / 'controls'
repo.mkdir(); controls.mkdir()
relative_checker = 'docs/d2/v2/evidence/chief/check_delivery_applicability.py'
checker = Path(__file__).with_name('check_delivery_applicability.py')
target = repo / relative_checker
target.parent.mkdir(parents=True)
shutil.copyfile(checker, target)
git = ['git', '-c', 'safe.directory=' + repo.as_posix(), '-c', 'core.autocrlf=false',
       '-c', 'user.name=GENEZIS validation fixture',
       '-c', 'user.email=genezis-validation@users.noreply.github.com', '-C', str(repo)]


def run(*args):
    return subprocess.check_output(git + list(args), stderr=subprocess.STDOUT)


def write(name, value):
    dest = repo / name
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(value, encoding='utf-8', newline='')


def save(message):
    run('add', '-A'); run('commit', '-qm', message)
    return run('rev-parse', 'HEAD').decode().strip()


run('init', '-q')
write('schemas/example.schema.json', '{"type":"integer"}\n')
write('examples/known.json', '1\n')
write('reports/final.md', 'Prior report\n')
write('reports/derived-model.json', '{"expected":true}\n')
binary = b'\x00raw\nnot-a-header blob 999\n\xff\n'
for filename, content in [('opaque.bin', binary), ('duplicate.bin', binary), ('empty.bin', b'')]:
    (repo / 'examples' / filename).write_bytes(content)
source = save('Synthetic source')
inventory = {'checks': [{'id': 'FINITE_EXAMPLE', 'inputs': [relative_checker,
             'schemas/example.schema.json', 'examples/known.json', 'reports/derived-model.json']}],
             'external_dependencies': [{'name': 'Python', 'version': sys.version.split()[0],
                                        'scope': 'test environment, not product'}]}
for filename, content in [('opaque.bin', binary), ('duplicate.bin', binary), ('empty.bin', b'')]:
    inventory['checks'][0]['inputs'].append({'path': 'examples/' + filename,
                                            'sha256': hashlib.sha256(content).hexdigest()})
input_file = controls / 'inputs.json'
input_file.write_text(json.dumps(inventory), encoding='utf-8')
cases = []


def test(name, delivery, allow, expected_success, expected_failure_kind=None):
    spec = controls / (name + '-reports.json')
    spec.write_text(json.dumps({'report_only_paths': allow}), encoding='utf-8')
    output = controls / (name + '-result.json')
    result = subprocess.run([sys.executable, str(checker), '--repo', str(repo),
                            '--source-sha', source, '--delivery-sha', delivery,
                            '--report-paths', str(spec), '--inputs', str(input_file),
                            '--output', str(output)], capture_output=True, text=True)
    assert output.is_file(), (name, result.returncode, result.stderr[-1000:])
    evidence = json.loads(output.read_text(encoding='utf-8'))
    assert (result.returncode == 0) is expected_success, (name, evidence['failures'])
    kinds = sorted({f['kind'] for f in evidence['failures']})
    if expected_failure_kind:
        assert expected_failure_kind in kinds, (name, kinds)
    cases.append({'case': name, 'expected_success': expected_success,
                  'actual_success': result.returncode == 0, 'failure_kinds': kinds})


write('reports/final.md', 'Completed report\n')
report_delivery = save('Synthetic report delivery')
test('report-only', report_delivery, ['reports/final.md'], True)
inventory['checks'][0]['inputs'].append({'path': 'examples/known.json', 'sha256': None})
input_file.write_text(json.dumps(inventory), encoding='utf-8')
test('declared-null-digest-rejected', report_delivery, ['reports/final.md'], False,
     'DECLARED_INPUT_HASH_MISMATCH')
inventory['checks'][0]['inputs'].pop()
input_file.write_text(json.dumps(inventory), encoding='utf-8')
write('schemas/example.schema.json', '{"type":"string"}\n')
test('schema-disguised-as-report', save('Synthetic changed schema'),
     ['reports/final.md', 'schemas/example.schema.json'], False, 'NOT_REPORT_ONLY_PATH')
run('restore', '--source=' + source, '--worktree', '--', 'schemas/example.schema.json')
write('reports/derived-model.json', '{"expected":false}\n')
test('consumed-report-is-input', save('Synthetic changed consumed report'),
     ['reports/final.md', 'reports/derived-model.json'], False, 'REPORT_IS_USED_INPUT')
run('restore', '--source=' + source, '--worktree', '--', 'reports/derived-model.json')
write(relative_checker, checker.read_text(encoding='utf-8') + '\n# synthetic changed dependency\n')
test('checker-disguised-as-report', save('Synthetic changed checker'),
     ['reports/final.md', relative_checker], False,
     'APPLICABILITY_CHECKER_NOT_SAME_TESTED_GIT_INPUT')
report = {'scope': 'OFFLINE_SYNTHETIC_GIT_CONTROLS_ONLY',
          'raw_batch_inputs': 'Binary NUL/newline/header-like bytes, duplicate object and empty blob',
          'checker_sha256': hashlib.sha256(checker.read_bytes()).hexdigest(),
          'cases': cases, 'unexpected_results': 0,
          'source_or_product_runtime': 'NOT_RUN', 'network': 'NOT_USED',
          'fixture_workspace_retained': True,
          'limits': 'Finite controls do not establish that a final input inventory or '
                    'report classification is complete; those require source review.'}
a.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print(json.dumps({'controls': len(cases), 'unexpected_results': 0}))
