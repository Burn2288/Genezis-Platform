#!/usr/bin/env python3
"""Read-only, non-runtime checks; run after packaging: REPO KIT_DIR.

Checks the actual packaged documents and pure context renewal only.
ROOT owns Rust qualification of default, revocation and signature boundaries.
This checker does not run Core, mount filesystems or verify independent trust.
"""
import configparser
import copy
import datetime as dt
import hashlib
import importlib.util
import json
import pathlib
import shlex
import sys

UTC = dt.timezone.utc
DAYS30 = dt.timedelta(days=30)


def require(ok, code):
    if not ok:
        raise ValueError(code)


def timestamp(value):
    require(isinstance(value, str) and value.endswith('Z'), 'TIMESTAMP_FORMAT')
    result = dt.datetime.fromisoformat(value[:-1] + '+00:00')
    require(result.utcoffset() == dt.timedelta(0), 'TIMESTAMP_ZONE')
    return result


def read_json(path):
    require(path.is_file() and not path.is_symlink(), 'FILE_OBJECT')
    return json.loads(path.read_bytes())


def signed_windows(auth, registry):
    require(len(registry['issuers']) == 1, 'ISSUER_COUNT')
    issuer = registry['issuers'][0]
    require(issuer['revoked'] is False, 'ISSUER_REVOKED')
    require((auth['issuer_id'], auth['key_id']) ==
            (issuer['issuer_id'], issuer['key_id']), 'ISSUER_BINDING')
    spans = [timestamp(auth['expires_at']) - timestamp(auth['issued_at']),
             timestamp(issuer['expires_at']) - timestamp(issuer['not_before'])]
    require(auth['authorization_id'] == 'ft-operator-continuous-v1', 'CONTINUOUS_AUTHORIZATION_ID')
    require(spans == [DAYS30, DAYS30], 'CONTINUOUS_WINDOW')
    return spans


def renewal_boundaries(repo):
    spec = importlib.util.spec_from_file_location('ft_context_check', repo / 'deploy/vds/ft_context.py')
    require(spec is not None and spec.loader is not None, 'CONTEXT_MODULE')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    now = dt.datetime(2026, 12, 12, tzinfo=UTC)
    original = {'deployment_id': 'isolated-check', 'release_id': 'isolated-check',
                'authoritative_utc': '2026-12-11T00:00:00Z',
                'authoritative_until_utc': '2026-12-11T00:05:00Z'}
    saved = copy.deepcopy(original)
    for seconds in [61, 299, 300, 301, 2592000]:
        expiry = now + dt.timedelta(seconds=seconds)
        result = module.renew(original, now, expiry)
        require(original == saved and result is not original, 'RENEW_MUTATED_INPUT')
        require({k: v for k, v in result.items() if not k.startswith('authoritative_')} ==
                {k: v for k, v in original.items() if not k.startswith('authoritative_')},
                'RENEW_BINDING_CHANGED')
        start, end = timestamp(result['authoritative_utc']), timestamp(result['authoritative_until_utc'])
        require(start <= now < end <= expiry and dt.timedelta(0) < end - start <= dt.timedelta(seconds=300),
                'RENEW_WINDOW')
    for when, expiry in [(now, now), (now, now - dt.timedelta(seconds=1)),
                         (now.replace(tzinfo=None), now + DAYS30),
                         (now, (now + DAYS30).replace(tzinfo=None))]:
        try:
            module.renew(original, when, expiry)
        except Exception:
            pass
        else:
            raise ValueError('RENEW_ACCEPTED_INVALID_TIME')
    require(original == saved, 'RENEW_NEGATIVE_MUTATION')


def unit(path):
    parser = configparser.ConfigParser(interpolation=None, strict=False)
    parser.optionxform = str
    text = path.read_text()
    parser.read_string(text)
    section = None
    environments = {}
    for raw in text.splitlines():
        line = raw.strip()
        if line.startswith('[') and line.endswith(']'):
            section = line[1:-1]
        elif section and line.startswith('Environment='):
            value = line.split('=', 1)[1]
            if not value:
                environments[section] = []
            else:
                environments.setdefault(section, []).extend(shlex.split(value))
    for section, values in environments.items():
        parser[section]['Environment'] = shlex.join(values)
    return parser


def units_and_inventory(repo, kit):
    entries = {}
    for line in (kit / 'KIT_SHA256SUMS').read_text().splitlines():
        digest, name = line.split('  ', 1)
        relative = pathlib.PurePosixPath(name)
        require(not relative.is_absolute() and '..' not in relative.parts and name not in entries,
                'INVENTORY_PATH')
        file = kit / relative
        require(file.is_file() and not file.is_symlink() and file.resolve().is_relative_to(kit),
                'INVENTORY_FILE_OBJECT')
        require(hashlib.sha256(file.read_bytes()).hexdigest() == digest, 'INVENTORY_DIGEST')
        entries[name] = digest
    names = ['ft_context.py', 'genezis-ft-context.service', 'genezis-ft-context.timer',
             'genezis-ft-restore.service', 'genezis-ft.service']
    for name in names:
        rel = 'deploy/vds/' + name
        require(rel in entries, 'UNSIGNED_CONTINUOUS_COMPONENT')
        data = (kit / rel).read_bytes()
        require(hashlib.sha256(data).hexdigest() == entries[rel], 'COMPONENT_DIGEST')
        require(data == (repo / rel).read_bytes(), 'COMPONENT_SOURCE_MISMATCH')
    timer = unit(kit / 'deploy/vds/genezis-ft-context.timer')
    period = timer['Timer']['OnUnitActiveSec']
    require(period in ('120', '120s', '2min', '2m'), 'TIMER_PERIOD')
    require(timer['Timer'].get('Unit', 'genezis-ft-context.service') == 'genezis-ft-context.service',
            'TIMER_TARGET')
    for name, flag in [('genezis-ft-context.service', '--refresh-context'),
                       ('genezis-ft-restore.service', '--restore')]:
        service = unit(kit / 'deploy/vds' / name)
        section = service['Service']
        require(section['Type'] == 'oneshot' and section.get('User', 'root') == 'root', 'SERVICE_IDENTITY')
        command = shlex.split(section['ExecStart'])
        require(command[-2:] == [flag, '/etc/genezis/ft-release-public.pem'] and
                pathlib.PurePosixPath(command[0]).name == 'ft_restart.sh', 'SERVICE_COMMAND')
        require(section.get('PrivateMounts', 'no').lower() in ('no', 'false', '0'), 'HOST_NAMESPACE')
        require('MemoryMax' in section and 'TasksMax' in section, 'SERVICE_RESOURCE_LIMIT')
    core = unit(kit / 'deploy/vds/genezis-ft.service')
    require('genezis-ft-restore.service' in core['Unit']['Requires'].split() and
            'genezis-ft-restore.service' in core['Unit']['After'].split(), 'RESTORE_ORDER')
    require('GENEZIS_FT_PROFILE=operator-v1' in shlex.split(core['Service']['Environment']), 'CORE_PROFILE')


def main():
    require(len(sys.argv) == 3, 'USAGE_REPO_KIT_DIR')
    repo, kit = [pathlib.Path(p).resolve(strict=True) for p in sys.argv[1:]]
    auth = read_json(kit / 'operator/release-authorization.json')
    registry = read_json(kit / 'operator/release-trust.json')
    signed_windows(auth, registry)
    units_and_inventory(repo, kit)
    renewal_boundaries(repo)
    print('FT_CONTINUOUS_STATIC_CHECKS_OK')


if __name__ == '__main__':
    try:
        main()
    except Exception as failure:
        # No inputs, signatures, paths or underlying exception text in output.
        code = str(failure) if type(failure) is ValueError else 'CHECK_FAILED'
        if not code.replace('_', '').isalnum() or len(code) > 80:
            code = 'CHECK_FAILED'
        print('FT_CONTINUOUS_STATIC_CHECKS_FAILED:' + code, file=sys.stderr)
        raise SystemExit(1)
