"""Read-only qualification review/staging. Never launches tests or assigns audit PASS."""
import argparse
from collections import Counter
import hashlib
import importlib.util
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

X = 'c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c'
TREE = 'cf917526c19ab5d30511f0b0923b73cab6dfeb69'
HISTORICAL_X = 'ec2534650b3b61b9c6fa7c281153ac7987bee980'
HISTORICAL_TREE = 'c7b66b4970b93c7e907778cf18e05d4d1dd427c1'
HISTORICAL_D = '88bbec838000f2a39eebfb95d84ad554b3348327'
HISTORICAL_D_TREE = '2933bf22ee78f572cae42579d263d5e9de3740a7'
CORRECTION_PATH = 'crates/runtime/src/secret_resolver/linux/tests.rs'
CORRECTION_BEFORE = 'b88766045d4232c8eaf79beb99513ca66068f317'
CORRECTION_AFTER = '1cb33fdd673f93fdf90ac1aa921851f942ce72f5'
D2 = 'edc8f929ceea476e7a3a269e6417b69d10247f5f'
HERE = 'docs/development/DEV-06/'
PREFIX = HERE + 'evidence/final/'
LEGACY_COUNTS = {'cli': 89, 'audit': 9, 'extra': 31, 'accepted_rust': 209,
                 'dev03_variants': 66, 'dev02_vectors': 151, 'findings': 12,
                 'audit86': 86, 'utc': 106, 'directory': 49, 'path': 35}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def git(repo, *args):
    return subprocess.check_output(['git', '-C', str(repo), *args])


def tree_entries(repo, ref):
    output = {}
    for entry in git(repo, 'ls-tree', '-r', '-z', ref).split(b'\0'):
        if entry:
            metadata, path = entry.split(b'\t', 1)
            mode, kind, oid = metadata.decode().split()
            output[path.decode()] = {'mode': mode, 'type': kind, 'git_blob': oid}
    return output


def verify_source_graph(historical, delivery, source):
    # D is the already published historical delivery, never future D6-prime.
    assert len(historical) == len(source) == 6871
    assert all(delivery.get(path) == metadata for path, metadata in historical.items())
    assert set(source) == set(historical)
    changed = {path for path in historical if source[path] != historical[path]}
    assert changed == {CORRECTION_PATH}
    assert historical[CORRECTION_PATH] == {'mode': '100644', 'type': 'blob', 'git_blob': CORRECTION_BEFORE}
    assert source[CORRECTION_PATH] == {'mode': '100644', 'type': 'blob', 'git_blob': CORRECTION_AFTER}
    return source


def verify_source(repo):
    assert git(repo, 'rev-parse', 'HEAD').decode().strip() == X
    assert git(repo, 'rev-parse', X + '^{tree}').decode().strip() == TREE
    assert git(repo, 'rev-parse', HISTORICAL_X + '^{tree}').decode().strip() == HISTORICAL_TREE
    assert git(repo, 'rev-parse', HISTORICAL_D + '^{tree}').decode().strip() == HISTORICAL_D_TREE
    assert git(repo, 'rev-parse', X + ':docs/d2/v2').decode().strip() == D2
    assert not git(repo, 'status', '--porcelain', '--untracked-files=all')
    historical = tree_entries(repo, HISTORICAL_X)
    delivery = tree_entries(repo, HISTORICAL_D)
    source = tree_entries(repo, X)
    return verify_source_graph(historical, delivery, source)


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def bind_failure_diagnostics(helper, repo):
    # The S5 helper file/algorithm stays byte-identical. Rebind only its exact
    # identity pins, after the full approved test-only source graph is checked.
    verify_source(repo)
    assert (helper.X6, helper.TREE) == (HISTORICAL_X, HISTORICAL_TREE)
    helper.X6, helper.TREE = X, TREE


def allowed_paths(repo):
    paths = json.loads((repo / HERE / 'evidence/artifact_paths.json').read_bytes())['final_paths']
    assert len(paths) == len(set(paths)) == 1435
    relative = []
    for path in paths:
        assert path.startswith(PREFIX)
        short = path.removeprefix(PREFIX)
        parsed = PurePosixPath(short)
        assert short and not parsed.is_absolute() and '..' not in parsed.parts
        assert short == parsed.as_posix()
        relative.append(short)
    return relative


def read_regular(root, relative):
    path = root / relative
    assert path.is_file() and not path.is_symlink()
    assert path.resolve().is_relative_to(root.resolve())
    return path.read_bytes()


def validate_results(repo, output, source):
    result = json.loads(read_regular(output, 'RESULT.json'))
    assert result['status'] == 'S5_DEV06_ENGINEERING_CHECKS_COMPLETE'
    assert (result['source_sha'], result['source_tree'], result['checker_sha']) == (X, TREE, X)
    assert result['production_ready'] is False and result['authority_ports'] == 'UNAVAILABLE'
    assert result['missing_allowlisted_outputs'] == []
    assert result['legacy_counts'] == LEGACY_COUNTS
    assert result['source_entries_verified'] == 6871
    rust = result['rust_tests']
    assert (rust['accepted209_verified'], rust['ordinary_passed'], rust['discovered_total']) == (209, 254, 257)
    requirements = json.loads((repo / HERE / 'evidence/test_requirements.json').read_bytes())
    assert rust['isolated_tests'] == requirements['isolated_tests'] and len(rust['isolated_tests']) == 3
    raw = read_regular(output, 'legacy/regression/logs/workspace_tests.stdout.txt')
    passed = [s.decode() for s in re.findall(rb'^test (\S+) \.\.\. ok$', raw, re.M)]
    assert len(passed) == 254 and Counter(passed) == Counter(rust['ordinary_names'])
    assert not (Counter(requirements['accepted209_tests']) - Counter(passed))
    assert not set(rust['isolated_tests']).intersection(passed)
    source_inputs = json.loads(read_regular(output, 'SOURCE_INPUTS.json'))
    actual = {row['path']: {k: row[k] for k in ('mode', 'type', 'git_blob')} for row in source_inputs}
    assert len(actual) == len(source_inputs) == 6871 and actual == source
    secrets = json.loads(read_regular(output, 'secrets/RESULT.json'))
    assert secrets['status'] == 'REAL_UID10001_RESOLVER_COMPONENT_PASS'
    assert secrets['product_resolver_executed'] is True and secrets['real_ttl_60_seconds'] == 'PASS'
    for filename, name in zip(('resolver.stdout.txt', 'ttl.stdout.txt'), rust['isolated_tests'][:2]):
        data = read_regular(output, 'secrets/' + filename)
        assert re.findall(rb'^test (\S+) \.\.\. ok$', data, re.M) == [name.encode()]
        assert b'test result: ok. 1 passed; 0 failed; 0 ignored;' in data
    startup = json.loads(read_regular(output, 'startup/RESULT.json'))
    assert startup['status'] == 'REAL_INSTALLED_STARTUP_CASES_COMPLETE'
    assert startup['production_ready'] is False
    assert {row['case'] for row in startup['cases']} == {'valid', 'pilot', 'invalid_config', 'invalid_release', 'missing_secret'}
    assert len(startup['cases']) == 5
    for row in startup['cases']:
        assert row['status'] == 'REAL_INSTALLED_STARTUP_CASE_PASS'
        assert row['ready'] is False and row['network_calls'] == row['write_open_attempts'] == 0
        assert row['candidate_executed'] is False and row['sql_executed'] is False
        data = read_regular(output, 'startup/cases/' + row['case'] + '/stdout.txt')
        assert re.findall(rb'^test (\S+) \.\.\. ok$', data, re.M) == [rust['isolated_tests'][2].encode()]
    assert result['isolated_executions'] == {'resolver': 1, 'ttl': 1, 'startup': 5, 'ready': False}
    rows = json.loads(read_regular(output, 'REQUIREMENTS_RESULTS.json'))
    original = json.loads((repo / HERE / 'fixtures/requirements.json').read_bytes())
    assert len(rows) == 35 and {r['id'] for r in rows} == {r['id'] for r in original}
    assert {r['group'] for r in rows} == set('ABCDEFGHIJKLMN')
    assert all(r['actual'] == 'PASS' and not r['missing_bindings'] and r['executed_bindings'] for r in rows)
    for step in result['steps']:
        assert step['actual_exit'] == step['expected_exit'] == 0
        for stream in ('stdout', 'stderr'):
            assert digest(read_regular(output, 'logs/' + step['id'] + '.' + stream + '.txt')) == step[stream + '_sha256']
    return result


def context():
    return {'workflow_sha': os.environ.get('CONTROL_SHA'), 'repository': os.environ.get('GITHUB_REPOSITORY'),
            'run_id': os.environ.get('GITHUB_RUN_ID'), 'run_attempt': os.environ.get('GITHUB_RUN_ATTEMPT'),
            'source': X, 'source_tree': TREE,
            'historical_source': HISTORICAL_X, 'historical_source_tree': HISTORICAL_TREE,
            'historical_delivery_reference': HISTORICAL_D, 'historical_delivery_tree': HISTORICAL_D_TREE,
            'future_delivery': 'NOT_YET_CREATED_NOT_A_PREFLIGHT_INPUT',
            'authorized_test_correction': CORRECTION_PATH,
            'audit_1': 'PENDING_INDEPENDENT_REVIEW', 'audit_2': 'NOT_GRANTED_BY_THIS_WORKFLOW',
            'production_ready': False, 'merge_authorized': False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=['preflight', 'collect'])
    parser.add_argument('--repo', type=Path, required=True)
    parser.add_argument('--stage', type=Path, required=True)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    stage = args.stage.resolve()
    stage.mkdir(parents=True, exist_ok=True)
    if not __debug__:
        raise SystemExit('Assertions must remain enabled')
    record = context()
    record.update(status='INCOMPLETE_REQUIRES_AUDITOR_REVIEW', staged_files={}, missing_files=[], blocked_files=[])
    try:
        assert os.environ.get('GITHUB_ACTIONS') == 'true'
        assert os.environ.get('GITHUB_EVENT_NAME') == 'push'
        assert os.environ.get('GITHUB_REF') == 'refs/heads/auditor/dev06-approved-qualification'
        assert os.environ.get('GITHUB_RUN_ID', '').isdigit()
        assert re.fullmatch('[0-9a-f]{40}', os.environ.get('CONTROL_SHA', ''))
        source = verify_source(args.repo)
        paths = allowed_paths(args.repo)
        if args.mode == 'preflight':
            assert sys.version_info[:2] == (3, 12) and __debug__
            record.update(status='PREFLIGHT_ONLY_NOT_QUALIFIED', source_entries=len(source), allowlisted_outputs=len(paths))
        else:
            assert args.output is not None
            privacy = load_module('x6_privacy', args.repo / HERE / 'evidence/privacy.py')
            patterns = privacy.fixture_patterns(args.repo / HERE / 'fixtures/secret_cases.json')
            # Inspect before publishing or hashing any candidate output. Missing
            # artifacts retain explicit incomplete status, never a successful run.
            for path in paths:
                if not (args.output / path).exists():
                    record['missing_files'].append(path)
                    continue
                data = read_regular(args.output, path)
                try:
                    privacy.inspect(data, patterns)
                except privacy.PrivateOutputBlocked:
                    record['blocked_files'].append(path)
                    continue
                destination = stage / 'evidence' / path
                destination.parent.mkdir(parents=True, exist_ok=True)
                destination.write_bytes(data)
                record['staged_files'][path] = digest(data)
            assert not record['missing_files'] and not record['blocked_files']
            result = validate_results(args.repo, args.output, source)
            assert set(result['output_hashes']) == set(paths) - {'RESULT.json'}
            assert all(record['staged_files'][path] == digest_ for path, digest_ in result['output_hashes'].items())
            record.update(status='REPLAY_CHECKS_COMPLETE_AUDITOR_VERDICT_PENDING', ordinary=254, isolated_tests=3,
                          startup_cases=5, requirement_rows=35, source_entries=6871)
    except Exception as error:
        # Do not echo candidate diagnostics, values, exception text or path data.
        record['failure_class'] = type(error).__name__
    name = 'RUN_CONTEXT.json' if args.mode == 'preflight' else 'REVIEW_MANIFEST.json'
    (stage / name).write_text(json.dumps(record, indent=2) + '\n')
    print(json.dumps({key: record[key] for key in ('status', 'source', 'source_tree')}))
    return int('failure_class' in record)


if __name__ == '__main__':
    raise SystemExit(main())
