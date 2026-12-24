"""Model the propagation of file mount events, without kernel privileges."""
from pathlib import Path
import unittest
from unittest.mock import patch
from test_ft_context import ft


class Views(unittest.TestCase):
    ns = ("nsenter", "--")
    target = Path("/context")
    slots = [Path("/slot0"), Path("/slot1")]

    def setUp(self):
        self.views = {(): self.slots[0], self.ns: self.slots[0]}
        self.readonly = {(): True, self.ns: True}
        self.busy = None
        self.mode = "slave"
        for name in ("call", "same_slot", "ro", "unmount"):
            obj = patch.object(ft, name, getattr(self, name))
            obj.start()
            self.addCleanup(obj.stop)

    def same_slot(self, src, dst, prefix):
        self.assertEqual(src, self.views[prefix] if dst == self.target else dst)

    def ro(self, target, prefix=()):
        self.assertTrue(self.readonly[prefix])

    def unmount(self, target, prefix=()):
        self.assertEqual(target, self.target)
        self.assertIsNotNone(self.views[prefix])
        if self.busy == prefix:
            raise ValueError()
        self.views[prefix] = None
        if self.mode == "shared" or (self.mode == "slave" and not prefix):
            self.views[() if prefix else self.ns] = None

    def call(self, args):
        prefix = self.ns if args[0] == "nsenter" else ()
        cmd = args[len(prefix):]
        if cmd == ["cat", "/proc/self/mountinfo"]:
            root = b"1 0 8:1 / / rw shared:1 - ext4 /dev/mock rw\n"
            row = b"2 1 8:1 /slot /context ro shared:457 master:1 - ext4 /dev/mock rw\n"
            return root + (row if self.views[prefix] else b"")
        self.assertEqual(cmd[0], "mount")
        self.assertEqual(cmd[-1], str(self.target))
        if cmd[1] == "--bind":
            copies = [prefix]
            if not prefix and self.mode != "private":
                copies.append(self.ns)
            for view in copies:
                self.assertIsNone(self.views[view], "would stack mounts")
                self.views[view] = Path(cmd[2])
                self.readonly[view] = False
        else:
            self.assertEqual(cmd[1:3], ["-o", "remount,bind,ro,nosuid,nodev,noexec"])
            self.readonly[prefix] = True

    def rotate(self, i):
        ft.rotate_views(self.slots[i % 2], self.slots[1 - i % 2], self.target, self.ns)
        self.assertEqual(set(self.views.values()), {self.slots[1 - i % 2]})
        self.assertTrue(all(self.readonly.values()))

    def test_repeated_rotations(self):
        for self.mode in ("slave", "private", "shared"):
            for i in range(10):
                self.rotate(i)

    def test_busy_second_rotation_then_retry(self):
        self.rotate(0)
        for self.busy in (self.ns, ()):
            with self.assertRaises(ValueError):
                self.rotate(1)
            self.assertEqual(set(self.views.values()), {self.slots[1]})
            self.assertTrue(all(self.readonly.values()))
        self.busy = None
        self.rotate(1)

    def test_reject_stack_before_unmount(self):
        with patch.object(ft, "call", return_value=self.call(["cat", "/proc/self/mountinfo"]) * 2):
            with self.assertRaises(ValueError):
                self.rotate(0)
        self.assertEqual(set(self.views.values()), {self.slots[0]})
