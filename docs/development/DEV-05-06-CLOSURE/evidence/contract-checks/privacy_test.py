import pathlib
import tempfile
import unittest
from privacy import EvidencePrivacyError, check_output, fixture_values

class PrivacyTests(unittest.TestCase):
    def test_guard_precedes_any_output_file(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            with self.assertRaises(EvidencePrivacyError) as caught:
                check_output((b"safe", b"build TEST_ONLY_CANARY"), (b"TEST_ONLY_CANARY",))
                (root / "stdout").write_bytes(b"safe")
                (root / "stderr").write_bytes(b"build TEST_ONLY_CANARY")
            self.assertEqual(list(root.iterdir()), [])
            self.assertNotIn("TEST_ONLY_CANARY", str(caught.exception))

    def test_safe_streams_and_missing_inventory(self):
        check_output((b"PASS", b""), (b"TEST_ONLY_CANARY",))
        with self.assertRaises(EvidencePrivacyError):
            check_output((b"PASS",), ())

    def test_current_fixture_inventory_and_provisioning_echo(self):
        root = pathlib.Path(__file__).parent
        forbidden = fixture_values(root / "src/main.rs", root / "setup.sh")
        self.assertGreaterEqual(len(forbidden), 2)
        with self.assertRaises(EvidencePrivacyError):
            check_output((b"", (root / "setup.sh").read_bytes()), forbidden)
        check_output((b"RUN sh /setup.sh",), forbidden)

if __name__ == "__main__":
    unittest.main()
