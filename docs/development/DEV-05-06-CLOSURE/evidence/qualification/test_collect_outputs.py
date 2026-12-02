"""Offline R2 control tests. In-memory PASS lines are unit fixtures, never CI evidence.
Actual focused native outputs are read only; no runtime/CI runner is executed.
"""
from copy import deepcopy
from collections import Counter
from decimal import Decimal
import importlib.util
import json
from pathlib import Path
import re
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import os

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('r2_collector', HERE / 'collect_outputs.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
ROOT = HERE.parents[4]
XROOT = Path(os.environ.get('R2_CONTROL_SOURCE', '/tmp/genezis-dev06-r2-x-s2'))
EVIDENCE = Path(os.environ.get('R2_CONTROL_EVIDENCE', '/tmp/genezis-dev06-r2-s5-evidence'))
FOCUSED = EVIDENCE / 'docs/development/DEV-06/CORRECTION-R2/evidence/stream-5/focused'

assert c.git(EVIDENCE, 'rev-parse', 'HEAD').decode().strip() == '15f76fd7a3c750ee21c31fe6a05267f219c1d753'


class SourceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.old = c.tree_entries(ROOT, c.HISTORICAL_X)
        cls.delivery = c.tree_entries(ROOT, c.HISTORICAL_D)
        cls.new = c.tree_entries(ROOT, c.X)

    def test_exact_source_graph_and_real_checkout(self):
        self.assertEqual(c.verify_source_graph(self.old, self.delivery, self.new), self.new)
        self.assertEqual(len(c.verify_source(XROOT)), 6878)
        self.assertEqual(c.context()['future_delivery'], 'NOT_YET_CREATED_NOT_A_PREFLIGHT_INPUT')

    def test_qualified_baseline_is_254_raw_successes(self):
        names, requirements = c.qualified_baseline(ROOT)
        self.assertEqual(len(names), 254); self.assertEqual(len(requirements['accepted209_tests']), 209)

    def test_historical_delivery_or_source_changes_reject(self):
        bad = deepcopy(self.delivery); bad['Cargo.toml']['git_blob'] = '0'*40
        with self.assertRaises(AssertionError): c.verify_source_graph(self.old, bad, self.new)
        with self.assertRaises(AssertionError): c.verify_source_graph(self.old, self.delivery, self.old)

    def test_wrong_blob_mode_type_or_added_path_reject(self):
        for path, key, value in [('Cargo.lock','git_blob','0'*40),
                                 ('crates/runtime/src/secret_resolver/linux.rs','mode','100755'),
                                 ('crates/runtime/src/config_snapshot/lifecycle.rs','type','tree')]:
            bad = deepcopy(self.new); bad[path][key] = value
            with self.subTest(path=path), self.assertRaises(AssertionError): c.verify_source_graph(self.old,self.delivery,bad)
        bad=deepcopy(self.new); bad['extra.rs']=bad['Cargo.toml'].copy()
        with self.assertRaises(AssertionError): c.verify_source_graph(self.old,self.delivery,bad)

    def test_approved_added_path_must_not_disappear(self):
        bad=deepcopy(self.new);del bad['crates/runtime/tests/dev06_r2_release_binding.rs']
        with self.assertRaises(AssertionError): c.verify_source_graph(self.old,self.delivery,bad)

    def test_output_inventory_is_1737_preserving_original_1435(self):
        paths=c.allowed_paths(XROOT);self.assertEqual(len(paths),1737)
        self.assertIn('R2_ACCEPTANCE_RESULTS.json',paths)
        self.assertFalse(any('/target/' in p or '/tools/' in p or p == 'r2-material.json' for p in paths))
        # Inherited startup-material is public signed fixture input, not a resolved secret.

    def test_diagnostics_binding_preserves_original_helper_algorithm(self):
        helper=SimpleNamespace(X6='ec2534650b3b61b9c6fa7c281153ac7987bee980',TREE='c7b66b4970b93c7e907778cf18e05d4d1dd427c1',algorithm=object())
        algorithm=helper.algorithm;c.bind_failure_diagnostics(helper,XROOT)
        self.assertEqual((helper.X6,helper.TREE),(c.X,c.TREE));self.assertIs(helper.algorithm,algorithm)

    def test_diagnostics_binding_fails_before_rebind_on_source_error(self):
        helper=SimpleNamespace(X6='ec2534650b3b61b9c6fa7c281153ac7987bee980',TREE='c7b66b4970b93c7e907778cf18e05d4d1dd427c1')
        old=helper.X6
        with patch.object(c,'verify_source',side_effect=AssertionError):
            with self.assertRaises(AssertionError):c.bind_failure_diagnostics(helper,XROOT)
        self.assertEqual(helper.X6,old)

    def test_unexpected_helper_pins_reject(self):
        with self.assertRaises(AssertionError):c.bind_failure_diagnostics(SimpleNamespace(X6='0'*40,TREE='0'*40),XROOT)


class InventoryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.requirements=json.loads((XROOT/c.HERE/'evidence/test_requirements.json').read_bytes())
        cls.listing=(EVIDENCE/'docs/development/DEV-06/CORRECTION-R2/evidence/stream-5/actual-inventory.stdout').read_bytes()
        all_names=re.findall(r'^(\S+): test$',cls.listing.decode(),re.M)
        cls.isolated=cls.requirements['isolated_tests']+list(cls.requirements['r2_isolated_tests'].values())
        cls.names=list((Counter(all_names)-Counter(cls.isolated)).elements())
        assert len(cls.names)==257

    def fixture(self):
        result={'rust_tests':{'accepted209_verified':209,'ordinary_passed':257,'discovered_total':262,
            'isolated_tests':self.requirements['isolated_tests'],'r2_isolated_tests':self.requirements['r2_isolated_tests'],
            'ordinary_names':self.names.copy()}}
        # Explicit UNIT-ONLY simulated raw lines, never persisted as run evidence.
        data={'legacy/regression/logs/workspace_tests.stdout.txt':''.join('test '+n+' ... ok\n'for n in self.names).encode(),
              'logs/test_inventory.stdout.txt':self.listing}
        return result,data

    def check(self,result,data):
        original=c.read_regular
        with patch.object(c,'read_regular',side_effect=lambda root,p:data[p] if p in data else original(root,p)):
            return c.validate_inventory(XROOT,FOCUSED,result)

    def test_validator_positive_uses_actual_inventory_with_unit_raw_fixture(self):
        self.check(*self.fixture())

    def test_same_total_cannot_replace_historical_name_or_multiplicity(self):
        result,data=self.fixture();old,_=c.qualified_baseline(ROOT)
        missing=old[0];names=self.names.copy();names.remove(missing);names.append('unit_only_replacement')
        result['rust_tests']['ordinary_names']=names
        data['legacy/regression/logs/workspace_tests.stdout.txt']=''.join('test '+n+' ... ok\n'for n in names).encode()
        data['logs/test_inventory.stdout.txt']=''.join(n+': test\n'for n in names+self.isolated).encode()
        with self.assertRaises(AssertionError):self.check(result,data)

    def test_missing_new_ignored_name_or_raw_pass_fails(self):
        result,data=self.fixture();result['rust_tests']['r2_isolated_tests']={}
        with self.assertRaises(AssertionError):self.check(result,data)
        result,data=self.fixture();data['legacy/regression/logs/workspace_tests.stdout.txt']=b''
        with self.assertRaises(AssertionError):self.check(result,data)

    def test_isolated_names_cannot_count_as_ordinary(self):
        result,data=self.fixture();result['rust_tests']['ordinary_names'][0]=self.isolated[0]
        with self.assertRaises(AssertionError):self.check(result,data)

    def test_forged_test_denominators_reject(self):
        for field in ['accepted209_verified','ordinary_passed','discovered_total']:
            result,data=self.fixture();result['rust_tests'][field]-=1
            with self.subTest(field=field),self.assertRaises(AssertionError):self.check(result,data)


class NativeEvidenceTests(unittest.TestCase):
    def mutated(self,path,transform,call=None):
        read=c.read_regular
        def changed(root,p):
            data=read(root,p);return transform(data)if p==path else data
        with patch.object(c,'read_regular',side_effect=changed):
            with self.assertRaises((AssertionError,FileNotFoundError)): (call or (lambda:c.validate_r2_cases(XROOT,FOCUSED)))()

    def test_real_native_ten_case_and_raw_phase_evidence(self):
        self.assertEqual(len(c.validate_r2_cases(XROOT,FOCUSED)['cases']),10)

    def test_missing_or_failed_case_rejects(self):
        def drop(data):
            r=json.loads(data);r['cases'].pop();return json.dumps(r).encode()
        self.mutated('r2/RESULT.json',drop)
        def fail(data):
            r=json.loads(data);r['cases'][0]['ready']=True;return json.dumps(r).encode()
        self.mutated('r2/RESULT.json',fail)

    def test_mismatch_secret_open_or_missing_positive_open_rejects(self):
        self.mutated('r2/cases/A201-mismatch/syscalls.txt',lambda d:d+b'\n1 1.000000 openat2(3, "run/genezis-r2/secrets-a", {flags=O_PATH}, 24) = 4\n')
        self.mutated('r2/cases/A201-matched/syscalls.txt',lambda d:b'\n'.join(line for line in d.splitlines()if b'run/genezis-r2/secrets-a'not in line))

    def test_failed_or_unexecuted_native_test_rejects(self):
        self.mutated('r2/cases/A201-expired_matched/stdout.txt',lambda d:d.replace(b'1 passed; 0 failed; 0 ignored',b'0 passed; 0 failed; 1 ignored'))

    def test_A202_forbidden_B_open_in_each_rejected_phase_rejects(self):
        path='r2/cases/A202-lifecycle/'
        markers=dict((name,int(ns))for name,ns in re.findall(r'R2_SECRET_PORT_PHASE=(\w+) unix_ns=(\d+)',c.read_regular(FOCUSED,path+'stderr.txt').decode()))
        for start,end in [('T02_B_VALID_BEGIN','T02_B_VALID_END'),('T04_B_MISSING_BEGIN','T04_B_MISSING_END')]:
            when=(Decimal(markers[start])+Decimal(markers[end]))/Decimal(2_000_000_000)
            line=f'\n1 {when:.6f} openat2(3, "run/genezis-r2/secrets-b", {{flags=O_PATH}}, 24) = 4\n'.encode()
            with self.subTest(start=start):self.mutated(path+'syscalls.txt',lambda d:d+line)

    def test_A202_missing_phase_or_too_short_TTL_rejects(self):
        self.mutated('r2/cases/A202-lifecycle/stderr.txt',lambda d:d.replace(b'T03_OLD_EPOCH_AFTER_B',b'WRONG_PHASE'))
        def shorten(data):
            text=data.decode();initial=int(re.search(r'T06_CACHE_INITIAL unix_ns=(\d+)',text)[1]);text=re.sub(r'(T06_CACHE_EXPIRED_BEGIN unix_ns=)\d+',lambda m:m[1]+str(initial+40_000_000_000),text);return text.encode()
        self.mutated('r2/cases/A202-lifecycle/stderr.txt',shorten)

    def test_extra_exec_network_or_write_rejects(self):
        for line in [b'\n1 1.000000 socket(AF_INET, SOCK_STREAM, 0) = 4\n',b'\n1 1.000000 openat(3, "x", O_WRONLY) = 4\n',b'\n1 1.000000 execve("x", [], []) = 0\n']:
            with self.subTest(line=line):self.mutated('r2/cases/A201-matched/syscalls.txt',lambda d:d+line)

    def test_focused_evidence_cannot_claim_T06_or_full_qualification(self):
        with self.assertRaises((AssertionError,FileNotFoundError)):c.validate_r2(XROOT,FOCUSED,c.LEGACY_COUNTS)
        with self.assertRaises(AssertionError):c.validate_results(XROOT,FOCUSED,c.tree_entries(ROOT,c.X))

    def test_privacy_guard_blocks_R2_marker_before_artifact_write(self):
        privacy=c.load_module('r2_privacy_unit',XROOT/c.HERE/'evidence/privacy.py')
        patterns=privacy.fixture_patterns(XROOT/c.HERE/'fixtures/secret_cases.json')
        with self.assertRaises(privacy.PrivateOutputBlocked):privacy.inspect(b'DEV06_S5_PRIVATE_R2_SYNTHETIC',patterns)


if __name__=='__main__':unittest.main(verbosity=2)
