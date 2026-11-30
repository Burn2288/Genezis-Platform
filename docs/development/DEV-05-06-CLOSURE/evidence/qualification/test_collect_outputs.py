"""Offline collector validation only: historical engineering D6 data, no CI run."""
from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import unittest
from types import SimpleNamespace
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('collector', HERE / 'collect_outputs.py')
c = importlib.util.module_from_spec(spec)
spec.loader.exec_module(c)
ROOT = HERE.parents[4]
OUTPUT = ROOT / 'docs/development/DEV-06/evidence/final'


class CollectorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.source = c.tree_entries(ROOT, c.HISTORICAL_X)
        cls.result = json.loads((OUTPUT / 'RESULT.json').read_bytes())

    def setUp(self):
        # Legacy fixture validates unchanged result gates, never X6-prime CI.
        fixture = patch.multiple(c, X=c.HISTORICAL_X, TREE=c.HISTORICAL_TREE)
        fixture.start()
        self.addCleanup(fixture.stop)

    def test_existing_engineering_delivery_exercises_positive_validation_only(self):
        result = c.validate_results(ROOT, OUTPUT, self.source)
        self.assertEqual(result['rust_tests']['ordinary_passed'], 254)
        self.assertEqual(len(c.allowed_paths(ROOT)), 1435)

    def reject_modified_result(self, mutate):
        result = deepcopy(self.result)
        mutate(result)
        original = c.read_regular
        def read(root, relative):
            return json.dumps(result).encode() if relative == 'RESULT.json' else original(root, relative)
        with patch.object(c, 'read_regular', side_effect=read):
            with self.assertRaises(AssertionError):
                c.validate_results(ROOT, OUTPUT, self.source)

    def test_all_historical_allowlisted_outputs_remain_guarded_and_hash_bound(self):
        privacy = c.load_module('privacy_positive', ROOT / c.HERE / 'evidence/privacy.py')
        patterns = privacy.fixture_patterns(ROOT / c.HERE / 'fixtures/secret_cases.json')
        paths = c.allowed_paths(ROOT)
        self.assertEqual(set(self.result['output_hashes']), set(paths) - {'RESULT.json'})
        for path in paths:
            data = c.read_regular(OUTPUT, path)
            privacy.inspect(data, patterns)
            if path != 'RESULT.json': self.assertEqual(c.digest(data), self.result['output_hashes'][path])

    def test_source_and_checker_mismatch_refused(self):
        self.reject_modified_result(lambda r: r.update(checker_sha='0' * 40))
        self.reject_modified_result(lambda r: r.update(source_sha='0' * 40))

    def test_incomplete_or_failed_run_refused(self):
        self.reject_modified_result(lambda r: r.update(status='CHANGES_REQUIRED'))
        self.reject_modified_result(lambda r: r.update(missing_allowlisted_outputs=['logs/missing.txt']))
        self.reject_modified_result(lambda r: r['steps'][0].update(actual_exit=1))

    def test_test_inventory_and_legacy_counts_are_enforced(self):
        self.reject_modified_result(lambda r: r['rust_tests'].update(ordinary_passed=253))
        self.reject_modified_result(lambda r: r['rust_tests']['ordinary_names'].pop())
        self.reject_modified_result(lambda r: r['legacy_counts'].update(extra=30))

    def test_implicit_ready_or_authority_success_refused(self):
        self.reject_modified_result(lambda r: r.update(production_ready=True))
        self.reject_modified_result(lambda r: r.update(authority_ports='AVAILABLE'))
        self.reject_modified_result(lambda r: r['isolated_executions'].update(ready=True))

    def test_missing_isolated_or_startup_execution_refused(self):
        self.reject_modified_result(lambda r: r['rust_tests']['isolated_tests'].pop())
        original = c.read_regular
        for broken in ('startup/RESULT.json', 'secrets/ttl.stdout.txt'):
            with self.subTest(broken=broken):
                def read(root, relative):
                    if relative == broken == 'startup/RESULT.json':
                        data = json.loads(original(root, relative)); data['cases'].pop()
                        return json.dumps(data).encode()
                    if relative == broken == 'secrets/ttl.stdout.txt':
                        return b'test result: ok. 0 passed; 0 failed; 1 ignored;'
                    return original(root, relative)
                with patch.object(c, 'read_regular', side_effect=read):
                    with self.assertRaises(AssertionError): c.validate_results(ROOT, OUTPUT, self.source)

    def test_tampered_logs_and_source_manifest_refused(self):
        changed = deepcopy(self.source)
        changed['Cargo.toml']['git_blob'] = '0' * 40
        with self.assertRaises(AssertionError): c.validate_results(ROOT, OUTPUT, changed)
        original = c.read_regular
        def read(root, relative):
            if relative.startswith('logs/'):
                return original(root, relative) + b'altered-log'
            return original(root, relative)
        with patch.object(c, 'read_regular', side_effect=read):
            with self.assertRaises(AssertionError): c.validate_results(ROOT, OUTPUT, self.source)

    def test_unexecuted_requirement_refused(self):
        original = c.read_regular
        def read(root, relative):
            data = original(root, relative)
            if relative == 'REQUIREMENTS_RESULTS.json':
                rows = json.loads(data); rows[0]['actual'] = 'NOT_RUN'
                return json.dumps(rows).encode()
            return data
        with patch.object(c, 'read_regular', side_effect=read):
            with self.assertRaises(AssertionError): c.validate_results(ROOT, OUTPUT, self.source)

    def test_nonallowlisted_paths_and_secret_outputs_refused(self):
        real = Path.read_bytes
        def changed(path):
            data = real(path)
            if path.name == 'artifact_paths.json':
                inventory = json.loads(data)
                inventory['final_paths'][0] = c.PREFIX + '../escape'
                return json.dumps(inventory).encode()
            return data
        with patch.object(Path, 'read_bytes', changed):
            with self.assertRaises(AssertionError): c.allowed_paths(ROOT)
        privacy = c.load_module('privacy_test', ROOT / c.HERE / 'evidence/privacy.py')
        patterns = privacy.fixture_patterns(ROOT / c.HERE / 'fixtures/secret_cases.json')
        with self.assertRaises(privacy.PrivateOutputBlocked):
            privacy.inspect(b'DEV06_S5_PRIVATE_DO_NOT_PUBLISH', patterns)


class CorrectionGraphTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.old = c.tree_entries(ROOT, c.HISTORICAL_X)
        cls.delivery = c.tree_entries(ROOT, c.HISTORICAL_D)
        cls.new = c.tree_entries(ROOT, c.X)

    def test_exact_test_only_delta_needs_no_future_delivery(self):
        self.assertEqual(c.verify_source_graph(self.old, self.delivery, self.new), self.new)
        self.assertEqual(c.context()['future_delivery'], 'NOT_YET_CREATED_NOT_A_PREFLIGHT_INPUT')

    def test_old_source_cannot_pass_as_corrected_source(self):
        with self.assertRaises(AssertionError): c.verify_source_graph(self.old, self.delivery, self.old)

    def test_same_path_wrong_blob_mode_or_kind_denied(self):
        for field, value in [('git_blob','0'*40), ('mode','100755'), ('type','tree')]:
            bad = deepcopy(self.new); bad[c.CORRECTION_PATH][field] = value
            with self.subTest(field=field), self.assertRaises(AssertionError):
                c.verify_source_graph(self.old, self.delivery, bad)

    def test_second_production_or_checker_file_change_denied(self):
        for path in ['Cargo.lock','crates/runtime/src/secret_resolver/linux.rs','docs/development/DEV-06/evidence/run_checks.py']:
            bad = deepcopy(self.new); bad[path]['git_blob'] = '0'*40
            with self.subTest(path=path), self.assertRaises(AssertionError):
                c.verify_source_graph(self.old, self.delivery, bad)

    def test_added_or_removed_source_entry_denied(self):
        for added in [True, False]:
            bad = deepcopy(self.new)
            if added: bad['extra.rs'] = bad['Cargo.toml'].copy()
            else: del bad['Cargo.toml']
            with self.subTest(added=added), self.assertRaises(AssertionError):
                c.verify_source_graph(self.old, self.delivery, bad)

    def test_historical_delivery_must_preserve_historical_source(self):
        bad = deepcopy(self.delivery); bad[c.CORRECTION_PATH] = self.new[c.CORRECTION_PATH]
        with self.assertRaises(AssertionError): c.verify_source_graph(self.old, bad, self.new)

    def test_old_delivery_outputs_cannot_claim_corrected_qualification(self):
        with self.assertRaises(AssertionError): c.validate_results(ROOT, OUTPUT, self.new)

    def test_diagnostics_binding_changes_only_identity_pins_after_gate(self):
        marker = object()
        helper = SimpleNamespace(X6=c.HISTORICAL_X, TREE=c.HISTORICAL_TREE, algorithm=marker)
        with patch.object(c, 'verify_source', return_value=self.new) as gate:
            c.bind_failure_diagnostics(helper, ROOT)
            gate.assert_called_once_with(ROOT)
        self.assertEqual((helper.X6, helper.TREE), (c.X, c.TREE))
        self.assertIs(helper.algorithm, marker)

    def test_failed_identity_gate_does_not_rebind_diagnostics(self):
        helper = SimpleNamespace(X6=c.HISTORICAL_X, TREE=c.HISTORICAL_TREE)
        with patch.object(c, 'verify_source', side_effect=AssertionError):
            with self.assertRaises(AssertionError): c.bind_failure_diagnostics(helper, ROOT)
        self.assertEqual((helper.X6,helper.TREE), (c.HISTORICAL_X,c.HISTORICAL_TREE))

    def test_unexpected_helper_identity_is_not_silently_overridden(self):
        helper = SimpleNamespace(X6='0'*40, TREE='0'*40)
        with patch.object(c, 'verify_source', return_value=self.new):
            with self.assertRaises(AssertionError): c.bind_failure_diagnostics(helper, ROOT)


if __name__ == '__main__':
    unittest.main(verbosity=2)
