#!/usr/bin/python3 -IB
"""Only Linux FT genezis-ft-01. Run trusted tools outside releases as root.

python3 -IB ft_switch_stopped.py switch RUN /absolute/external.pub SHA256_DER_SPKI
python3 -IB ft_switch_stopped.py rollback RUN

Stage the unpacked root-owned kit at /opt/genezis-platform/releases/ft-debug-RUN.
Obtain the pin independently from the build operator, never from the kit.
Keep the original release and configuration paths. Stop all four units and
exclude concurrent service control throughout. No start, SQL, config change
or key generation. One private journal per run, never reused. After an
interruption rerun rollback while stopped. Both operations need the previous
authority still valid. Rollback renews short contexts from verified bindings.
Use trusted sibling ft_context.py and ft_update_preflight.py from this checkout.
"""
import ctypes
import datetime as dt
import fcntl
import importlib.util
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile


def sibling(name):
    path = Path(__file__).resolve().with_name(name + '.py')
    if __name__ == '__main__':
        if not sys.flags.isolated or path.is_relative_to('/opt/genezis-platform'):
            sys.exit('FT_SWITCH_UNTRUSTED_TOOL')
        for part in (path, *path.parents):
            st = part.lstat()
            if st.st_uid or st.st_mode & 0o022 or stat.S_ISLNK(st.st_mode):
                sys.exit('FT_SWITCH_UNTRUSTED_TOOL')
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


p = sibling('ft_update_preflight')
ctx = sibling('ft_context')
require = p.require
RELEASES = p.BASE / 'releases'
ORIGINAL = RELEASES / 'ft-49106218738'
CONFIG_ROOT = RELEASES / 'ft-49021620701'
CURRENT = p.BASE / 'current'
PUBLIC = p.ETC / 'ft-release-public.pem'
MARKER = p.ETC / 'ft-continuous.enabled'
CONFIG = p.STATE / 'config'
AUTH = CONFIG / 'ft-release-authorization.json'
BACK = CONFIG / 'ft-context-state'
OP = p.STATE / 'operator'
ENV = dict(PATH='/usr/sbin:/usr/bin:/sbin:/bin', LC_ALL='C',
           GENEZIS_FT_PROFILE='operator-v1', GENEZIS_FT_CONTINUOUS='1')


def now():
    return dt.datetime.now(dt.timezone.utc)


def stopped():
    require(os.path.samefile('/proc/1/ns/mnt', '/proc/self/ns/mnt'))
    for unit in p.UNITS:
        result = subprocess.run(['/usr/bin/systemctl', 'show', unit, '--no-pager',
                                 '--property=LoadState,ActiveState,MainPID,ControlPID,Job,FragmentPath,DropInPaths'],
                                capture_output=True, env=ENV, timeout=10, check=True)
        fields = dict(line.split('=', 1) for line in result.stdout.decode().splitlines())
        require(fields['LoadState'] == 'loaded' and fields['ActiveState'] == 'inactive'
                and fields['FragmentPath'] == '/etc/systemd/system/' + unit
                and not fields.get('DropInPaths') and not fields.get('Job'))
        if unit.endswith('.service'):
            require(fields['MainPID'] == fields['ControlPID'] == '0')


def key(data, pin=None):
    public = p.serialization.load_pem_public_key(data)
    require(isinstance(public, p.Ed25519PublicKey))
    fmt = p.serialization.PublicFormat.SubjectPublicKeyInfo
    require(data == public.public_bytes(p.serialization.Encoding.PEM, fmt))
    digest = p.sha(public.public_bytes(p.serialization.Encoding.DER, fmt))
    require(pin is None or pin == digest)
    return public


def current():
    require(CURRENT.is_symlink() and CURRENT.lstat().st_uid == 0)
    path = CURRENT.resolve(strict=True)
    require(path.parent == RELEASES and os.readlink(CURRENT) == str(path))
    p.protected(path)
    return path


def config():
    data = p.read(CONFIG / 'ft.pilot.json', 10001, 0o600)
    # ACTIVE predates the memory-fix release. Its absolute paths stay pinned.
    p.protected(CONFIG_ROOT / 'runtime/web')
    p.protected(CONFIG_ROOT / 'signed/migrations')
    p.config_binding(CONFIG_ROOT, dict(deployment_id='genezis-ft-01'), data,
                     p.read(OP / 'ft.pilot.json', 0, 0o600))
    return p.sha(data)


def check_kit(root, pem, inventory_pin, live_auth, live_reg):
    p.protected(root)
    require(root.parent == RELEASES and (root == ORIGINAL or re.fullmatch(r'ft-debug-[1-9][0-9]*', root.name)))
    public = key(pem)
    kit = p.kit(root, public, inventory_pin, None)
    files, original, registry, _, _ = kit
    auth, reg = p.parse(live_auth), p.parse(live_reg)
    require(auth['release_id'] == root.name and auth['deployment_id'] == 'genezis-ft-01')
    p.authority(public, auth, reg, now())
    p.unchanged(original, auth, {'issued_at', 'expires_at', 'signature'})
    p.unchanged(registry, reg, {'issuers'})
    p.unchanged(registry['issuers'][0], reg['issuers'][0], {'not_before', 'expires_at'})
    ctx.window(auth, 'issued_at', 'expires_at', now(), original)
    ctx.window(reg['issuers'][0], 'not_before', 'expires_at', now(), registry['issuers'][0])
    for unit in p.UNITS:
        require(files['deploy/vds/' + unit] == p.sha(p.read(Path('/etc/systemd/system') / unit)))
    return kit


def debug_build(kit, run, pin):
    files, auth, registry, prov, web = kit
    build = prov['debug_build']
    require(build.get('isolated') is False)
    require(auth['release_id'] == 'ft-debug-' + run and build['key_pin'] == pin
            and build['run'] == int(run) == prov['core_origin_run'] == prov['web_origin_run']
            and build['commit'] == prov['core_source'] == prov['web_source'] == auth['source_commit']
            and build['tree'] == prov['core_tree'] == prov['web_tree'] == auth['source_tree']
            and build['core_artifact'] == prov['core_origin_artifact']
            and build['web_artifact'] == prov['web_origin_artifact']
            and build['core_digest'] == files['signed/bin/genezis-core'])
    # ft_package.sh walks sorted entries depth-first, including subdirectories.
    listing = ''.join(web[k] + '  ' + k + '\n' for k in sorted(web, key=lambda x: x.split('/')))
    require(build['web_digest'] == p.sha(listing.encode()))
    for name in ('core_zip', 'web_zip'):
        require(re.fullmatch('[0-9a-f]{64}', build[name]))
    p.window(auth, 'issued_at', 'expires_at', now(), 604800)
    p.window(registry['issuers'][0], 'not_before', 'expires_at', now(), 604800)


def binding(root, auth, reg):
    selected = root / 'signed'
    st = selected.stat()
    return dict(release_root=str(selected), release_root_dev=st.st_dev, release_root_ino=st.st_ino,
                registry_path=str(p.REG), registry_sha256=p.sha(reg), registry_version=1, from_schema=0,
                migrations=[dict(path=name, transactional=True) for name in p.SQL],
                **{k: auth[k] for k in ('deployment_id', 'release_id', 'source_commit', 'source_tree', 'channel')})


def underlay(path):
    # Non-recursive detached parent clone, as in ft_context._UNDERLAY.
    require(path in (p.REG, p.CTX))
    libc = ctypes.CDLL(None)
    parent = os.fsencode(path.parent)
    flags = os.O_CLOEXEC | 1  # OPEN_TREE_CLONE
    if hasattr(libc, 'open_tree'):
        fd = libc.open_tree(-100, parent, flags)
    else:
        require(os.uname().machine == 'x86_64')
        fd = libc.syscall(428, -100, parent, flags)
    require(fd >= 0)
    try:
        child = os.open(path.name, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW, dir_fd=fd)
        with os.fdopen(child, 'rb') as stream:
            st = os.fstat(child)
            require(stat.S_ISREG(st.st_mode) and stat.S_IMODE(st.st_mode) == 0o600
                    and st.st_uid == 0 and st.st_nlink == 1 and st.st_size <= 1048576)
            return stream.read(1048577).decode()
    finally:
        os.close(fd)


def check_registry(data, reference):
    registry = p.parse(data)
    p.unchanged(reference, registry, {'issuers'})
    issuer, = registry['issuers']
    p.unchanged(reference['issuers'][0], issuer, {'not_before', 'expires_at'})


def snapshot(root, pem, auth, reg):
    return dict(release=root.name, inventory=p.sha(p.read(root / 'KIT_SHA256SUMS')),
                public=pem.decode('ascii'), auth=auth.decode(), registry=reg.decode())


def verify(record):
    return check_kit(RELEASES / record['release'], record['public'].encode(), record['inventory'],
                     record['auth'].encode(), record['registry'].encode())


def checked_state(record):
    root = RELEASES / record['release']
    reg = record['registry'].encode()
    require(current() == root and p.read(MARKER, 0, 0o600) == (root.name + '\n').encode()
            and p.read(PUBLIC, 0, 0o600) == record['public'].encode()
            and p.read(AUTH, 10001, 0o600) == record['auth'].encode()
            and p.read(p.REG, 0, 0o600) == reg == p.read(BACK / 'registry.json', 0, 0o600))
    for target in (p.REG, p.CTX):
        require(ctx.context_mount(target))
        p.mounted(target)
    require(p.REG.samefile(BACK / 'registry.json'))
    require(any(slot.exists() and slot.samefile(p.CTX) for slot in
                (BACK / 'context-0.json', BACK / 'context-1.json')))
    value = p.parse(p.read(p.CTX, 0, 0o600))
    expected = binding(root, p.parse(record['auth'].encode()), reg)
    # A stopped service may have an expired clock window. Never extend it
    # here. The signed restore path checks both authorities and issues a new one.
    start = ctx.timestamp(value.pop('authoritative_utc'))
    end = ctx.timestamp(value.pop('authoritative_until_utc'))
    require(start <= now() and start < end <= start + dt.timedelta(seconds=300))
    require(p.canonical(value) == p.canonical(expected))


def sync_dir(path):
    fd = os.open(path, os.O_DIRECTORY | os.O_RDONLY | os.O_NOFOLLOW)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def replace(path, data, uid=0):
    p.protected(path.parent)
    if os.path.lexists(path):
        p.regular(path, uid, 0o600)
    with tempfile.TemporaryDirectory(dir=path.parent, prefix='.ft-switch-') as temp:
        name = Path(temp) / 'next'
        ctx.write_new(name, data, uid)
        os.replace(name, path)
        sync_dir(path.parent)


def point(root):
    with tempfile.TemporaryDirectory(dir=p.BASE, prefix='.ft-switch-') as temp:
        name = Path(temp) / 'current'
        name.symlink_to(root)
        os.replace(name, CURRENT)
        sync_dir(p.BASE)


def apply(record, digest):
    root = RELEASES / record['release']
    auth = p.parse(record['auth'].encode())
    reg = record['registry'].encode()
    expiry = min(ctx.timestamp(auth['expires_at']), ctx.timestamp(p.parse(reg)['issuers'][0]['expires_at']))
    context = ctx.renew(binding(root, auth, reg), now(), expiry)
    require(config() == digest)
    stopped()
    for target in (p.CTX, p.REG):
        if ctx.context_mount(target):
            ctx.unmount(target)
        require(not ctx.context_mount(target))
    # Replace the covered installer files as well as the persistent registry.
    # Otherwise a reboot or the next underlay check sees the previous release.
    replace(p.REG, reg)
    replace(p.CTX, p.canonical(context))
    replace(BACK / 'registry.json', reg)
    replace(AUTH, record['auth'].encode(), 10001)
    replace(PUBLIC, record['public'].encode())
    replace(MARKER, (root.name + '\n').encode())
    stopped()
    point(root)
    # Trusted sibling, same process: caller already holds ft-context.lock.
    # Performs the signed inventory, authorization, mount and both Core checks.
    ctx.run('restore', None, str(PUBLIC))
    checked_state(record)
    p.window(p.parse(p.read(p.CTX)), 'authoritative_utc', 'authoritative_until_utc', now(), 300)
    require(config() == digest)
    stopped()


def rollback(journal):
    p.protected(journal)
    require(stat.S_IMODE(journal.stat().st_mode) == 0o700)
    saved = p.parse(p.read(journal / 'snapshot.json', 0, 0o600))
    old, new = saved['old'], saved['new']
    require(journal.name == 'switch-' + new['release'])
    require(not os.path.lexists(journal / 'restored'))
    # Accept only a normal cutover or an interrupted mix of the saved pair.
    # Do not overwrite a later release, local issuer withdrawal or key change.
    require(current().name in (old['release'], new['release']))
    for path, field, uid in ((PUBLIC, 'public', 0), (AUTH, 'auth', 10001),
                             (p.REG, 'registry', 0), (BACK / 'registry.json', 'registry', 0)):
        accepted = [x[field].encode() for x in (old, new)]
        if path == p.REG:
            accepted.append(saved['hidden']['registry.json'].encode())
            require(underlay(p.REG).encode() in accepted)
        require(p.read(path, uid, 0o600) in accepted)
    require(p.read(MARKER, 0, 0o600) in [(x['release'] + '\n').encode() for x in (old, new)])
    verify(old)
    apply(old, saved['config'])
    replace(journal / 'restored', b'OK\n')


def transition(journal, saved):
    journal.mkdir(mode=0o700)
    sync_dir(journal.parent)
    replace(journal / 'snapshot.json', p.canonical(saved))
    require(p.read(journal / 'snapshot.json', 0, 0o600) == p.canonical(saved))
    try:
        apply(saved['new'], saved['config'])
    except (Exception, SystemExit, KeyboardInterrupt):
        try:
            rollback(journal)
        except (Exception, SystemExit, KeyboardInterrupt):
            print('FT_SWITCH_RECOVERY_REQUIRED_KEEP_STOPPED', file=sys.stderr)
            return 3
        print('FT_SWITCH_FAILED_PREVIOUS_RESTORED_KEEP_STOPPED', file=sys.stderr)
        return 2
    print('FT_SWITCH_VERIFIED_KEEP_STOPPED')
    return 0


def switch(journal, run, external, pin):
    require(not os.path.lexists(journal))
    root = current()
    candidate = RELEASES / ('ft-debug-' + run)
    require(root != candidate and not external.is_relative_to(p.BASE)
            and not external.is_relative_to(p.STATE) and external != PUBLIC)
    public = p.read(external)
    key(public, pin)
    old = snapshot(root, p.read(PUBLIC, 0, 0o600), p.read(AUTH, 10001, 0o600), p.read(p.REG, 0, 0o600))
    if root == ORIGINAL:
        require(old['public'].encode() != public)
    else:
        # Repeated FT releases must retain the enrolled development key.
        require(old['public'].encode() == public)
    new = snapshot(candidate, public, p.read(candidate / 'operator/release-authorization.json'),
                   p.read(candidate / 'operator/release-trust.json'))
    previous, target = verify(old), verify(new)
    if root != ORIGINAL:
        debug_build(previous, root.name.removeprefix('ft-debug-'), pin)
    debug_build(target, run, pin)
    for prefix in ('signed/migrations/', 'runtime/migrations/'):
        require(p.subset(previous[0], prefix) == p.subset(target[0], prefix))
    for name in ('operator/genezis-ft-base', 'operator/genezis-ft-initial-trust'):
        require(previous[0][name] == target[0][name])
    checked_state(old)
    # Inspect covered installer files through the trusted detached clone
    # helper. No visible mount, namespace or propagation changes.
    hidden = {path.name: underlay(path) for path in (p.REG, p.CTX)}
    check_registry(hidden['registry.json'].encode(), previous[2])
    covered = p.parse(hidden['context.json'].encode())
    expected = binding(root, previous[1], old['registry'].encode())
    require(covered['registry_sha256'] in (expected['registry_sha256'], p.sha(hidden['registry.json'].encode()),
                                          previous[0]['operator/release-trust.json']))
    for field in ('authoritative_utc', 'authoritative_until_utc'):
        ctx.timestamp(covered.pop(field))
    p.unchanged(expected, covered, {'registry_sha256'})
    saved = dict(old=old, new=new, hidden=hidden, config=config(), context=p.read(p.CTX).decode(),
                 marker=p.read(MARKER).decode(), backing={f.name: p.read(f, 0, 0o600).decode()
                 for f in BACK.iterdir() if f.name.endswith('.json')})
    return transition(journal, saved)


def main(args):
    try:
        require(sys.platform == 'linux' and sys.flags.isolated and os.geteuid() == 0)
        require((len(args) == 4 and args[0] == 'switch') or (len(args) == 2 and args[0] == 'rollback'))
        run = args[1]
        require(re.fullmatch('[1-9][0-9]{0,15}', run))
        os.umask(0o077)
        os.environ.clear()
        os.environ.update(ENV)
        os.chdir('/')
        for path in (OP, BACK):
            p.protected(path)
            require(stat.S_IMODE(path.stat().st_mode) == 0o700)
        lock = CONFIG / 'ft-context.lock'
        p.regular(lock, 0, 0o600)
        with lock.open('rb') as handle:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
            stopped()
            for path in BACK.iterdir():
                require(path.name in ('context-0.json', 'context-1.json', 'registry.json', '.replace-context.lock'))
                p.regular(path, 0, 0o600)
            journal = OP / ('switch-ft-debug-' + run)
            if args[0] == 'switch':
                return switch(journal, run, Path(args[2]), args[3])
            rollback(journal)
            print('FT_ROLLBACK_VERIFIED_KEEP_STOPPED')
            return 0
    except (Exception, SystemExit, KeyboardInterrupt):
        print('FT_SWITCH_REJECTED_KEEP_STOPPED', file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
