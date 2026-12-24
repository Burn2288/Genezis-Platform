"""No host mounts, systemd calls, deployment keys, kit execution or DB."""
import contextlib
import importlib.util
import io
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('switch', Path(__file__).resolve().parents[1] / 'ft_switch_stopped.py')
s = importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)
p = s.p


class Checks(unittest.TestCase):
    def test_external_spki_pin(self):
        # RFC 8032 test 1 public key.
        raw = bytes.fromhex('d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a')
        key = p.Ed25519PublicKey.from_public_bytes(raw)
        pem = key.public_bytes(p.serialization.Encoding.PEM, p.serialization.PublicFormat.SubjectPublicKeyInfo)
        s.key(pem, p.sha(bytes.fromhex('302a300506032b6570032100') + raw))
        for data, pin in ((pem, p.sha(pem)), (pem + pem, None), (pem, '0' * 64)):
            with self.assertRaises(ValueError):
                s.key(data, pin)

    def test_archive_key_rejected_before_read(self):
        with patch.object(s, 'current', return_value=s.ORIGINAL), patch.object(p, 'read') as read:
            with self.assertRaises(ValueError):
                s.switch(Path('/not-present'), '7', s.RELEASES / 'ft-debug-7/debug.pub', '0' * 64)
            read.assert_not_called()

    def test_stopped_gate(self):
        def show(args, **kwargs):
            unit = args[2]
            data = ('LoadState=loaded\nActiveState=inactive\nMainPID=0\nControlPID=0\n'
                    'FragmentPath=/etc/systemd/system/' + unit + '\n')
            return subprocess.CompletedProcess(args, 0, (data + extra).encode())
        with patch.object(os.path, 'samefile', return_value=True), patch.object(subprocess, 'run', show):
            extra = ''
            s.stopped()
            for extra in ('Job=1', 'ActiveState=activating', 'MainPID=9', 'DropInPaths=other'):
                with self.assertRaises(ValueError):
                    s.stopped()

    def test_debug_build_binding(self):
        stamp = s.now()
        def fmt(t):
            return t.isoformat().replace('+00:00', 'Z')
        start = fmt(stamp - s.dt.timedelta(seconds=1))
        end = fmt(stamp + s.dt.timedelta(days=6))
        auth = dict(release_id='ft-debug-7', source_commit='a', source_tree='b',
                    issued_at=start, expires_at=end)
        registry = dict(issuers=[dict(not_before=start, expires_at=end)])
        web = {'index.html': 'digest'}
        build = dict(run=7, isolated=False, key_pin='pin', commit='a', tree='b', core_artifact=12,
                     web_artifact=13, core_digest='hash', core_zip='a'*64, web_zip='b'*64,
                     web_digest=p.sha(b'digest  index.html\n'))
        prov = dict(debug_build=build, core_source='a', core_tree='b', web_source='a', web_tree='b',
                    core_origin_run=7, web_origin_run=7, core_origin_artifact=12, web_origin_artifact=13)
        kit = ({'signed/bin/genezis-core': 'hash'}, auth, registry, prov, web)
        s.debug_build(kit, '7', 'pin')
        build['isolated'] = True
        with self.assertRaises(ValueError):
            s.debug_build(kit, '7', 'pin')
        build['isolated'] = False
        for run, pin in (('8', 'pin'), ('7', 'other')):
            with self.assertRaises(ValueError):
                s.debug_build(kit, run, pin)
        web['index.html'] = 'tamper'
        with self.assertRaises(ValueError):
            s.debug_build(kit, '7', 'pin')

    def test_revocation(self):
        registry = dict(version=1, issuers=[dict(revoked=False)])
        with self.assertRaises(ValueError):
            s.check_registry(p.canonical(dict(version=1, issuers=[dict(revoked=True)])), registry)

    def test_bad_config_prevents_unmount(self):
        record = dict(release='ft-debug-1', auth='{"expires_at":"2099-01-01T00:00:00Z"}',
                      registry='{"issuers":[{"expires_at":"2099-01-01T00:00:00Z"}]}')
        with patch.object(s, 'config', return_value='drift'), patch.object(s, 'binding', return_value={}), \
             patch.object(s.ctx, 'unmount') as unmount, patch.object(s, 'replace') as replace:
            with self.assertRaises(ValueError):
                s.apply(record, 'expected')
            unmount.assert_not_called()
            replace.assert_not_called()


class Journal(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.journal = Path(tmp.name) / 'switch-ft-debug-7'
        self.old = dict(release='ft-49106218738', auth='a', registry='r', public='p')
        self.new = dict(release='ft-debug-7', auth='A', registry='R', public='P')
        self.saved = dict(old=self.old, new=self.new, config='digest', hidden={'registry.json': 'r'})
        self.state = {s.PUBLIC: b'P', s.AUTH: b'a', p.REG: b'R', s.BACK / 'registry.json': b'r',
                      s.MARKER: b'ft-debug-7\n'}
        self.active = s.RELEASES / self.new['release']
        def read(path, *args):
            if path.parent == self.journal:
                return path.read_bytes()
            return self.state[path]
        def write(path, data, uid=0):
            self.assertEqual(path.parent, self.journal)
            with path.open('xb') as out:
                os.fchmod(out.fileno(), 0o600)
                out.write(data)
        for obj, name, fn in [(p, 'protected', lambda path: None), (p, 'read', read),
                              (s, 'current', lambda: self.active), (s, 'underlay', lambda path: 'r'), (s, 'replace', write)]:
            mock = patch.object(obj, name, fn)
            mock.start()
            self.addCleanup(mock.stop)

    def test_restore_failure_rolls_back_mixed_state(self):
        with patch.object(s, 'apply', side_effect=[SystemExit(1), None]) as apply, \
             patch.object(s, 'verify') as verify, contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(s.transition(self.journal, self.saved), 2)
            self.assertEqual([c.args[0] for c in apply.call_args_list], [self.new, self.old])
            verify.assert_called_once_with(self.old)
            self.assertEqual(self.journal.stat().st_mode & 0o777, 0o700)
            self.assertEqual((self.journal / 'snapshot.json').stat().st_mode & 0o777, 0o600)
            with self.assertRaises(ValueError):
                s.rollback(self.journal)

    def test_rollback_cannot_replace_later_release_or_revocation(self):
        with patch.object(s, 'apply') as apply, contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(s.transition(self.journal, self.saved), 0)
            self.active = s.RELEASES / 'ft-debug-8'
            with self.assertRaises(ValueError):
                s.rollback(self.journal)
            self.active = s.ORIGINAL
            self.state[p.REG] = b'revoked'
            with self.assertRaises(ValueError):
                s.rollback(self.journal)
            apply.assert_called_once()

    def test_expired_previous_authority_blocks_recovery(self):
        with patch.object(s, 'apply', side_effect=ValueError) as apply, \
             patch.object(s, 'verify', side_effect=ValueError), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(s.transition(self.journal, self.saved), 3)
            apply.assert_called_once()
            self.assertFalse((self.journal / 'restored').exists())


class Files(unittest.TestCase):
    def test_switch_and_explicit_rollback_keep_config_inode(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as stack:
            base = Path(tmp)
            releases = base / 'releases'
            back = base / 'backing'
            back.mkdir()
            for obj, paths in [(p, dict(BASE=base, REG=base / 'registry.json', CTX=base / 'context.json')),
                               (s, dict(RELEASES=releases, CURRENT=base / 'current', BACK=back,
                                        PUBLIC=base / 'key', AUTH=base / 'auth', MARKER=base / 'marker'))]:
                stack.enter_context(patch.multiple(obj, **paths))
            cfg = base / 'ft.pilot.json'
            cfg.write_bytes(b'unchanged')
            inode = cfg.stat().st_ino
            digest = p.sha(cfg.read_bytes())
            expiry = '2099-01-01T00:00:00Z'

            def record(name):
                (releases / name / 'signed').mkdir(parents=True)
                auth = dict(release_id=name, expires_at=expiry, deployment_id='genezis-ft-01',
                            channel='ft-operator-v1', source_commit='a'*40, source_tree='b'*40)
                reg = dict(issuers=[dict(expires_at=expiry, name=name)])
                return dict(release=name, public='pub-' + name, auth=p.canonical(auth).decode(),
                            registry=p.canonical(reg).decode())

            old, new = record('ft-49106218738'), record('ft-debug-7')
            journal = base / 'switch-ft-debug-7'
            saved = dict(old=old, new=new, config=digest, hidden={'registry.json': old['registry']})
            s.CURRENT.symlink_to(releases / old['release'])
            mounts = {p.CTX, p.REG}

            def simulate_restore(mode, renewal, public):
                self.assertEqual((mode, renewal, public), ('restore', None, str(s.PUBLIC)))
                self.assertEqual(mounts, set())
                self.assertEqual(p.parse(p.CTX.read_bytes())['release_id'], s.current().name)
                self.assertEqual(p.REG.read_bytes(), (s.BACK / 'registry.json').read_bytes())
                mounts.update([p.CTX, p.REG])

            for obj, methods in [
                (p, dict(protected=lambda path: self.assertTrue(path.is_relative_to(base)),
                         regular=lambda path, *args: path.lstat())),
                (os, dict(fchown=lambda *args: None)),
                (s.ctx, dict(context_mount=mounts.__contains__, unmount=mounts.remove, run=simulate_restore)),
                (s, dict(stopped=lambda: None, underlay=lambda path: path.read_text(), current=lambda: s.CURRENT.resolve(strict=True), verify=lambda r: self.assertEqual(r, old),
                         config=lambda: p.sha(cfg.read_bytes()),
                         checked_state=lambda r: self.assertEqual(s.current().name, r['release']))),
            ]:
                stack.enter_context(patch.multiple(obj, **methods))
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(s.transition(journal, saved), 0)
            self.assertEqual(s.current().name, new['release'])
            self.assertEqual(s.PUBLIC.read_text(), new['public'])
            s.rollback(journal)
            self.assertEqual(s.current().name, old['release'])
            self.assertEqual(s.PUBLIC.read_text(), old['public'])
            self.assertEqual(s.AUTH.read_text(), old['auth'])
            self.assertEqual(s.MARKER.read_text(), old['release'] + '\n')
            self.assertEqual(cfg.stat().st_ino, inode)
            self.assertEqual(cfg.read_bytes(), b'unchanged')
