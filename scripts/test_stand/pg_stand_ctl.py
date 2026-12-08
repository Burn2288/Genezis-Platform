#!/usr/bin/env python3
"""STAND-01 isolated TLS PostgreSQL lifecycle controller (stdlib-only Python 3.10+).

Manages a persistent loopback-only Docker PostgreSQL 16.8-alpine container with
verify-full TLS certificates, persisted random password (0600), and shell-safe
pg.env exports. Never prints passwords or database DSNs to stdout or stderr.
"""

import argparse
import json
import os
from pathlib import Path
import re
import secrets
import shlex
import shutil
import subprocess
import sys
import time
import urllib.parse

PG_IMAGE = 'postgres:16.8-alpine'
PG_READY_TIMEOUT_SECS = 30.0
SAFE_DB_RE = re.compile(r'^[a-zA-Z][a-zA-Z0-9_]{0,62}$')
SAFE_CONTAINER_RE = re.compile(r'^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,127}$')


def run_cmd(argv, check=True, timeout=60):
    proc = subprocess.run(
        argv,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    if check and proc.returncode != 0:
        raise RuntimeError(f'command {argv[0]} failed with exit code {proc.returncode}')
    return proc


def safe_chmod(path, mode):
    try:
        os.chmod(path, mode)
    except OSError:
        pass


def ensure_tls_material(tls_dir):
    tls_dir.mkdir(parents=True, exist_ok=True)
    safe_chmod(tls_dir, 0o700)

    ca_key = tls_dir / 'ca.key'
    ca_crt = tls_dir / 'ca.crt'
    server_key = tls_dir / 'server.key'
    server_csr = tls_dir / 'server.csr'
    server_crt = tls_dir / 'server.crt'
    ext_file = tls_dir / 'ext.cnf'

    if ca_crt.is_file() and ca_key.is_file() and server_crt.is_file() and server_key.is_file():
        return ca_crt, server_key, server_crt

    run_cmd(
        [
            'openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes',
            '-keyout', str(ca_key),
            '-out', str(ca_crt),
            '-days', '365',
            '-subj', '/CN=STAND01 isolated synthetic CA',
            '-addext', 'basicConstraints=critical,CA:TRUE',
            '-addext', 'keyUsage=critical,keyCertSign,cRLSign',
        ],
    )
    run_cmd(
        [
            'openssl', 'req', '-newkey', 'rsa:2048', '-nodes',
            '-keyout', str(server_key),
            '-out', str(server_csr),
            '-subj', '/CN=localhost',
        ],
    )
    ext_file.write_text(
        'subjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\n',
        encoding='utf-8',
        newline='\n',
    )
    run_cmd(
        [
            'openssl', 'x509', '-req',
            '-in', str(server_csr),
            '-CA', str(ca_crt),
            '-CAkey', str(ca_key),
            '-CAcreateserial',
            '-out', str(server_crt),
            '-days', '365',
            '-extfile', str(ext_file),
        ],
    )
    safe_chmod(ca_key, 0o600)
    safe_chmod(server_key, 0o600)
    return ca_crt, server_key, server_crt


def ensure_pg_password(stand_dir):
    pass_file = stand_dir / 'pg_pass.txt'
    if pass_file.is_file():
        existing = pass_file.read_text(encoding='utf-8').strip()
        if existing and re.fullmatch(r'[A-Za-z0-9_-]{16,128}', existing):
            safe_chmod(pass_file, 0o600)
            return existing
    password = secrets.token_urlsafe(24)
    pass_file.write_text(password + '\n', encoding='utf-8', newline='\n')
    safe_chmod(pass_file, 0o600)
    return password


def write_pg_env(stand_dir, port, db, password, ca_crt):
    ca_str = str(ca_crt.resolve())
    # ConnectionParameters::parse strictly rejects '?' query params in DSN;
    # TLS verify-full is enforced via --sslrootcert "$STAND01_CA_CERT".
    dsn = f'postgresql://postgres:{urllib.parse.quote(password, safe="")}@127.0.0.1:{port}/{db}'
    lines = [
        f'export STAND01_PG_HOST={shlex.quote("127.0.0.1")}',
        f'export STAND01_PG_PORT={shlex.quote(str(port))}',
        f'export STAND01_PG_DB={shlex.quote(db)}',
        f'export STAND01_PG_USER={shlex.quote("postgres")}',
        f'export STAND01_PG_PASSWORD={shlex.quote(password)}',
        f'export STAND01_CA_CERT={shlex.quote(ca_str)}',
        f'export STAND01_DB_DSN={shlex.quote(dsn)}',
    ]
    env_file = stand_dir / 'pg.env'
    env_file.write_text('\n'.join(lines) + '\n', encoding='utf-8', newline='\n')
    safe_chmod(env_file, 0o600)
    return env_file


def inspect_container_running(container_name):
    proc = run_cmd(
        ['docker', 'inspect', '-f', '{{.State.Running}}', container_name],
        check=False,
    )
    if proc.returncode != 0:
        return None
    return proc.stdout.strip().lower() == 'true'


def wait_for_pg_ready(container_name, timeout_secs=PG_READY_TIMEOUT_SECS):
    deadline = time.monotonic() + timeout_secs
    while True:
        ready = run_cmd(
            ['docker', 'exec', container_name, 'pg_isready', '-h', '127.0.0.1', '-U', 'postgres'],
            check=False,
        )
        if ready.returncode == 0:
            probe = run_cmd(
                [
                    'docker', 'exec', container_name,
                    'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'postgres',
                    '-X', '-tAc', 'SELECT 1;',
                ],
                check=False,
            )
            if probe.returncode == 0 and probe.stdout.strip() == '1':
                return
        if time.monotonic() > deadline:
            raise RuntimeError('PostgreSQL container did not become ready within timeout')
        time.sleep(0.25)


def ensure_db_and_password(container_name, db, password):
    exists_proc = run_cmd(
        [
            'docker', 'exec', container_name,
            'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'postgres',
            '-X', '-tAc', f"SELECT 1 FROM pg_database WHERE datname = '{db}';",
        ],
    )
    if exists_proc.stdout.strip() != '1':
        run_cmd(
            [
                'docker', 'exec', container_name,
                'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'postgres',
                '-X', '-v', 'ON_ERROR_STOP=1',
                '-c', f'CREATE DATABASE "{db}";',
            ],
        )
    # Apply persisted password every boot so verify-full TCP auth stays synchronized.
    run_cmd(
        [
            'docker', 'exec', container_name,
            'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'postgres',
            '-X', '-v', 'ON_ERROR_STOP=1',
            '-c', f"ALTER USER postgres WITH PASSWORD '{password}';",
        ],
    )


def cmd_up(args):
    stand_dir = Path(args.stand_dir).resolve()
    stand_dir.mkdir(parents=True, exist_ok=True)
    safe_chmod(stand_dir, 0o700)

    tls_dir = stand_dir / 'tls'
    pgdata = stand_dir / 'pgdata'
    if not pgdata.exists():
        pgdata.mkdir(parents=True, exist_ok=True)
        safe_chmod(pgdata, 0o700)

    ca_crt, server_key, server_crt = ensure_tls_material(tls_dir)
    password = ensure_pg_password(stand_dir)

    running = inspect_container_running(args.container_name)
    if running is True:
        wait_for_pg_ready(args.container_name)
        ensure_db_and_password(args.container_name, args.db, password)
        write_pg_env(stand_dir, args.port, args.db, password, ca_crt)
        print(
            json.dumps(
                {
                    'action': 'up',
                    'reused': True,
                    'container': args.container_name,
                    'pg_port': args.port,
                    'db': args.db,
                }
            )
        )
        return 0

    if running is False:
        run_cmd(['docker', 'rm', '-f', args.container_name], check=False)

    run_cmd(
        [
            'docker', 'create',
            '--name', args.container_name,
            '-v', f'{pgdata}:/var/lib/postgresql/data',
            '-p', f'127.0.0.1:{args.port}:5432',
            '-e', 'POSTGRES_HOST_AUTH_METHOD=trust',
            PG_IMAGE,
            'sh', '-c',
            'chown postgres:postgres /tmp/server.key /tmp/server.crt; '
            'chmod 600 /tmp/server.key; '
            'exec docker-entrypoint.sh postgres -c ssl=on '
            '-c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key',
        ],
    )
    run_cmd(['docker', 'cp', str(server_key), f'{args.container_name}:/tmp/server.key'])
    run_cmd(['docker', 'cp', str(server_crt), f'{args.container_name}:/tmp/server.crt'])
    run_cmd(['docker', 'start', args.container_name])

    wait_for_pg_ready(args.container_name)
    ensure_db_and_password(args.container_name, args.db, password)
    write_pg_env(stand_dir, args.port, args.db, password, ca_crt)
    print(
        json.dumps(
            {
                'action': 'up',
                'reused': False,
                'container': args.container_name,
                'pg_port': args.port,
                'db': args.db,
            }
        )
    )
    return 0


def purge_pgdata(stand_dir):
    pgdata = stand_dir / 'pgdata'
    if not pgdata.exists():
        return
    try:
        shutil.rmtree(pgdata)
    except OSError:
        # Container postgres user (UID 70 in alpine) may own pgdata files on Linux hosts.
        run_cmd(
            [
                'docker', 'run', '--rm',
                '-v', f'{stand_dir}:/work',
                PG_IMAGE,
                'sh', '-c', 'rm -rf /work/pgdata',
            ],
            check=False,
        )
        if pgdata.exists():
            shutil.rmtree(pgdata, ignore_errors=True)


def cmd_down(args):
    stand_dir = Path(args.stand_dir).resolve()
    run_cmd(['docker', 'rm', '-f', args.container_name], check=False)
    if args.purge:
        purge_pgdata(stand_dir)
    print(
        json.dumps(
            {
                'action': 'down',
                'container': args.container_name,
                'purged': bool(args.purge),
            }
        )
    )
    return 0


def cmd_status(args):
    running = inspect_container_running(args.container_name) is True
    pg_ready = False
    if running:
        probe = run_cmd(
            ['docker', 'exec', args.container_name, 'pg_isready', '-h', '127.0.0.1', '-U', 'postgres'],
            check=False,
        )
        pg_ready = probe.returncode == 0
    print(
        json.dumps(
            {
                'container_running': running,
                'pg_ready': pg_ready,
                'pg_port': args.port,
                'db': args.db,
            }
        )
    )
    return 0


def build_parser():
    parser = argparse.ArgumentParser(description='STAND-01 TLS PostgreSQL controller')
    sub = parser.add_subparsers(dest='command', required=True)

    for name in ('up', 'down', 'status'):
        sp = sub.add_parser(name)
        sp.add_argument('--stand-dir', required=True, help='Path to STAND-01 state directory')
        sp.add_argument('--port', type=int, default=55432, help='Loopback PostgreSQL port')
        sp.add_argument('--db', default='stand01_core', help='PostgreSQL database name')
        sp.add_argument(
            '--container-name',
            default='genezis-stand01-pg',
            help='Docker container name',
        )
        if name == 'down':
            sp.add_argument(
                '--purge',
                action='store_true',
                help='Remove persisted pgdata directory after stopping container',
            )
    return parser


def main():
    parser = build_parser()
    args = parser.parse_args()

    if not (1024 <= args.port <= 65535):
        raise ValueError(f'invalid port {args.port}')
    if not SAFE_DB_RE.fullmatch(args.db):
        raise ValueError(f'invalid database name {args.db}')
    if not SAFE_CONTAINER_RE.fullmatch(args.container_name):
        raise ValueError(f'invalid container name {args.container_name}')

    if args.command == 'up':
        return cmd_up(args)
    if args.command == 'down':
        return cmd_down(args)
    if args.command == 'status':
        return cmd_status(args)
    return 1


if __name__ == '__main__':
    try:
        sys.exit(main())
    except Exception as exc:
        print(f'PG_STAND_CTL_ERROR: {type(exc).__name__}: {exc}', file=sys.stderr)
        sys.exit(1)
