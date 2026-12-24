"""In-memory unit checks. No kit execution, filesystem writes or DB access."""
import base64
import contextlib
import datetime as dt
import importlib.util
import io
from pathlib import Path
import unittest
from unittest.mock import patch

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

spec = importlib.util.spec_from_file_location('preflight', Path(__file__).resolve().parents[1] / 'ft_update_preflight.py')
ft = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ft)


class Preflight(unittest.TestCase):
    def setUp(self):
        # Ephemeral unit-test key only, never serialized or installed.
        self.sign = Ed25519PrivateKey.generate()
        self.key = self.sign.public_key()
        self.now = dt.datetime(2030, 1, 1, tzinfo=dt.timezone.utc)
        self.auth = dict(version=1, deployment_id='test', release_id='old',
                         issuer_id='ft-operator-release', key_id='ft-operator-ed25519',
                         authorization_id='ft-operator-continuous-v1', channel='ft-operator-v1',
                         record_type='ReleaseAuthorization', trust_registry_version=1,
                         migration_from=0, migration_target=3, issued_at='2029-12-31T23:59:59Z',
                         expires_at='2030-01-02T00:00:00Z', release_manifest_sha256='before')
        self.auth['signature'] = base64.urlsafe_b64encode(self.sign.sign(ft.canonical(self.auth))).rstrip(b'=').decode()
        raw = self.key.public_bytes(ft.serialization.Encoding.Raw, ft.serialization.PublicFormat.Raw)
        self.reg = dict(version=1, issuers=[dict(
            issuer_id=self.auth['issuer_id'], key_id=self.auth['key_id'], revoked=False,
            algorithm='Ed25519', public_key=base64.urlsafe_b64encode(raw).rstrip(b'=').decode(),
            scopes=['ReleaseSigner', 'deployment-sha256:' + ft.sha(b'test'),
                    'release-channel-sha256:' + ft.sha(b'ft-operator-v1')],
            not_before=self.auth['issued_at'], expires_at=self.auth['expires_at'])])

    def test_authority(self):
        ft.authority(self.key, self.auth, self.reg, self.now)
        with self.assertRaises(InvalidSignature):
            ft.authority(self.key, self.auth | {'release_id': 'other'}, self.reg, self.now)
        with self.assertRaises(ValueError):
            ft.authority(self.key, self.auth, self.reg, self.now + dt.timedelta(days=1))
        self.reg['issuers'][0]['revoked'] = True
        with self.assertRaises(ValueError):
            ft.authority(self.key, self.auth, self.reg, self.now)

    def test_inventory_signed_and_closed(self):
        root = Path('/kit')
        data = (ft.sha(b'abc') + '  file\n').encode()
        signature = self.sign.sign(data)
        with patch.object(ft, 'read', side_effect=[data, signature] * 3), \
             patch.object(Path, 'rglob', return_value=[root / 'file']), \
             patch.object(Path, 'is_dir', return_value=False), \
             patch.object(ft, 'regular') as regular, patch.object(ft.os, 'fstat'), \
             patch.object(ft.os.path, 'samestat', return_value=True), \
             patch.object(Path, 'open') as opener:
            regular.return_value.st_size = 3
            handle = opener.return_value.__enter__.return_value
            handle.read.side_effect = [b'abc', b'', b'abd', b'']
            self.assertEqual(ft.inventory(root, self.key, ft.sha(data)), {'file': ft.sha(b'abc')})
            with self.assertRaises(ValueError):
                ft.inventory(root, self.key, ft.sha(data))
            with self.assertRaises(ValueError):
                ft.inventory(root, self.key, 'wrong')

    def test_inventory_path_escape_or_signature(self):
        data = (ft.sha(b'abc') + '  ../file\n').encode()
        with patch.object(ft, 'read', side_effect=[data, self.sign.sign(data), data, bytes(64)]):
            with self.assertRaises(ValueError):
                ft.inventory(Path('/kit'), self.key, ft.sha(data))
            with self.assertRaises(InvalidSignature):
                ft.inventory(Path('/kit'), self.key, ft.sha(data))

    def test_config_must_match_operator_copy_and_paths(self):
        root = Path('/releases/old')
        cfg = ft.canonical(dict(environment='pilot', deployment_id='test', config_version=1,
                                secrets_root=str(ft.STATE / 'secrets'), assets_dir=str(root / 'runtime/web'),
                                migration_dir=str(root / 'signed/migrations')))
        ft.config_binding(root, self.auth, cfg, cfg)
        for path, baseline in [(root, cfg + b' '), (Path('/releases/new'), cfg)]:
            with self.assertRaises(ValueError):
                ft.config_binding(path, self.auth, cfg, baseline)

    def test_transition_and_migration_drift(self):
        files = {'deploy/vds/' + u: 'same' for u in ft.UNITS}
        files.update({'signed/bin/genezis-core': 'a', 'signed/migrations/phase0.sql': 'same'})
        old = (files, self.auth, None, {}, {'index.html': 'a'})
        modified = files | {'signed/bin/genezis-core': 'b'}
        auth = self.auth | dict(release_id='new', release_manifest_sha256='after')
        new = (modified, auth, None, {'source': 'build'}, {'index.html': 'b'})
        pins = dict(provenance=new[3], web=new[4])
        self.assertTrue(ft.compare(old, new, pins))
        with self.assertRaises(ValueError):
            ft.compare(old, new, pins | {'provenance': {}})
        with self.assertRaises(ValueError):
            ft.compare(old, new, pins | {'web': {}})
        modified['signed/migrations/phase0.sql'] = 'changed'
        with self.assertRaises(ValueError):
            ft.compare(old, new, pins)

    def test_closed_errors(self):
        with self.assertRaises(ValueError):
            ft.parse(b'{"v":1,"v":2}')
        output = io.StringIO()
        with contextlib.redirect_stderr(output):
            self.assertEqual(ft.main(['private-detail']), 1)
        self.assertEqual(output.getvalue(), 'FT_UPDATE_REJECTED_INPUT\n')

    def test_manifest_and_static_mirror(self):
        root = Path('/kit')
        web = {'index.html': ft.sha(b'i'), 'assets/a.js': ft.sha(b'a')}
        sbom = dict(deployment_id='test', release_id='old', channel=self.auth['channel'],
                    static_files=[dict(path='static/app/' + k, sha256=v, bytes=1) for k, v in web.items()])
        signed = {'web/' + k: v for k, v in web.items()}
        signed.update({name: ft.sha(b'x') for name in ft.SQL + ['migrations/phase0.sql', 'bin/genezis-core']})
        signed['sbom.json'] = ft.sha(ft.canonical(sbom))
        plan = dict(version=1, from_schema=0, migration_target=3, migrations=[
            dict(sequence=i, path=k, sha256=signed[k], transactional=True) for i, k in enumerate(ft.SQL, 1)])
        source = 'a' * 40
        manifest = dict(release_id='old', source_commit=source, source_tree=source,
                        target='x86_64-unknown-linux-gnu', migration_target=3, schema_min=1, schema_max=3,
                        vendor_lock_sha256=ft.sha(b'v'), phase0_checksum=ft.sha(b'x'),
                        assets_sha256=ft.sha(('assets/a.js\0' + web['assets/a.js'] + '\n').encode()),
                        files=[dict(path=k, sha256=v, bytes=1) for k, v in signed.items()])
        signed['vendor-lock.json'] = manifest['vendor_lock_sha256']
        signed['release.json'] = ft.sha(ft.canonical(manifest))
        auth = self.auth | dict(source_commit=source, source_tree=source, phase0_checksum=ft.sha(b'x'),
                                migration_plan_sha256=ft.sha(ft.canonical(plan)),
                                release_manifest_sha256=signed['release.json'])
        prov = dict(profile='operator-v1', feature='ft-provisioning', not_production=True, source=source,
                    kit_source=source, tree=source, kit_tree=source, core_source=source, core_tree=source,
                    web_source=source, core_origin_run=1, core_origin_artifact=2, web_origin_run=1,
                    web_origin_artifact=3, core_sha256=ft.sha(b'x'), base_helper_sha256='h',
                    initial_trust_cli_sha256='c')
        files = {prefix + k: v for prefix in ['signed/', 'runtime/'] for k, v in signed.items()}
        files.update({'runtime/static/app/' + k: v for k, v in web.items()})
        files.update({'operator/genezis-ft-base': 'h', 'operator/genezis-ft-initial-trust': 'c',
                      'deploy/vds/ft_context.py': 'm', 'deploy/vds/ft_restart.sh': 'r'})
        with patch.object(ft, 'read', side_effect=list(map(ft.canonical, [manifest, sbom, plan]))), \
             patch.object(Path, 'stat') as meta:
            meta.return_value.st_size = 1
            meta.return_value.st_mode = 0o755
            self.assertEqual(ft.payload(root, files, auth, prov), web)
            files['runtime/static/app/index.html'] = 'changed'
            with self.assertRaises(ValueError):
                ft.payload(root, files, auth, prov)

    def test_mount_must_be_unique_and_read_only(self):
        row = b'9 1 0:1 / /context ro,nosuid - ext4 /dev/test rw\n'
        with patch.object(Path, 'read_bytes') as mounts, patch.object(ft.os, 'statvfs') as fs:
            fs.return_value.f_flag = ft.os.ST_RDONLY
            mounts.return_value = row
            ft.mounted(Path('/context'))
            for bad in [b'', row + row, row.replace(b'ro,', b'rw,')]:
                mounts.return_value = bad
                with self.assertRaises(ValueError):
                    ft.mounted(Path('/context'))
            mounts.return_value = row
            fs.return_value.f_flag = 0
            with self.assertRaises(ValueError):
                ft.mounted(Path('/context'))
