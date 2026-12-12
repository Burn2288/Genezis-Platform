#!/usr/bin/env python3
"""Explicit fresh canonical Base operator driver. No DDL/authority in Python."""
import argparse
import hashlib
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
    a = parser.parse_args()
    if os.geteuid() != 0 or os.environ.get('GENEZIS_FT_PROFILE') != 'operator-v1':
        raise ValueError()
    helper = protected(a.helper, True)
    expected = a.helper_sha256
    if len(expected) != 64 or any(c not in '0123456789abcdef' for c in expected) or hashlib.sha256(helper.read_bytes()).hexdigest() != expected:
        raise ValueError()
    paths = {k: str(protected(getattr(a, k))) for k in ('config', 'authorization', 'release_trust', 'ca')}
    # No raw DB credentials in CLI/env/stdout. Resolver receives a mounted ref.
    if not a.db_ref.startswith('file:///') or '?version=' not in a.db_ref:
        raise ValueError()
    env = {k: v for k, v in os.environ.items() if k in ('PATH', 'LANG', 'LC_ALL')}
    env['GENEZIS_FT_PROFILE'] = 'operator-v1'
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
             'FT_BASE_TLS_INVALID', 'FT_BASE_DATABASE_UNAVAILABLE', 'FT_BASE_INPUT_REQUIRED'}
    if result.returncode == 0 and b'FT_BASE_INITIALIZED=true' in result.stdout and b'1 passed' in result.stdout:
        print('FT_BASE_INITIALIZED=true')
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
