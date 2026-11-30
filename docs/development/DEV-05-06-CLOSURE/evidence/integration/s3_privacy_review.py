"""Verify explicit S3 reporting-only correction without exposing fixture values."""
import hashlib
import json


def verify_redaction(git, entries, prefix, forbidden):
    manifest_path=prefix+'REDACTION_MANIFEST.json'
    manifest=json.loads(git.content(entries,manifest_path))
    assert manifest['kind']=='EXPLICIT_REDACTED_EVIDENCE_COPY'
    assert prefix+manifest['original_path'] not in entries, 'unsafe raw copy still in current candidate'
    original_tree=git.tree(manifest['original_commit'])
    original=git.content(original_tree,prefix+manifest['original_path'])
    assert len(original)==manifest['original_bytes']
    assert hashlib.sha256(original).hexdigest()==manifest['original_sha256'], 'original log digest mismatch'
    lines=original.splitlines(keepends=True)
    for number in manifest['redacted_original_line_numbers']:
        assert 1<=number<=len(lines)
        lines[number-1]=manifest['marker'].encode()+b'\n'
    expected=b'# REDACTED EVIDENCE COPY; not raw subprocess bytes. See REDACTION_MANIFEST.json.\n'+b''.join(lines)
    redacted=git.content(entries,prefix+manifest['redacted_path'])
    assert redacted==expected, 'redaction differs beyond declared lines and explicit header'
    assert hashlib.sha256(redacted).hexdigest()==manifest['redacted_sha256']
    assert not any(value and value in redacted for value in forbidden), 'fixture value remains in edited copy'
    original_result=json.loads(git.content(original_tree,prefix+'results/RESULT.json'))
    current_result=json.loads(git.content(entries,prefix+'results/RESULT.json'))
    for field in ('source','tree','commands','status','not_audit2','harness'):
        assert current_result[field]==original_result[field], 'original execution record altered'
    preserved=0
    for name in original_result['artifacts']:
        if 'results/'+name==manifest['original_path']:continue
        path=prefix+'results/'+name
        assert entries[path]==original_tree[path], 'unrelated original artifact changed'
        preserved+=1
    checks=json.loads(git.content(entries,prefix+'privacy-followup/CHECKS.json'))
    assert checks['guard_tests']=={'exit':0,'passed':3} and checks['safe_build']['exit']==0
    assert checks['privacy_runner_source']==manifest['privacy_runner_source']
    assert git.tree_id(checks['privacy_runner_source'])==checks['privacy_runner_tree']
    runner_tree=git.tree(checks['privacy_runner_source'])
    for name in ('run.py','privacy.py','privacy_test.py','setup.sh'):
        assert entries[prefix+name]==runner_tree[prefix+name], 'privacy runner source changed'
    for name in ('build.stdout','build.stderr','guard-tests.stdout','guard-tests.stderr'):
        data=git.content(entries,prefix+'privacy-followup/'+name)
        assert not any(value and value in data for value in forbidden), 'fixture value in privacy follow-up output'
    guard_log=git.content(entries,prefix+'privacy-followup/guard-tests.stderr')
    assert b'Ran 3 tests' in guard_log and b'OK' in guard_log
    return {'status':'CLOSURE-S5-PRIVACY-01_CLOSED_REPORTING_FIX_VERIFIED',
            'manifest':manifest_path,'original_commit':manifest['original_commit'],
            'original_log_sha256':manifest['original_sha256'],'redacted_log_sha256':manifest['redacted_sha256'],
            'redacted_copy_is_not_raw':True,'exact_declared_line_replacement_verified':True,
            'unsafe_raw_path_absent_from_current_tree':True,'original_execution_records_unchanged':True,
            'unrelated_original_artifacts_preserved':preserved,'guard_tests_passed':3,
            'safe_build_exit':0,'privacy_runner_source':checks['privacy_runner_source'],
            'product_requalification_performed':False,'fixture_values_or_value_hashes_emitted':False}
