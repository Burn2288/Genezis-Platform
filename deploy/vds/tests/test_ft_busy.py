"""Deterministic clock, subprocess and hidden-file tests without mounts."""
import datetime as dt
import json
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch
from test_ft_context import ft


class Busy(unittest.TestCase):
    def setUp(self):
        self.clock = 0
        self.calls = []
        self.busy = 100
        self.delay = .1
        self.stderr = b"umount: /context: target is busy.\n"
        for obj, name, func in [(ft.time, "sleep", self.wait),
                                (ft.time, "monotonic", lambda: self.clock),
                                (ft.subprocess, "run", self.run_command)]:
            p = patch.object(obj, name, func)
            p.start()
            self.addCleanup(p.stop)

    def wait(self, delay):
        self.clock += delay

    def run_command(self, args, timeout, **kwargs):
        self.assertEqual(args, ["nsenter", "umount", "/context"])
        self.assertGreaterEqual(timeout, .5)
        self.assertAlmostEqual(self.clock + timeout, 8)
        self.calls.append(timeout)
        self.wait(min(self.delay, timeout))
        if self.delay > timeout:
            raise subprocess.TimeoutExpired(args, timeout)
        return subprocess.CompletedProcess(args, 32 if len(self.calls) <= self.busy else 0,
                                           stderr=self.stderr)

    def test_quota_delay(self):
        self.busy = 10
        ft.unmount("/context", ["nsenter"])
        self.assertEqual(len(self.calls), 11)
        self.assertAlmostEqual(self.clock, 7.09)

    def test_busy_preserves_host(self):
        with patch.object(ft, "context_mount", return_value=True), patch.object(ft, "same_slot"), \
             patch.object(ft, "attach_slot") as attach, self.assertRaises(ft.BusyExhausted):
            ft.rotate_views(None, None, "/context", ["nsenter"])
        attach.assert_not_called()
        self.assertEqual(len(self.calls), 12)
        self.assertLessEqual(self.clock, 8)

    def test_reserve(self):
        self.delay = 7.51
        with self.assertRaises(ft.BusyExhausted):
            ft.unmount("/context", ["nsenter"])
        self.assertEqual(len(self.calls), 1)

    def test_timeout_not_retried(self):
        self.delay = 9
        with self.assertRaises(ft.UnmountTimeout):
            ft.unmount("/context", ["nsenter"])
        self.assertEqual(len(self.calls), 1)

    def test_other_error_not_retried(self):
        self.stderr = b"permission denied"
        with self.assertRaises(ValueError):
            ft.unmount("/context", ["nsenter"])
        self.assertEqual(len(self.calls), 1)


class Underlay(unittest.TestCase):
    def setUp(self):
        self.now = dt.datetime(2030, 1, 1, tzinfo=dt.timezone.utc)
        self.expected = dict(registry_sha256="current", release_id="synthetic")
        self.end = self.now + dt.timedelta(hours=1)
        self.value = ft.renew(self.expected, self.now, self.end)

    def check(self, peer=None):
        data = json.dumps(self.value).encode()
        with patch.object(ft, "call", side_effect=[data, peer or data]):
            ft.check_underlay(Path("/context.json"), ["nsenter"], self.expected, self.now,
                              self.now - dt.timedelta(hours=1), self.end, "original")

    def test_hidden_input(self):
        compile(ft._UNDERLAY, "<underlay>", "exec")
        self.check()
        with self.assertRaises(ValueError):
            self.check(b"other")
        self.value["release_id"] = "other"
        with self.assertRaises(ValueError):
            self.check()

    def test_original_registry_only_when_expired(self):
        self.value["registry_sha256"] = "original"
        with self.assertRaises(ValueError):
            self.check()
        self.now += dt.timedelta(minutes=6)
        self.check()

    def test_excess_window(self):
        self.value["authoritative_until_utc"] = "2030-01-01T00:05:01Z"
        with self.assertRaises(ValueError):
            self.check()
