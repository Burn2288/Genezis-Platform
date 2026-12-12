#!/usr/bin/env python3
"""Explicit fresh canonical Base operator driver. No DDL/authority in Python."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys


def protected(path, executable=False):
    p = Path(path)
    if not p.is_absolute() or p.resolve() != p:
        raise ValueError()
    for parent in [p, *p.parents]:
        s = parent.lstat()
        if stat.S_ISLNK(s.st_mode) or s.st_uid != 0 or s.st_mode & 0o022:
            raise ValueError()
    mode = p.stat().st_mode
    if not stat.S_ISREG(mode) or executable and not mode & stat.S_IXUSR:
        raise ValueError()
    return p


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('helper', 'helper-sha256', 'config', 'authorization', 'release-trust', 'db-ref', 'host', 'port', 'database', 'ca'):
        parser.add_argument('--' + name, required=True)
    parser.add_argument('--action', choices=('initialize', 'activate'), default='initialize')
    parser.add_argument('--initial-trust')
    parser.add_argument('--runtime-dir')
    a = parser.parse_args()
    if os.geteuid() != 0 or os.environ.get('GENEZIS_FT_PROFILE') != 'operator-v1':
        raise ValueError()
    mode = os.environ.get('GENEZIS_FT_INITIAL_MODE')
    if mode not in (None, 'single-owner-v1'):
        raise ValueError()
    helper = protected(a.helper, True)
    expected = a.helper_sha256
    if len(expected) != 64 or any(c not in '0123456789abcdef' for c in expected) or hashlib.sha256(helper.read_bytes()).hexdigest() != expected:
        raise ValueError()
    paths = {k: str(protected(getattr(a, k))) for k in ('config', 'authorization', 'release_trust', 'ca')}
    if a.action == 'activate':
        if not a.initial_trust or not a.runtime_dir:
            raise ValueError()
        initial = Path(a.initial_trust)
        if not initial.is_dir() or initial.resolve() != initial:
            raise ValueError()
        names = ['permit.json', 'pins.json', 'issuer.sig', 'op-authority.json', 'recovery.json', 'recovery-trust.json']
        if mode == 'single-owner-v1':
            pins = json.loads(protected(initial / 'pins.json').read_bytes())
            if set(pins) != {'mode', 'issuer', 'cold'} or pins['mode'] != mode:
                raise ValueError()
            if any((initial / name).exists() or (initial / name).is_symlink() for name in ('requester.sig', 'authorizer.sig')):
                raise ValueError()
        else:
            names += ['requester.sig', 'authorizer.sig']
        for name in names:
            protected(initial / name)
        runtime = Path(a.runtime_dir)
        if not runtime.is_absolute() or runtime.resolve() != runtime or not runtime.is_dir():
            raise ValueError()
    # No raw DB credentials in CLI/env/stdout. Resolver receives a mounted ref.
    if not a.db_ref.startswith('file:///') or '?version=' not in a.db_ref:
        raise ValueError()
    env = {k: v for k, v in os.environ.items() if k in ('PATH', 'LANG', 'LC_ALL')}
    env['GENEZIS_FT_PROFILE'] = 'operator-v1'
    if mode == 'single-owner-v1':
        env['GENEZIS_FT_INITIAL_MODE'] = mode
    env['GENEZIS_FT_BASE_ACTION'] = a.action
    if a.action == 'activate':
        env['GENEZIS_FT_BASE_INITIAL_TRUST'] = str(initial)
        env['GENEZIS_FT_BASE_RUNTIME_DIR'] = str(runtime)
    values = dict(config=paths['config'], authorization=paths['authorization'], release_trust=paths['release_trust'],
                  ca=paths['ca'], db_ref=a.db_ref, host=a.host, port=a.port, database=a.database)
    for key, value in values.items():
        env['GENEZIS_FT_BASE_' + key.upper()] = value
    # No automatic retry: uncertain commit requires operator inspection.
    result = subprocess.run([str(helper), '--exact', 'operator_initialize', '--ignored', '--nocapture'],
                            env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=180)
    codes = {'FT_BASE_PROFILE_REQUIRED', 'FT_BASE_OPERATOR_REQUIRED', 'FT_BASE_CONFIG_INVALID', 'FT_BASE_RELEASE_INVALID',
             'FT_BASE_CANONICAL_BYTES_MISMATCH', 'FT_BASE_DATABASE_INVALID', 'FT_BASE_NOT_BLANK', 'FT_BASE_BUSY',
             'FT_BASE_SQL_FAILED', 'FT_BASE_RELEASE_CHANGED', 'FT_BASE_COMMIT_UNCERTAIN', 'FT_BASE_SECRET_UNAVAILABLE',
             'FT_BASE_ACTION_INVALID', 'FT_INITIAL_RUNTIME_INPUT_MISMATCH', 'FT_INITIAL_ACTIVATION_FAILED', 'FT_ALREADY_ACTIVE', 'FT_BASE_TLS_INVALID', 'FT_BASE_DATABASE_UNAVAILABLE', 'FT_BASE_INPUT_REQUIRED'}
    marker = 'FT_INITIAL_ACTIVE=true' if a.action == 'activate' else 'FT_BASE_INITIALIZED=true'
    if result.returncode == 0 and marker.encode() in result.stdout and b'1 passed' in result.stdout:
        print(marker)
        return 0
    for line in result.stderr.decode('utf-8', errors='replace').splitlines():
        if line in codes:
            print(line, file=sys.stderr)
    print('FT_BASE_OPERATOR_FAILED', file=sys.stderr)
    return 1


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.TimeoutExpired):
        print('FT_BASE_OPERATOR_INPUT_OR_EXECUTION_FAILED', file=sys.stderr)
        sys.exit(78)
