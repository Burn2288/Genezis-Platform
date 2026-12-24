"""Synthetic rotation tests. No systemd, mount privileges or real kit."""
import contextlib
import datetime as dt
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("ft_context", Path(__file__).resolve().parents[1] / "ft_context.py")
ft = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ft)


class Rotation(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.host, self.peer = [self.root / f"context-{i}.json" for i in range(2)]
        self.now = dt.datetime(2030, 1, 1, tzinfo=dt.timezone.utc)
        self.expiry = self.now + dt.timedelta(hours=1)
        self.expected = {"registry_sha256": "synthetic", "release_id": "test"}
        for slot, age in [(self.host, 400), (self.peer, 520)]:
            value = ft.renew(self.expected, self.now - dt.timedelta(seconds=age), self.expiry)
            slot.write_text(json.dumps(value))
            slot.chmod(0o600)
        st = self.peer.stat()
        self.identity = f"{st.st_dev}:{st.st_ino}:0:600".encode()

    def check(self, peer=None):
        # Emulate the pinned namespace stat and protected root-owned parents.
        with patch.object(ft, "protected"), patch.object(ft, "call", return_value=self.identity):
            return ft.reconcile_source(self.root, self.host, peer or self.peer.read_bytes(),
                                       ["nsenter"], self.expected, self.now, self.expiry)

    def test_interrupted_rotation_then_retry(self):
        with patch.object(ft, "unmount", side_effect=ValueError):
            with self.assertRaises(ValueError):
                ft.mounted_replace(self.host, self.host, ["nsenter"])
        pending = self.check()
        self.assertEqual(pending, self.host)
        self.assertIsNone(self.check(pending.read_bytes()))
        fresh = ft.renew(self.expected, self.now, self.expiry)
        self.assertGreater(ft.timestamp(fresh["authoritative_until_utc"]), self.now)

    def test_unrecognized_inode(self):
        self.identity = b"0:1:0:600"
        with self.assertRaises(ValueError):
            self.check()

    def test_wrong_mode(self):
        self.peer.chmod(0o644)
        with self.assertRaises(ValueError):
            self.check()

    def test_changed_binding_or_window(self):
        original = json.loads(self.peer.read_bytes())
        for change in ({"registry_sha256": "other"}, {"release_id": "other"},
                       {"authoritative_until_utc": "2030-01-01T00:00:00Z"}):
            self.peer.write_text(json.dumps(original | change))
            with self.assertRaises(ValueError):
                self.check()

    def test_expired_authority(self):
        with self.assertRaises(ValueError):
            ft.renew(self.expected, self.now, self.now)

    def test_fixed_diagnostic(self):
        output = io.StringIO()
        with patch.object(ft, "protected", side_effect=ValueError("private-detail")), \
             contextlib.redirect_stderr(output), self.assertRaises(SystemExit):
            ft.run("context", None, "/synthetic")
        self.assertEqual(output.getvalue().splitlines(),
                         ["FT_CONTEXT_STAGE_INPUT", "FT_REFRESH_REJECTED_UNCHANGED"])


if __name__ == "__main__":
    unittest.main()
