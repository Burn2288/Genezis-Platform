#!/usr/bin/python3 -IB
"""Linux FUNCTIONAL_TEST, read-only. Run as root with python3 -IB.

Arguments: absolute unpacked candidate directory and independent root-protected
JSON pins outside either kit. Pins fields:
current_inventory_sha256, candidate_inventory_sha256 (raw KIT_SHA256SUMS),
provenance (expected complete candidate operator/provenance.json object),
web (relative dist filename -> SHA256 from the build).
Requires python3-cryptography. Never runs a kit binary, queries PostgreSQL,
prints input values, creates locks, switches releases or modifies mounts.
Exit 0 = file checks only, 2 = transition required, 1 = verification failure.
"""
import base64
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import sys

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

BASE = Path('/opt/genezis-platform')
STATE = Path('/var/lib/genezis-platform')
ETC = Path('/etc/genezis')
REG = ETC / 'release-trust/registry.json'
CTX = ETC / 'release-verifier/context.json'
SQL = ['migrations/' + n for n in ('1_identity_session.sql', '2_mfa.sql', '3_identity_bootstrap.sql')]
UNITS = ['genezis-ft' + suffix for suffix in ('.service', '-restore.service', '-context.service', '-context.timer')]


def require(ok):
    if not ok:
        raise ValueError()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, allow_nan=False,
                      separators=(',', ':')).encode()


def parse(data):
    def unique(items):
        obj = dict(items)
        require(len(obj) == len(items))
        return obj
    return json.loads(data.decode('utf8'), object_pairs_hook=unique)


def protected(directory):
    require(directory.is_absolute() and directory.resolve(strict=True) == directory)
    for p in (directory, *directory.parents):
        s = p.lstat()
        require(stat.S_ISDIR(s.st_mode) and s.st_uid == 0 and not s.st_mode & 0o022)


def regular(path, owner=0, mode=None):
    protected(path.parent)
    s = path.lstat()
    require(stat.S_ISREG(s.st_mode) and s.st_uid == owner and s.st_nlink == 1
            and not s.st_mode & 0o7022 and (mode is None or stat.S_IMODE(s.st_mode) == mode))
    return s


def read(path, owner=0, mode=None):
    s = regular(path, owner, mode)
    require(s.st_size <= 4194304)
    with path.open('rb') as f:
        require(os.path.samestat(s, os.fstat(f.fileno())))
        return f.read(4194305)


def inventory(root, key, pin):
    data = read(root / 'KIT_SHA256SUMS')
    key.verify(read(root / 'KIT_SIGNATURE'), data)
    require(sha(data) == pin)
    entries = {}
    for line in data.decode('ascii').splitlines():
        digest, name = line.split('  ', 1)
        require(re.fullmatch('[0-9a-f]{64}', digest) and name not in entries
                and all(re.fullmatch('[A-Za-z0-9._-]+', part) and part not in ('.', '..')
                        for part in name.split('/')))
        entries[name] = digest
    seen = set()
    for p in root.rglob('*'):
        if p.is_dir():
            protected(p)
            continue
        rel = str(p.relative_to(root))
        if rel in ('KIT_SHA256SUMS', 'KIT_SIGNATURE'):
            continue
        s = regular(p)
        require(rel in entries and s.st_size <= 268435456)
        h = hashlib.sha256()
        with p.open('rb') as f:
            require(os.path.samestat(s, os.fstat(f.fileno())))
            for chunk in iter(lambda: f.read(1048576), b''):
                h.update(chunk)
        require(h.hexdigest() == entries[rel])
        seen.add(rel)
    require(seen and seen == set(entries))
    return entries


def window(obj, start, end, now, maximum):
    def stamp(value):
        require(value.endswith('Z'))
        return dt.datetime.fromisoformat(value[:-1] + '+00:00')
    a, b = stamp(obj[start]), stamp(obj[end])
    require(a <= now < b and b - a <= dt.timedelta(seconds=maximum))


def authority(key, auth, registry, now):
    unsigned = dict(auth)
    sig = unsigned.pop('signature')
    require(re.fullmatch('[A-Za-z0-9_-]{86}', sig))
    key.verify(base64.urlsafe_b64decode(sig + '=='), canonical(unsigned))
    require(auth['authorization_id'] == 'ft-operator-continuous-v1'
            and auth['record_type'] == 'ReleaseAuthorization'
            and auth['channel'] == 'ft-operator-v1' and auth['issuer_id'] == 'ft-operator-release'
            and auth['key_id'] == 'ft-operator-ed25519'
            and auth['version'] == auth['trust_registry_version'] == registry['version'] == 1
            and auth['migration_from'] == 0 and auth['migration_target'] == 3)
    for field in ('deployment_id', 'release_id'):
        require(re.fullmatch('[A-Za-z0-9_-]{1,128}', auth[field]))
    issuer, = registry['issuers']
    raw = key.public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)
    require(issuer['revoked'] is False and issuer['algorithm'] == 'Ed25519'
            and issuer['public_key'] == base64.urlsafe_b64encode(raw).rstrip(b'=').decode()
            and issuer['issuer_id'] == auth['issuer_id'] and issuer['key_id'] == auth['key_id']
            and issuer['scopes'] == ['ReleaseSigner', 'deployment-sha256:' + sha(auth['deployment_id'].encode()),
                                     'release-channel-sha256:' + sha(auth['channel'].encode())])
    if now is not None:
        window(auth, 'issued_at', 'expires_at', now, 2592000)
        window(issuer, 'not_before', 'expires_at', now, 2592000)


def subset(files, prefix):
    return {k[len(prefix):]: v for k, v in files.items() if k.startswith(prefix)}


def payload(root, files, auth, provenance):
    signed = subset(files, 'signed/')
    web = subset(signed, 'web/')
    require(not subset(signed, 'static/app/') and 'index.html' in web and subset(files, 'runtime/') ==
            {**signed, **{'static/app/' + p: h for p, h in web.items()}})
    manifest = parse(read(root / 'signed/release.json'))
    require(signed['release.json'] == auth['release_manifest_sha256'] == sha(canonical(manifest))
            and manifest['target'] == 'x86_64-unknown-linux-gnu'
            and manifest['migration_target'] == manifest['schema_max'] == 3
            and manifest['schema_min'] == 1
            and manifest['vendor_lock_sha256'] == signed['vendor-lock.json']
            and manifest['phase0_checksum'] == auth['phase0_checksum'] == signed['migrations/phase0.sql'])
    for field in ('release_id', 'source_commit', 'source_tree'):
        require(manifest[field] == auth[field])
    expected = {p: h for p, h in signed.items() if p not in ('release.json', 'vendor-lock.json')}
    require(len(manifest['files']) == len(expected)
            and {f['path']: f['sha256'] for f in manifest['files']} == expected)
    for f in manifest['files']:
        require((root / 'signed' / f['path']).stat().st_size == f['bytes'])
    assets = ''.join(p + '\0' + web[p] + '\n' for p in sorted(web) if p.startswith('assets/'))
    require(assets and sha(assets.encode()) == manifest['assets_sha256'])
    sbom = parse(read(root / 'signed/sbom.json'))
    require(sbom['deployment_id'] == auth['deployment_id'] and sbom['release_id'] == auth['release_id']
            and sbom['channel'] == auth['channel'] and len(sbom['static_files']) == len(web)
            and {f['path']: f['sha256'] for f in sbom['static_files']} == {'static/app/' + k: v for k, v in web.items()})
    for f in sbom['static_files']:
        require((root / 'runtime' / f['path']).stat().st_size == f['bytes'])
    plan = dict(version=1, from_schema=0, migration_target=3, migrations=[
        dict(sequence=i, path=p, sha256=signed[p], transactional=True) for i, p in enumerate(SQL, 1)])
    require(parse(read(root / 'operator/migration-plan.json')) == plan
            and sha(canonical(plan)) == auth['migration_plan_sha256'])
    p = provenance
    require(p['profile'] == 'operator-v1' and p['feature'] == 'ft-provisioning'
            and p['not_production'] is True and p['source'] == p['kit_source'] == auth['source_commit']
            and p['tree'] == p['kit_tree'] == auth['source_tree']
            and p['core_sha256'] == signed['bin/genezis-core']
            and p['base_helper_sha256'] == files['operator/genezis-ft-base']
            and p['initial_trust_cli_sha256'] == files['operator/genezis-ft-initial-trust'])
    for field in ('kit_source', 'kit_tree', 'core_source', 'core_tree', 'web_source'):
        require(re.fullmatch('[0-9a-f]{40}', p[field]))
    for field in ('core_origin_run', 'core_origin_artifact', 'web_origin_run', 'web_origin_artifact'):
        require(type(p[field]) is int and p[field] > 0)
    for name in ('runtime/bin/genezis-core', 'deploy/vds/ft_restart.sh'):
        require((root / name).stat().st_mode & 0o111 == 0o111)
    require('deploy/vds/ft_context.py' in files and 'deploy/vds/ft_restart.sh' in files)
    return web


def kit(root, key, pin, now):
    files = inventory(root, key, pin)
    auth, registry, provenance = [parse(read(root / 'operator' / name)) for name in
                                  ('release-authorization.json', 'release-trust.json', 'provenance.json')]
    authority(key, auth, registry, now)
    web = payload(root, files, auth, provenance)
    return files, auth, registry, provenance, web


def unchanged(old, live, mutable):
    require(set(old) == set(live))
    require(all(canonical(old[k]) == canonical(live[k]) for k in old if k not in mutable))


def compare(old, new, pins):
    files, auth, _, _, web = old
    candidate, updated, _, provenance, dist = new
    require(canonical(provenance) == canonical(pins['provenance']) and pins['web'] == dist)
    require(auth['deployment_id'] == updated['deployment_id']
            and auth['release_manifest_sha256'] != updated['release_manifest_sha256']
            and files['signed/bin/genezis-core'] != candidate['signed/bin/genezis-core']
            and web != dist and subset(files, 'signed/migrations/') == subset(candidate, 'signed/migrations/'))
    for unit in UNITS:
        name = 'deploy/vds/' + unit
        require(candidate[name] == files[name])
    return auth['release_id'] != updated['release_id']


def mounted(path):
    rows = [line.split() for line in Path('/proc/self/mountinfo').read_bytes().splitlines()]
    row, = [r for r in rows if r[4] == os.fsencode(path)]
    require(b'ro' in row[5].split(b',') and os.statvfs(path).f_flag & os.ST_RDONLY)


def config_binding(root, auth, data, baseline):
    require(data == baseline)
    cfg = parse(data)
    require(cfg['environment'] == 'pilot' and cfg['deployment_id'] == auth['deployment_id']
            and type(cfg['config_version']) is int and cfg['config_version'] > 0
            and cfg['secrets_root'] == str(STATE / 'secrets')
            and cfg['assets_dir'] == str(root / 'runtime/web')
            and cfg['migration_dir'] == str(root / 'signed/migrations'))


def state(root, key, old, now):
    files, auth, registry, _, _ = old
    require(root.name == auth['release_id'] and root.parent == BASE / 'releases')
    require(read(ETC / 'ft-continuous.enabled', 0, 0o600) == (root.name + '\n').encode())
    for unit in UNITS:
        require(sha(read(Path('/etc/systemd/system') / unit)) == files['deploy/vds/' + unit])
    cfg = STATE / 'config'
    data = read(cfg / 'ft.pilot.json', 10001, 0o600)
    config_binding(root, auth, data, read(STATE / 'operator/ft.pilot.json', 0, 0o600))
    for name in ('pg-ca.crt', 'op-authority.json', 'recovery.json', 'recovery-trust.json'):
        require(regular(cfg / name, 10001, 0o600).st_size > 0)
    live = parse(read(cfg / 'ft-release-authorization.json', 10001, 0o600))
    mounted(REG)
    mounted(CTX)
    reg = read(REG, 0, 0o600)
    current = parse(reg)
    authority(key, live, current, now)
    unchanged(auth, live, {'issued_at', 'expires_at', 'signature'})
    unchanged(registry, current, {'issuers'})
    unchanged(registry['issuers'][0], current['issuers'][0], {'not_before', 'expires_at'})
    backing = cfg / 'ft-context-state'
    require(stat.S_IMODE(backing.lstat().st_mode) == 0o700)
    require(read(backing / 'registry.json', 0, 0o600) == reg)
    require(any((backing / name).exists() and regular(backing / name, 0, 0o600)
                and CTX.samefile(backing / name) for name in ('context-0.json', 'context-1.json')))
    context = parse(read(CTX, 0, 0o600))
    window(context, 'authoritative_utc', 'authoritative_until_utc', now, 300)
    signed = root / 'signed'
    st = signed.stat()
    expected = dict(release_root=str(signed), release_root_dev=st.st_dev, release_root_ino=st.st_ino,
                    registry_path=str(REG), registry_sha256=sha(reg), registry_version=1, from_schema=0,
                    migrations=[dict(path=p, transactional=True) for p in SQL])
    for k in ('deployment_id', 'release_id', 'source_tree', 'source_commit', 'channel'):
        expected[k] = auth[k]
    for k in ('authoritative_utc', 'authoritative_until_utc'):
        del context[k]
    require(canonical(context) == canonical(expected))
    return sha(data)


def main(args):
    stage = 'INPUT'
    try:
        require(sys.platform == 'linux' and os.geteuid() == 0 and len(args) == 2)
        candidate, evidence = map(Path, args)
        protected(candidate)
        link = BASE / 'current'
        protected(BASE)
        require(link.is_symlink() and link.lstat().st_uid == 0)
        root = link.resolve(strict=True)
        protected(root)
        require(root.parent == BASE / 'releases' and not candidate.is_relative_to(root)
                and not root.is_relative_to(candidate))
        require(not any(evidence.is_relative_to(p) for p in (candidate, root)))
        pins = parse(read(evidence))
        stage = 'PUBLIC_KEY'
        key = serialization.load_pem_public_key(read(ETC / 'ft-release-public.pem', 0, 0o600))
        require(isinstance(key, Ed25519PublicKey))
        stage = 'CURRENT_KIT'
        # The installed authorization may already have been renewed.
        old = kit(root, key, pins['current_inventory_sha256'], None)
        stage = 'CANDIDATE_KIT'
        now = dt.datetime.now(dt.timezone.utc)
        new = kit(candidate, key, pins['candidate_inventory_sha256'], now)
        stage = 'PROVENANCE_OR_COMPATIBILITY'
        different_id = compare(old, new, pins)
        stage = 'CURRENT_STATE'
        now = dt.datetime.now(dt.timezone.utc)
        authority(key, new[1], new[2], now)
        digest = state(root, key, old, now)
        require(link.resolve(strict=True) == root
                and sha(read(STATE / 'config/ft.pilot.json', 10001, 0o600)) == digest)
        print('FT_UPDATE_FILES_VERIFIED DB_ACTIVE_UNCHECKED CORE_NAMESPACE_UNCHECKED')
        if different_id:
            print('FT_UPDATE_CONFIG_PATH_TRANSITION_REQUIRED')
            return 2
        print('FT_UPDATE_SAME_ID_SIGNED_CONTEXT_REBIND_REQUIRED')
        return 0
    except Exception:
        print('FT_UPDATE_REJECTED_' + stage, file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
