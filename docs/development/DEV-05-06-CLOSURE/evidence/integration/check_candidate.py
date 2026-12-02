"""Read-only closure candidate/evidence verification. Never merges or launches CI.

Engineering preservation is distinct from independent verdicts and owner approval.
Raw fixture/secret values are never written into this report.
"""
import argparse
from collections import Counter
from datetime import datetime, timezone
import hashlib
import importlib.util
import json
import re
from pathlib import Path
import subprocess
import sys

sys.dont_write_bytecode = True
D6 = '88bbec838000f2a39eebfb95d84ad554b3348327'
X6 = 'ec2534650b3b61b9c6fa7c281153ac7987bee980'
X6_TREE = 'c7b66b4970b93c7e907778cf18e05d4d1dd427c1'
D6_TREE = '2933bf22ee78f572cae42579d263d5e9de3740a7'
X5 = '5a80dd16efa837bbdf9c073a362a269621fbea07'
D5 = '389691da75e27c15cf8dd07607af4fa87228184c'
D2 = 'edc8f929ceea476e7a3a269e6417b69d10247f5f'
CLOSURE = 'docs/development/DEV-05-06-CLOSURE/'
FINAL = 'docs/development/DEV-06/evidence/final/'
EXPECTED_DOCS = {
    'S1': CLOSURE + 'GIT_INTEGRITY.json',
    'S2': CLOSURE + 'DEV_06_QUALIFICATION.md',
    'S2_workflow': '.github/workflows/dev06-independent-qualification.yml',
    'S2_preparation': CLOSURE + 'evidence/qualification/PREPARATION_RESULT.json',
    'S3_summary': CLOSURE + 'evidence/contract-checks/SUMMARY.json',
    'S3': CLOSURE + 'CONTRACT_CHECKS.md',
    'S4': CLOSURE + 'AUDIT_SCOPE_MATRIX.md',
    'S4_handoff': CLOSURE + 'SECOND_AUDIT_HANDOFF.md',
    'S5': CLOSURE + 'MERGE_CANDIDATE.md',
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


class Git:
    def __init__(self, repo):
        self.repo = repo
        self.cache = {}

    def run(self, *args):
        return subprocess.check_output(['git', '-C', str(self.repo), *args])

    def commit(self, ref):
        return self.run('rev-parse', '--verify', ref + '^{commit}').decode().strip()

    def tree_id(self, ref):
        return self.run('rev-parse', ref + '^{tree}').decode().strip()

    def tree(self, ref):
        entries = {}
        for raw in self.run('ls-tree', '-r', '-z', ref).split(b'\0'):
            if not raw:
                continue
            metadata, path = raw.split(b'\t', 1)
            mode, kind, oid = metadata.decode().split()
            entries[path.decode()] = {'mode': mode, 'type': kind, 'oid': oid}
        return entries

    def ancestor(self, first, second):
        ran = subprocess.run(['git', '-C', str(self.repo), 'merge-base', '--is-ancestor', first, second], capture_output=True)
        assert ran.returncode in (0, 1), 'invalid ancestry query'
        return ran.returncode == 0

    def load(self, entries, paths):
        ids = sorted({entries[path]['oid'] for path in paths} - self.cache.keys())
        # Bounded batches avoid retaining the complete historical evidence tree
        # in a second stdout allocation. Content stays private in checker memory.
        for start in range(0, len(ids), 128):
            batch = ids[start:start + 128]
            output = subprocess.check_output(
                ['git', '-C', str(self.repo), 'cat-file', '--batch'], input=('\n'.join(batch) + '\n').encode())
            position = 0
            for expected in batch:
                end = output.index(b'\n', position)
                oid, kind, length = output[position:end].decode().split()
                assert oid == expected and kind == 'blob'
                size = int(length)
                data = output[end + 1:end + 1 + size]
                assert output[end + 1 + size:end + 2 + size] == b'\n'
                self.cache[oid] = data
                position = end + size + 2
            assert position == len(output)

    def content(self, entries, path):
        self.load(entries, [path])
        return self.cache[entries[path]['oid']]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, required=True)
    parser.add_argument('--candidate', required=True)
    parser.add_argument('--main-sha', required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--stream-refs', type=Path)
    args = parser.parse_args()
    repo = args.repo.resolve()
    git = Git(repo)
    candidate = git.commit(args.candidate)
    base_main = git.commit(args.main_sha)
    candidate_tree = git.tree_id(candidate)
    assert git.tree_id(X6) == X6_TREE and git.tree_id(D6) == D6_TREE
    assert git.tree_id(X5) == '598886ef1082480deccf4d12d28f6a618ec309e7'
    assert git.tree_id(D5) == '15083acc704246c55178cdd431717f327f0c01e1'
    assert git.ancestor(D6, candidate), 'candidate does not descend from D6'
    assert git.ancestor(X6, D6) and git.ancestor(D5, X6) and git.ancestor(X5, D5)
    main_before = git.run('ls-remote', 'origin', 'refs/heads/main').decode().split()[0]
    assert main_before == base_main, 'bound current main has moved; refresh candidate review'
    merge_base = git.run('merge-base', base_main, candidate).decode().strip()
    assert merge_base == base_main, 'current main is not an ancestor; Chief must resolve integration'
    dirty = git.run('status', '--porcelain', '--untracked-files=all')
    assert not dirty, 'commit source work before checking candidate; worktree must be clean'
    source = git.tree(X6)
    delivery = git.tree(D6)
    inspected = git.tree(candidate)
    assert git.run('rev-parse', candidate + ':docs/d2/v2').decode().strip() == D2
    for path, entry in delivery.items():
        assert inspected.get(path) == entry, 'D6 source/evidence entry changed: ' + path
    for path, entry in source.items():
        assert delivery.get(path) == entry, 'qualified X6 entry changed in D6: ' + path
    additions = sorted(set(inspected) - set(delivery))
    assert all(path.startswith(CLOSURE) or path == '.github/workflows/dev06-independent-qualification.yml'
               for path in additions), 'non-closure candidate addition'
    assert all(entry['type'] == 'blob' and entry['mode'] in ('100644', '100755') for entry in inspected.values()), 'unexpected tree object'
    git.load(source, source)
    source_manifest = json.loads(git.content(delivery, FINAL + 'SOURCE_INPUTS.json'))
    assert len(source_manifest) == len(source) == 6871
    assert {row['path'] for row in source_manifest} == set(source)
    for row in source_manifest:
        entry = source[row['path']]
        assert row['git_blob'] == entry['oid'] and row['mode'] == entry['mode'] and row['type'] == entry['type']
        assert row['sha256'] == digest(git.cache[entry['oid']]), 'qualified source SHA256 mismatch'
    result = json.loads(git.content(delivery, FINAL + 'RESULT.json'))
    assert result['status'] == 'S5_DEV06_ENGINEERING_CHECKS_COMPLETE'
    assert result['source_sha'] == X6 and result['source_tree'] == X6_TREE
    assert result['missing_allowlisted_outputs'] == []
    assert result['source_entries_verified'] == 6871
    assert result['rust_tests']['ordinary_passed'] == 254 and result['rust_tests']['discovered_total'] == 257
    assert result['rust_tests']['accepted209_verified'] == 209
    assert result['isolated_executions'] == {'resolver': 1, 'ttl': 1, 'startup': 5, 'ready': False}
    accepted = json.loads(git.content(source, 'docs/development/DEV-06/evidence/test_requirements.json'))['accepted209_tests']
    assert not (Counter(accepted) - Counter(result['rust_tests']['ordinary_names']))
    assert result['legacy_counts'] == {'cli': 89, 'audit': 9, 'extra': 31, 'accepted_rust': 209, 'dev03_variants': 66,
                                      'dev02_vectors': 151, 'findings': 12, 'audit86': 86, 'utc': 106, 'directory': 49, 'path': 35}
    assert result['production_ready'] is False and result['authority_ports'] == 'UNAVAILABLE'
    allow = json.loads(git.content(source, 'docs/development/DEV-06/evidence/artifact_paths.json'))['final_paths']
    assert len(allow) == len(set(allow)) == 1435
    assert len(result['output_hashes']) == 1434
    assert set(result['output_hashes']) == {path.removeprefix(FINAL) for path in allow if path != FINAL + 'RESULT.json'}
    git.load(delivery, allow)
    # The established source guard inspects artifact bytes; only original source
    # fixture bytes are read here. No resolved values or their hashes are output.
    privacy_path = repo / 'docs/development/DEV-06/evidence/privacy.py'
    assert privacy_path.read_bytes() == git.content(source, 'docs/development/DEV-06/evidence/privacy.py')
    spec = importlib.util.spec_from_file_location('dev06_closure_privacy', privacy_path)
    privacy = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(privacy)
    fixture_path = repo / 'docs/development/DEV-06/fixtures/secret_cases.json'
    assert fixture_path.read_bytes() == git.content(source, 'docs/development/DEV-06/fixtures/secret_cases.json')
    patterns = privacy.fixture_patterns(fixture_path)
    artifact_checks = []
    for path in allow:
        data = git.cache[delivery[path]['oid']]
        privacy.inspect(data, patterns)
        relative = path.removeprefix(FINAL)
        if relative != 'RESULT.json':
            assert digest(data) == result['output_hashes'][relative], 'evidence SHA256 mismatch: ' + relative
        assert inspected[path] == delivery[path]
        artifact_checks.append({'path': path, 'mode': delivery[path]['mode'], 'blob': delivery[path]['oid'], 'sha256': digest(data)})
    rows = json.loads(git.content(delivery, FINAL + 'REQUIREMENTS_RESULTS.json'))
    assert len(rows) == 35 and {row['group'] for row in rows} == set('ABCDEFGHIJKLMN')
    assert all(row['actual'] == 'PASS' and not row['missing_bindings'] for row in rows)
    for row in rows:
        assert all(FINAL + path in allow for path in row['evidence']), 'missing requirement evidence binding'
    main_after = git.run('ls-remote', 'origin', 'refs/heads/main').decode().split()[0]
    assert main_after == main_before, 'main moved during verification'
    streams = {}
    refs = json.loads(args.stream_refs.read_bytes()) if args.stream_refs else {}
    for stream, path in EXPECTED_DOCS.items():
        streams[stream] = {'required_path': path, 'present_in_candidate': path in inspected,
                           'status': 'INTEGRATED_DOCUMENT_PRESENT_NOT_AUDITOR_VERDICT' if path in inspected else 'PENDING_CHIEF_INTEGRATION'}
    for stream, ref in refs.items():
        sha = git.commit(ref)
        published = git.tree(sha)
        prefixes = {
            'S1': [CLOSURE+'GIT_INTEGRITY.json', CLOSURE+'evidence/git/'],
            'S2': [CLOSURE+'DEV_06_QUALIFICATION.md', CLOSURE+'evidence/qualification/', '.github/workflows/dev06-independent-qualification.yml'],
            'S3': [CLOSURE+'CONTRACT_CHECKS.md', CLOSURE+'evidence/contract-checks/'],
            'S4': [CLOSURE+'AUDIT_SCOPE_MATRIX.md', CLOSURE+'SECOND_AUDIT_HANDOFF.md', CLOSURE+'evidence/audit-scope/'],
        }.get(stream, [])
        payload = [path for path in published if any(path == prefix or path.startswith(prefix) for prefix in prefixes)]
        missing_or_changed = [path for path in payload if inspected.get(path) != published[path]]
        streams.setdefault(stream, {}).update({'source_sha': sha, 'source_tree': git.tree_id(sha),
            'ancestor_of_candidate': git.ancestor(sha, candidate), 'owned_payload_entries': len(payload),
            'owned_payload_missing_or_changed': missing_or_changed,
            'source_payload_preserved': bool(payload) and not missing_or_changed})
    integrated_reports = {}
    redaction_review={'status':'PENDING_S3_PRIVACY_REVIEW'}
    if EXPECTED_DOCS['S1'] in inspected:
        integrity = json.loads(git.content(inspected, EXPECTED_DOCS['S1']))
        assert integrity['all_x_to_d_preserved'] and integrity['all_d2_preserved']
        assert integrity['main'] == base_main and integrity['main_tree'] == git.tree_id(base_main)
        assert len(integrity['packages']) == 6
        for package in integrity['packages']:
            assert git.tree_id(package['source']) == package['source_tree']
            assert git.tree_id(package['delivery']) == package['delivery_tree']
            assert git.ancestor(package['source'], package['delivery'])
            assert git.ancestor(package['delivery'], candidate)
            assert package['changed_or_missing_source_entries'] == []
            assert package['frozen_d2_source'] == package['frozen_d2_delivery'] == D2
        for path, expected in integrity['evidence_sha256'].items():
            assert digest(git.content(inspected, CLOSURE + path)) == expected, 'S1 report hash mismatch'
        integrated_reports['S1'] = {'package_anchors_verified': 6, 'artifact_hashes_verified': len(integrity['evidence_sha256']),
                                    'original_snapshot': integrity['snapshot_candidate'],
                                    'original_snapshot_is_final_candidate': integrity['candidate_is_final_merge_candidate'],
                                    'scope': 'Git evidence verified, not independent auditor acceptance'}
    if EXPECTED_DOCS['S2_workflow'] in inspected:
        workflow = git.content(inspected, EXPECTED_DOCS['S2_workflow']).decode()
        assert re.search(r'^on:\n  workflow_dispatch:\npermissions:\n  contents: read\n', workflow, re.M)
        assert X6 in workflow and X6_TREE in workflow and D6 in workflow
        assert all(re.fullmatch(r'[0-9a-f]{40}', value) for value in re.findall(r'uses: [^@\s]+@([^\s]+)', workflow))
        expected = json.loads(git.content(inspected, CLOSURE+'evidence/qualification/EXPECTED_ARTIFACTS.json'))
        assert expected['source'] == {'commit':X6,'tree':X6_TREE}
        assert expected['expected'] == {'ordinary':254,'accepted_preserved':209,'new_ordinary':45,'discovered':257,
            'isolated':3,'startup':5,'criteria':35,'source_entries':6871,'allowlisted_artifacts':1435,'output_hashes_excluding_result':1434}
        assert expected['audit_verdict_granted'] is False and expected['merge_authorized'] is False
        integrated_reports['S2'] = {'status':'WORKFLOW_PREPARED_NOT_EXECUTED', 'source_pinned': X6,
            'workflow_sha256':digest(workflow.encode()), 'trigger':'workflow_dispatch_only',
            'hosting_blocker':'auditor-approved workflow must exist on hosting default branch; main remains unchanged'}
        if EXPECTED_DOCS['S2_preparation'] in inspected:
            prep = json.loads(git.content(inspected, EXPECTED_DOCS['S2_preparation']))
            assert prep['status']=='PREPARED_FOR_INDEPENDENT_AUDITOR_REVIEW_AND_DISPATCH'
            assert prep['workflow_executed_by_S2'] is False and prep['audit_verdict_granted'] is False
            assert all(check['exit']==0 for check in prep['checks'])
            for path, expected_hash in prep['source_sha256'].items():
                assert digest(git.content(inspected,path))==expected_hash, 'S2 source hash mismatch'
            for path, expected_hash in prep['evidence_sha256'].items():
                assert digest(git.content(inspected,CLOSURE+'evidence/qualification/'+path))==expected_hash, 'S2 evidence hash mismatch'
            integrated_reports['S2'].update({'preparation_source':prep['source'], 'source_hashes_verified':len(prep['source_sha256']),
                'evidence_hashes_verified':len(prep['evidence_sha256']), 'offline_checks_only':True})
    if EXPECTED_DOCS['S3_summary'] in inspected:
        prefix = CLOSURE+'evidence/contract-checks/'
        summary = json.loads(git.content(inspected,EXPECTED_DOCS['S3_summary']))
        assert summary['status']=='TARGETED_ENGINEERING_CHECKS_COMPLETE'
        assert summary['candidate_X6']==X6 and summary['candidate_tree']==X6_TREE
        assert summary['completed']==summary['contract_groups']==14
        assert summary['product_discrepancies_reproduced']==0
        assert git.tree_id(summary['probe_source'])==summary['probe_tree']
        probe_tree = git.tree(summary['probe_source'])
        for path in ['build.rs','src/main.rs','src/snapshot_probe.rs']:
            assert probe_tree[prefix+path]==inspected[prefix+path], 'S3 probe source changed'
        probe_source = git.content(inspected,prefix+'src/main.rs').decode()
        source_patterns = set(patterns)
        # Original synthetic comparison literals only, never resolved material.
        for value in re.findall(r'\.expose\(\|v\|\s*v\s*==\s*"((?:\\.|[^"\\])*)"',probe_source):
            try: raw=json.loads('"'+value+'"').encode()
            except ValueError: continue
            if raw: source_patterns.add(raw)
        from s3_privacy_review import verify_redaction
        redaction_review=verify_redaction(git,inspected,prefix,source_patterns)
        for path, expected_hash in summary['artifact_sha256'].items():
            data=git.content(inspected,prefix+path)
            if path.endswith(('.stdout','.stderr')):privacy.inspect(data,source_patterns)
            assert digest(data)==expected_hash, 'S3 artifact hash mismatch'
        actual=json.loads(git.content(inspected,prefix+'results/RESULT.json'))
        assert actual['status']=='ENGINEERING_PROBES_COMPLETE' and actual['not_audit2'] is True
        assert actual['source']==X6 and actual['tree']==X6_TREE
        assert all(command['exit']==0 for command in actual['commands'])
        for path, oid in summary['candidate_input_objects'].items():
            assert git.run('rev-parse',X6+':'+path).decode().strip()==oid
            assert git.run('rev-parse',candidate+':'+path).decode().strip()==oid
        assert summary['snapshot_tests']['passed']==3 and summary['snapshot_tests']['failed']==0
        before=next(row['elapsed_ms'] for row in summary['real_file_controls'] if row['id']=='TTL_OBSERVATION_BEFORE')
        after=next(row['elapsed_ms'] for row in summary['real_file_controls'] if row['id']=='TTL_OBSERVATION_AFTER')
        assert before<60000<=after
        assert all(row['result']=='PASS' for key in ['public_controls','real_file_controls','service_uid_debug_controls']
                   for row in summary[key] if 'result' in row)
        integrated_reports['S3']={'contract_groups':14,'product_discrepancies_reproduced':0,
            'artifact_hashes_verified':len(summary['artifact_sha256']), 'commands_with_exit0':len(actual['commands']),
            'probe_source':summary['probe_source'], 'probe_tree':summary['probe_tree'],
            'TTL_observations_ms':{'before':before,'after':after}, 'snapshot_mechanism_tests':3,
            'independent_audit':False, 'historical_infrastructure_failure_not_counted_as_product_failure':True,
            'privacy_followup':redaction_review}
    ledger_path=CLOSURE+'evidence/audit-scope/SCOPE_LEDGER.json'
    if ledger_path in inspected:
        ledger=json.loads(git.content(inspected,ledger_path))
        assert ledger['kind']=='ENGINEERING_AUDIT_PREPARATION_NOT_A_VERDICT'
        assert ledger['base_delivery']==D6 and ledger['base_tree']==D6_TREE
        assert ledger['qualified_source']==X6 and ledger['source_tree']==X6_TREE
        assert ledger['frozen_D2_subtree']==D2 and ledger['candidate_product_uncovered_paths']==[]
        assert len(ledger['packages'])==6
        for row in ledger['normative_inputs']:
            entry=inspected[row['path']]
            assert entry['mode']==row['mode'] and entry['type']==row['type'] and entry['oid']==row['blob']
            assert digest(git.content(inspected,row['path']))==row['sha256'], 'S4 normative hash mismatch'
        verdict_refs=0
        for package in ledger['packages']:
            assert git.tree_id(package['source'])==package['source_tree']
            assert git.tree_id(package['delivery'])==package['delivery_tree']
            if 'report_blob' in package:
                path=package['audit_1_report']
                assert inspected[path]['oid']==package['report_blob']
                assert digest(git.content(inspected,path))==package['report_sha256'], 'S4 historical verdict hash mismatch'
                verdict_refs+=1
        task=ledger['closure_task']
        assert inspected[task['path']]['oid']==task['blob'] and digest(git.content(inspected,task['path']))==task['sha256']
        integrated_reports['S4']={'kind':ledger['kind'],'packages':6,'normative_hashes_verified':len(ledger['normative_inputs']),
            'historical_verdict_refs_verified':verdict_refs,'audit2_status':ledger['audit_2'],
            'final_candidate_in_original_scope_ledger':ledger['merge_candidate'], 'not_an_independent_verdict':True}
    all_streams = all(row['present_in_candidate'] for row in streams.values() if 'present_in_candidate' in row)
    source_payloads_complete=all(row.get('source_payload_preserved',False) for key,row in streams.items() if key in refs)
    ready_for_chief=all_streams and source_payloads_complete and all(key in integrated_reports for key in ['S1','S2','S3','S4'])
    report = {
        'status': 'READY_FOR_FINAL_AUDIT_AND_MERGE_REVIEW' if ready_for_chief else 'TECHNICAL_PRESERVATION_VERIFIED_FINAL_REVIEW_PENDING',
        'observed_utc': datetime.now(timezone.utc).isoformat(),
        'candidate': {'sha': candidate, 'tree': candidate_tree, 'base_delivery': D6, 'closure_additions': additions,
                      'tree_entries': len(inspected), 'composition_manifest': 'CANDIDATE_FILES.json', 'main_delta': 'DELTA_MAIN.json'},
        'main': {'sha': base_main, 'tree': git.tree_id(base_main), 'observed_remote_before': main_before,
                 'observed_remote_after': main_after, 'merge_base': merge_base, 'updated': False},
        'checks': {'D6_ancestor': True, 'main_ancestor': True, 'qualified_source_entries_SHA256_verified': len(source_manifest),
                   'all_D6_entries_preserved': len(delivery), 'D2_subtree': D2, 'artifacts_verified': 1435,
                   'raw_output_hashes_verified': 1434, 'requirements_PASS': 35, 'old_Rust_preserved': 209,
                   'new_ordinary_Rust_preserved': 45, 'isolated_test_names': 3, 'startup_cases': 5,
                   'known_synthetic_private_material_absent_in_published_artifacts': True,
                   'inspected_worktree_clean': True, 'legacy_regressions_preserved': result['legacy_counts']},
        'stream_inputs': streams,
        'integrated_stream_reports_verified': integrated_reports,
        'all_stream_documents_present': all_streams,
        'all_pinned_stream_payloads_preserved':source_payloads_complete,
        'ready_for_chief_draft_pr_preparation':ready_for_chief,
        'merge_allowed': False,
        'required_authoritative_gates': {'GATE_02': 'PENDING_AUDITOR_APPROVED_INDEPENDENT_QUALIFICATION_EXECUTION',
                                         'GATE_03': 'REQUIRES_ACTUAL_AUDIT_1_DEV06_PASS',
                                         'GATE_04': 'REQUIRES_INDEPENDENT_AUDIT_2_ALL_INCLUDED_SCOPE_PASS',
                                         'GATE_05': 'REQUIRES_FINAL_CANDIDATE_AND_BOTH_AUDIT_APPLICABILITY_REVIEW',
                                         'GATE_06': 'REQUIRES_OWNER_APPROVAL_OF_EXACT_FINAL_CANDIDATE',
                                         'GATE_07': 'NOT_PERFORMED'},
        'audit_status_at_D6_historical_only': json.loads(git.content(delivery, 'docs/development/DEV-06/RESULT.json')),
        'no_new_product_tests_run': True, 'no_workflow_launched': True, 'no_auditor_launched': True,
        'production_ready': False, 'achieved_level': 'NONE',
        'checker_sha256': digest(Path(__file__).read_bytes()),
        'artifact_checks': artifact_checks,
    }
    applicability = {
        'status': 'ENGINEERING_EVIDENCE_APPLIES_BY_EXACT_SOURCE_AND_ARTIFACT_IDENTITY',
        'qualified_source': X6, 'qualified_source_tree': X6_TREE, 'qualified_delivery': D6, 'qualified_delivery_tree': D6_TREE,
        'inspected_candidate': candidate, 'inspected_candidate_tree': candidate_tree,
        'source_identity': 'all6871 original source blob/mode/type and SHA256 preserved',
        'evidence_identity': 'all1435 artifacts preserved;1434 raw artifact hashes plus RESULT blob checked',
        'scope': 'existing DEV01-DEV06 engineering qualification; no new test execution or independent audit verdict',
        'DEV05_audit1_reference': 'docs/auditor/DEV-05-REAUDIT-2026-11-30/FINAL_AUDITOR_VERDICT.md',
        'DEV06_audit1': 'NOT_CONFIRMED_BY_THIS_ENGINEERING_CHECK',
        'audit2': 'NOT_CONFIRMED_BY_THIS_ENGINEERING_CHECK',
        'final_owner_approval': 'NOT_GRANTED_BY_THIS_CHECKER',
        'main_binding': base_main,
        'refresh_required_if': ['main HEAD changes', 'qualified source/evidence changes',
                                'closure final candidate changes: rerun binding and document review',
                                'auditor verdicts arrive: Chief must bind each actual verdict to final candidate'],
        'privacy_finding':redaction_review,
        'technical_readiness':'READY_FOR_FINAL_AUDIT_AND_MERGE_REVIEW' if ready_for_chief else 'PENDING_INTEGRATION',
        'pending_gates':['GATE-02','GATE-03','GATE-04','GATE-06'],
        'merge_allowed': False,
    }
    body = f'''DEV-01–DEV-06 integration candidate preserves the qualified configuration runtime and its accepted prior packages. Closure additions contain review evidence. Independent qualification workflow present: `{EXPECTED_DOCS['S2_workflow'] in inspected}`. Product code and frozen D2 remain unchanged from D6.

Technical status: {report['status']}. S3 reporting privacy correction is verified; the edited build-log copy is explicitly labelled and is not raw evidence. Original probe executions and all product inputs are unchanged.

Draft only. GATE-02 independent qualification execution is pending auditor review/dispatch. Actual merge requires DEV06 audit1 PASS, an independently identified second auditor's positive verdict for all included DEV01–DEV06 scope, applicability review of both verdicts, and owner approval of the exact final candidate. This engineering check grants none of those permissions.

- Base main: `{base_main}` / tree `{git.tree_id(base_main)}`.
- Inspected candidate: `{candidate}` / tree `{candidate_tree}`.
- DEV06 source X: `{X6}` / tree `{X6_TREE}`.
- DEV06 delivery D6: `{D6}` / tree `{D6_TREE}`.
- Preserved qualification:254 ordinary Rust tests (209 accepted+45 new),3 isolated tests,5 installed-startup cases,35 A–N rows,89+9+31 CLI/probe controls and66/35/151/12/86/106/49 regressions.
- Preserved evidence:1435 artifacts;1434 raw output hashes;6871 qualified source entries. No rerun or auditor launch by S5.
- S1/S2/S3/S4 report verification: `{sorted(integrated_reports)}`. S3 has14 completed targeted groups; S2 is workflow preparation, not an independent run.
- Stream document integration complete: `{all_streams}`. Pinned stream payloads preserved: `{source_payloads_complete}`. Ready for Chief Draft PR preparation: `{ready_for_chief}`. Chief must integrate this S5 source/report delivery into the closure branch and pin the actual PR head. Refresh the binding if further content changes; a report-only delivery remains distinct from the inspected source SHA.

Evidence: `docs/development/DEV-05-06-CLOSURE/evidence/integration/`. Engineering applicability concerns source/evidence identity; independent audit applicability remains a separate required review. No production READY or whole-product FUNCTIONAL_TEST is claimed. DEV07 is outside this PR. No main update was performed.
'''
    out = args.output.resolve()
    assert not out.exists(), 'fresh output required'
    out.mkdir(parents=True)
    delta = []
    main_entries = git.tree(base_main)
    for path in sorted(set(inspected) | set(main_entries)):
        old, new = main_entries.get(path), inspected.get(path)
        if old != new:
            delta.append({'path': path, 'status': 'ADDED' if old is None else 'REMOVED' if new is None else 'MODIFIED',
                          'main_entry': old, 'candidate_entry': new})
    composition = [{'path': path, **entry} for path, entry in sorted(inspected.items())]
    files = {'CANDIDATE_CHECKS.json': (json.dumps(report, indent=2) + '\n').encode(),
             'EVIDENCE_APPLICABILITY.json': (json.dumps(applicability, indent=2) + '\n').encode(),
             'DRAFT_PR_BODY.md': body.encode(),
             'CANDIDATE_FILES.json': (json.dumps(composition, indent=2) + '\n').encode(),
             'DELTA_MAIN.json': (json.dumps(delta, indent=2) + '\n').encode()}
    for name, data in files.items():
        privacy.persist_checked(out / name, data, patterns)
    (out / 'SHA256SUMS.json').write_text(json.dumps({name: digest(data) for name, data in files.items()}, indent=2) + '\n')
    print(json.dumps({'status': report['status'], 'candidate': candidate, 'main': base_main,
                      'source_entries': 6871, 'artifacts': 1435, 'all_stream_documents_present': all_streams, 'merge_allowed': False}))


if __name__ == '__main__':
    main()
