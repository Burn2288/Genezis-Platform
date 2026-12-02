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

BINDING = json.loads(Path(__file__).with_name('r2_source_binding.json').read_bytes())
X, TREE = BINDING['source'], BINDING['tree']
HISTORICAL_X, HISTORICAL_TREE = BINDING['baseline'], BINDING['baseline_tree']
HISTORICAL_D, HISTORICAL_D_TREE = BINDING['historical_delivery'], BINDING['historical_delivery_tree']
SOURCE_ENTRIES, OUTPUT_COUNT = BINDING['source_entries'], BINDING['output_count']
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
    # Only the historical qualified baseline/delivery and reviewed exact R2
    # delta are inputs. Future D6-doubleprime does not yet exist.
    assert len(historical) == BINDING['baseline_entries'] == 6871
    assert len(source) == SOURCE_ENTRIES == 6878
    assert all(delivery.get(path) == metadata for path, metadata in historical.items())
    delta = {path: {'before': historical.get(path), 'after': source.get(path)}
             for path in set(historical) | set(source) if historical.get(path) != source.get(path)}
    assert delta == BINDING['delta'] and len(delta) == 18
    assert sum(row['before'] is None for row in delta.values()) == 7
    assert all(row['after'] is not None for row in delta.values())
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
    assert (helper.X6, helper.TREE) == ('ec2534650b3b61b9c6fa7c281153ac7987bee980', 'c7b66b4970b93c7e907778cf18e05d4d1dd427c1')
    helper.X6, helper.TREE = X, TREE


def allowed_paths(repo):
    paths = json.loads((repo / HERE / 'evidence/artifact_paths.json').read_bytes())['final_paths']
    assert len(paths) == len(set(paths)) == OUTPUT_COUNT == 1737
    previous = json.loads(git(repo, 'show', HISTORICAL_X + ':' + HERE + 'evidence/artifact_paths.json'))['final_paths']
    assert len(previous) == BINDING['baseline_output_count'] == 1435 and set(previous) <= set(paths)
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


def qualified_baseline(repo):
    raw = git(repo, 'show', HISTORICAL_D + ':' + BINDING['historical254_raw_path'])
    assert digest(raw) == BINDING['historical254_raw_sha256']
    names = [name.decode() for name in re.findall(rb'^test (\S+) \.\.\. ok$', raw, re.M)]
    old = json.loads(git(repo, 'show', HISTORICAL_D + ':' + PREFIX + 'RESULT.json'))
    assert old['status'] == 'S5_DEV06_ENGINEERING_CHECKS_COMPLETE'
    assert (old['source_sha'], old['source_tree']) == (HISTORICAL_X, HISTORICAL_TREE)
    assert len(names) == 254 and Counter(names) == Counter(old['rust_tests']['ordinary_names'])
    key = BINDING['historical254_raw_path'].removeprefix(PREFIX)
    assert old['output_hashes'][key] == digest(raw)
    requirements = json.loads(git(repo, 'show', HISTORICAL_X + ':' + HERE + 'evidence/test_requirements.json'))
    assert len(requirements['accepted209_tests']) == 209
    return names, requirements


def validate_inventory(repo, output, result):
    rust = result['rust_tests']
    requirements = json.loads((repo / HERE / 'evidence/test_requirements.json').read_bytes())
    prior, original = qualified_baseline(repo)
    assert requirements['r2_expected_inventory'] == {'ordinary': 257, 'discovered': 262, 'isolated_names': 5}
    assert Counter(requirements['historical254_tests']) == Counter(prior)
    assert Counter(requirements['accepted209_tests']) == Counter(original['accepted209_tests'])
    assert requirements['isolated_tests'] == original['isolated_tests'] and len(original['isolated_tests']) == 3
    assert (rust['accepted209_verified'], rust['ordinary_passed'], rust['discovered_total']) == (209, 257, 262)
    assert rust['isolated_tests'] == requirements['isolated_tests']
    assert rust['r2_isolated_tests'] == requirements['r2_isolated_tests']
    assert rust['r2_isolated_tests'] == {
        'dev06_r2_release_binding': 'dev06_r2_a201_real_installed_release_deployment_binding',
        'dev06_r2_secret_port': 'dev06_r2_a2_02_t01_t08_real_mounted_secret_port'}
    isolated = rust['isolated_tests'] + list(rust['r2_isolated_tests'].values())
    assert len(isolated) == len(set(isolated)) == 5
    raw = read_regular(output, 'legacy/regression/logs/workspace_tests.stdout.txt')
    passed = [name.decode() for name in re.findall(rb'^test (\S+) \.\.\. ok$', raw, re.M)]
    discovered = re.findall(r'^(\S+): test$', read_regular(output, 'logs/test_inventory.stdout.txt').decode(), re.M)
    assert len(passed) == 257 and Counter(passed) == Counter(rust['ordinary_names'])
    assert len(discovered) == 262 and all(Counter(discovered)[name] == 1 for name in isolated)
    assert Counter(discovered) - Counter(isolated) == Counter(passed)
    assert not (Counter(prior) - Counter(passed))
    assert not (Counter(original['accepted209_tests']) - Counter(passed))
    assert not set(isolated).intersection(passed)
    return rust, requirements


def validate_r2_cases(repo, output):
    from decimal import Decimal
    contract = json.loads((repo / HERE / 'evidence/r2_contract.json').read_bytes())
    result = json.loads(read_regular(output, 'r2/RESULT.json'))
    assert result['status'] == 'R2_REAL_INSTALLED_ACCEPTANCE_COMPLETE' and result['production_ready'] is False
    cases = {(row['group'], row['case']): row for row in result['cases']}
    expected = {('A201', name) for name in contract['A201']['cases']} | {('A202', 'lifecycle')}
    assert len(result['cases']) == len(cases) == len(expected) == 10 and set(cases) == expected
    markers_expected = [
        'PREFLIGHT','PREFLIGHT_B_VALID','PREFLIGHT_B_MISSING','PREFLIGHT_END',
        'T01_A_E1_RESOLVE','T01_REVOKE_1_TO_2','T02_B_VALID_BEGIN','T02_B_VALID_END',
        'T03_OLD_EPOCH_AFTER_B','T04_B_MISSING_BEGIN','T04_B_MISSING_END','T05_A_E2_RESOLVE',
        'T06_CACHE_INITIAL','T06_CACHE_HIT_BEGIN','T06_CACHE_HIT_END','T06_CACHE_EXPIRED_BEGIN',
        'T06_CACHE_EXPIRED_END','T06_ORDINARY_VERSION_2','T07_RECOVERY_VERSION_2',
        'T07_VERSION_1_CACHE_ISOLATION','T07_E3_REVOKE_RELOAD_BOTH_TYPES','T08_NO_PUBLICATION',
        'COMPLETE_A2_02_T01_T08']
    for (group, case), row in cases.items():
        assert row['status'] == 'R2_REAL_INSTALLED_CASE_PASS' and row['ready'] is False
        assert row['uid'] == 0 and row['secret_file_uid'] == 10001 and row['readonly_roots'] is True
        assert row['exec_calls'] == 1 and row['network_calls'] == row['write_open_attempts'] == 0
        assert row['candidate_executed'] is False
        base = 'r2/cases/' + group + '-' + case + '/'
        stdout = read_regular(output, base + 'stdout.txt')
        stderr = read_regular(output, base + 'stderr.txt').decode()
        trace = read_regular(output, base + 'syscalls.txt').decode()
        test_name = contract[group]['test'].encode()
        assert re.findall(rb'^test (\S+) \.\.\. ', stdout, re.M) == [test_name]
        assert b'test result: ok. 1 passed; 0 failed; 0 ignored;' in stdout
        assert len(re.findall(r'\bexecve(?:at)?\(', trace)) == 1
        calls = set(re.findall(r'^(?:\d+\s+)?(?:\d+\.\d+\s+)?([a-zA-Z0-9_]+)\(', trace, re.M))
        assert not calls & {'socket','socketpair','connect','bind','listen','accept','accept4',
                            'sendto','sendmsg','recvfrom','recvmsg','fork','vfork','mkdir','mkdirat',
                            'unlink','unlinkat','rename','renameat','chmod','chown','truncate','link','symlink'}
        assert not re.search(r'\b(?:open|openat|openat2)\(.*\b(?:O_WRONLY|O_RDWR|O_CREAT|O_TRUNC)\b', trace)
        for line in trace.splitlines():
            if re.search(r'\bclone(?:3)?\(', line): assert 'CLONE_THREAD' in line
        if group == 'A201':
            prepared = case in ('matched','exact_whitespace')
            assert (contract['A201']['root'].lstrip('/') in trace) == prepared
            assert contract['A202']['root_b'].lstrip('/') not in trace
            values = [json.loads(match[0]) for match in re.finditer(rb'\{[^\r\n]*\}', stdout)]
            assert values == [{'case': case, 'config_valid': True, 'standalone_release_valid': not case.startswith(('invalid_','expired_')), 'prepared': prepared, 'ready': False}]
            assert 'etc/genezis/release-verifier/context.json' in trace
        else:
            pairs = re.findall(r'R2_SECRET_PORT_PHASE=(\w+) unix_ns=(\d+)', stderr)
            assert [name for name, _ in pairs] == markers_expected
            markers = {name: int(ns) for name, ns in pairs}
            assert list(markers.values()) == sorted(markers.values())
            def section(begin, end):
                low, high = markers[begin]//1000-1, (markers[end]+999)//1000+1
                lines = []
                for line in trace.splitlines():
                    match = re.match(r'^(?:\d+\s+)?(\d+\.\d+)\s+', line)
                    if match and low <= int(Decimal(match[1])*1000000) <= high: lines.append(line)
                return '\n'.join(lines)
            root_b = contract['A202']['root_b'].lstrip('/')
            assert root_b in section('PREFLIGHT_B_VALID','PREFLIGHT_B_MISSING')
            for start, end in [('T02_B_VALID_BEGIN','T02_B_VALID_END'),('T04_B_MISSING_BEGIN','T04_B_MISSING_END')]:
                assert root_b not in section(start, end)
            assert not re.search(r'\bopenat2?\(.*(?:R2_ordinary|R2_recovery)', section('T06_CACHE_HIT_BEGIN','T06_CACHE_HIT_END'))
            assert markers['T06_CACHE_EXPIRED_BEGIN'] - markers['T06_CACHE_INITIAL'] >= 60_000_000_000
            assert markers['T06_CACHE_EXPIRED_BEGIN'] - markers['T06_CACHE_HIT_BEGIN'] < 60_000_000_000
            assert 'R2_ordinary' in section('T06_CACHE_EXPIRED_BEGIN','T06_CACHE_EXPIRED_END')
            assert re.search(r'R2_ordinary/2', section('T06_ORDINARY_VERSION_2','T07_RECOVERY_VERSION_2'))
            assert re.search(r'profiles/R2_recovery/2', section('T07_RECOVERY_VERSION_2','T07_VERSION_1_CACHE_ISOLATION'))
    return result


def validate_r2(repo, output, legacy):
    assert legacy == LEGACY_COUNTS
    result = validate_r2_cases(repo, output)
    evaluator = load_module('pinned_r2_acceptance', repo / HERE / 'evidence/r2_acceptance.py')
    expected_rows = evaluator.evaluate_r2(result, legacy)
    rows = json.loads(read_regular(output, 'R2_ACCEPTANCE_RESULTS.json'))
    assert len(rows) == 14 and rows == expected_rows
    assert {row['id'] for row in rows} == {'A2-01-T%02d' % i for i in range(1,7)} | {'A2-02-T%02d' % i for i in range(1,9)}
    assert all(row['actual'] == 'PASS' and row['executed_bindings'] and row['ready'] is False for row in rows)
    return rows


def validate_results(repo, output, source):
    result = json.loads(read_regular(output, 'RESULT.json'))
    assert result['status'] == 'S5_DEV06_ENGINEERING_CHECKS_COMPLETE'
    assert (result['source_sha'], result['source_tree'], result['checker_sha']) == (X, TREE, X)
    assert result['production_ready'] is False and result['authority_ports'] == 'UNAVAILABLE'
    assert result['missing_allowlisted_outputs'] == []
    assert result['legacy_counts'] == LEGACY_COUNTS
    assert result['source_entries_verified'] == SOURCE_ENTRIES
    rust, requirements = validate_inventory(repo, output, result)
    source_inputs = json.loads(read_regular(output, 'SOURCE_INPUTS.json'))
    actual = {row['path']: {k: row[k] for k in ('mode', 'type', 'git_blob')} for row in source_inputs}
    assert len(actual) == len(source_inputs) == SOURCE_ENTRIES and actual == source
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
    evaluator = load_module('pinned_original_matrix', repo / HERE / 'evidence/qualification_matrix.py')
    expected_rows = evaluator.evaluate(repo / HERE / 'fixtures/requirements.json', rust['ordinary_names'] +
        ['PRIVACY_GUARD','ALL209_AND_DISCOVERED_TESTS','LEGACY_COUNTS','SOURCE_TREE_VERIFIED'], startup, secrets)
    assert rows == expected_rows
    validate_r2(repo, output, result['legacy_counts'])
    assert result['r2_acceptance'] == {'cases': 10, 'rows': 14, 'actual': 'PASS', 'ready': False}
    expected_steps = ['signing_versions','legacy','test_inventory','integration_binary','real_secrets',
                      'startup_clock','startup_material','startup','r2_binary_release','r2_binary_secret',
                      'r2_material','r2_acceptance','privacy_guard']
    assert Counter(step['id'] for step in result['steps']) == Counter(expected_steps)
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
            'approved_delta_paths': sorted(BINDING['delta']),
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
            record.update(status='REPLAY_CHECKS_COMPLETE_AUDITOR_VERDICT_PENDING', ordinary=257, isolated_tests=5,
                          startup_cases=5, requirement_rows=35, source_entries=SOURCE_ENTRIES,
                          r2_cases=10, r2_requirement_rows=14)
    except Exception as error:
        # Do not echo candidate diagnostics, values, exception text or path data.
        record['failure_class'] = type(error).__name__
    name = 'RUN_CONTEXT.json' if args.mode == 'preflight' else 'REVIEW_MANIFEST.json'
    (stage / name).write_text(json.dumps(record, indent=2) + '\n')
    print(json.dumps({key: record[key] for key in ('status', 'source', 'source_tree')}))
    return int('failure_class' in record)


if __name__ == '__main__':
    raise SystemExit(main())
