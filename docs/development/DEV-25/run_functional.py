"""DEV-25 Stream 9 functional CI runner: pinned Node 22.14.0 + Mini App build, locked Rust tests + release genezis-core, isolated TLS PG, real headless Chromium CDP suite + 10 verified PNG screenshots."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import struct
import subprocess
import tarfile
import tempfile
import time
import urllib.request
import uuid


NODE_VERSION = 'v22.14.0'
NODE_DIST_URL = 'https://nodejs.org/dist/v22.14.0/node-v22.14.0-linux-x64.tar.xz'
NODE_DIST_SHA256 = '69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec'
PNG_MAGIC = b'\x89PNG\r\n\x1a\n'
MAX_STDOUT_BYTES = 240 * 1024

REQUIRED_SCREENSHOTS = (
    ('01_owner_mobile.png', 320, 320),
    ('02_admin_mobile.png', 320, 320),
    ('03_moderator_mobile.png', 320, 320),
    ('04_member_mobile.png', 320, 320),
    ('05_applicant_visitor_mobile.png', 320, 320),
    ('06_ru_en_comparison.png', 320, 320),
    ('07_mobile_320px.png', 320, 320),
    ('08_desktop_responsive.png', 1200, 600),
    ('09_ui_states_error_offline.png', 320, 320),
    ('10_settings_reduced_motion.png', 320, 320),
)

SAFE_DIAG_TAG_RE = re.compile(r'^[A-Za-z0-9._-]{1,64}$')

SENSITIVE_TEXT_PATTERNS = (
    re.compile(r'(?i)set-cookie\s*:'),
    re.compile(r'(?i)\bcookie\s*:'),
    re.compile(r'(?i)authorization\s*:\s*bearer\b'),
    re.compile(r'(?i)\bpostgres(?:ql)?://'),
    re.compile(r'-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----'),
    re.compile(
        r'(?i)(?:session_mac|bot_token|access_token|refresh_token|secret_key|private_key)'
        r'["\']?\s*[:=]\s*["\']?[A-Za-z0-9+/=._-]{16,}'
    ),
)


def classify_safe_failure(stage, stdout_bytes, stderr_bytes, exc):
    """Return one strictly bounded [A-Za-z0-9._-]{1,64} diagnostic tag without raw paths or secrets."""
    fallback = type(exc).__name__
    msg = str(exc)
    if 'private material' in msg or 'sensitive output' in msg:
        return 'PRIVATE_OUTPUT_WITHHELD'
    if 'missing asserted criterion' in msg:
        return 'MISSING_CRITERION_MARKER'
    if 'screenshot' in msg.lower():
        return 'SCREENSHOT_VERIFICATION_FAILED'
    if 'node sha256' in msg.lower():
        return 'NODE_SHA256_MISMATCH'
    if 'chromium' in msg.lower() or 'chrome' in msg.lower():
        return 'CHROME_NOT_FOUND'
    if 'source map' in msg.lower():
        return 'UNEXPECTED_SOURCEMAP'

    rendered_chunks = []
    for raw_line in (stdout_bytes or b'').splitlines():
        if raw_line.startswith(b'{'):
            try:
                obj = json.loads(raw_line)
            except Exception:
                continue
            if isinstance(obj, dict) and obj.get('reason') == 'compiler-message':
                msg_obj = obj.get('message')
                if isinstance(msg_obj, dict) and isinstance(msg_obj.get('rendered'), str):
                    rendered_chunks.append(msg_obj['rendered'])

    stdout_text = (stdout_bytes or b'').decode('utf-8', errors='replace')
    stderr_text = (stderr_bytes or b'').decode('utf-8', errors='replace')
    text = '\n'.join(rendered_chunks) + '\n' + stdout_text + '\n' + stderr_text

    m_panic = re.search(
        r'panicked at [^:\n]*?(?:^|[/\\\s])([A-Za-z0-9_.-]+\.rs):(\d+):',
        text,
        re.MULTILINE,
    )
    m_browser_fail = re.search(
        r'DEV25_BROWSER_FAIL:\s*(?:ASSERTION_FAILED:\s*)?(C\d{2}(?:_[A-Z0-9_]{1,24})?)',
        text,
    )
    m_test = re.search(r'test\s+([A-Za-z0-9_:]+)\s+\.\.\.\s+FAILED', text)

    tag = None
    if stage == 'dev25-functional' and m_browser_fail:
        tag = f'BROWSER_FAIL_{m_browser_fail.group(1)}'
    elif stage == 'dev25-functional' and m_panic:
        passed = re.findall(r'DEV25_CRITERION_(\d{2})=PASS', stdout_text)
        last_c = passed[-1] if passed else '00'
        tag = f'PANIC_25_C{last_c}_{m_panic.group(1)}_{m_panic.group(2)}'
    elif m_test:
        clean_name = m_test.group(1).replace('::', '.')
        if m_panic:
            candidate = f'TEST_{clean_name}_L{m_panic.group(2)}'
            tag = candidate if len(candidate) <= 64 else f'PANIC_{m_panic.group(1)}_{m_panic.group(2)}'
        else:
            tag = f'TEST_{clean_name}'
    elif m_panic:
        tag = f'PANIC_{m_panic.group(1)}_{m_panic.group(2)}'
    else:
        m_err_code = re.search(
            r'error\[(E\d{4})\][^\n]*\n\s*-->\s*(?:[^:\n]*[/\\])?([A-Za-z0-9_.-]+\.rs):(\d+)',
            text,
        )
        if m_err_code:
            tag = f'{m_err_code.group(1)}_{m_err_code.group(2)}_{m_err_code.group(3)}'
        else:
            m_err = re.search(
                r'error:[^\n]*\n\s*-->\s*(?:[^:\n]*[/\\])?([A-Za-z0-9_.-]+\.rs):(\d+)',
                text,
            )
            if m_err:
                tag = f'ERR_{m_err.group(1)}_{m_err.group(2)}'
            else:
                m_code_only = re.search(r'error\[(E\d{4})\]', text)
                if m_code_only:
                    tag = m_code_only.group(1)
                elif re.search(r'the lock file .* needs to be updated', text):
                    tag = 'CARGO_LOCK_OUTDATED'
                elif 'no matching package named' in text:
                    tag = 'CARGO_PKG_NOT_FOUND'
                elif 'failed to select a version' in text:
                    tag = 'CARGO_RESOLVE_FAILED'

    if tag is not None:
        tag = tag[:64]
        if SAFE_DIAG_TAG_RE.fullmatch(tag):
            return tag
    return fallback if SAFE_DIAG_TAG_RE.fullmatch(fallback) else 'RuntimeError'


def contains_sensitive_output(blob, private_values):
    if any(val in blob for val in private_values):
        return True
    text = blob.decode('utf-8', errors='replace')
    return any(pat.search(text) for pat in SENSITIVE_TEXT_PATTERNS)


def sha256_file(path):
    h = hashlib.sha256()
    with path.open('rb') as fh:
        for chunk in iter(lambda: fh.read(65536), b''):
            h.update(chunk)
    return h.hexdigest()


def ensure_pinned_node(private_dir):
    """Download, SHA-256 verify, and extract pinned Node.js v22.14.0 linux-x64."""
    tarball = private_dir / 'node-v22.14.0-linux-x64.tar.xz'
    last_err = None
    for attempt in range(1, 4):
        try:
            req = urllib.request.Request(
                NODE_DIST_URL,
                headers={'User-Agent': 'genezis-dev25-ci/1.0'},
            )
            with urllib.request.urlopen(req, timeout=120) as resp, tarball.open('wb') as out:
                shutil.copyfileobj(resp, out)
            break
        except Exception as err:
            last_err = err
            if attempt < 3:
                time.sleep(attempt * 2)
    else:
        raise RuntimeError(f'failed to download pinned node: {last_err}')

    actual_sha = sha256_file(tarball)
    if actual_sha.lower() != NODE_DIST_SHA256.lower():
        raise ValueError(f'node sha256 mismatch: expected {NODE_DIST_SHA256}, got {actual_sha}')

    extract_root = private_dir / 'node-dist'
    extract_root.mkdir(parents=True, exist_ok=True)
    with tarfile.open(tarball, mode='r:xz') as tf:
        for member in tf.getmembers():
            member_path = (extract_root / member.name).resolve()
            if not str(member_path).startswith(str(extract_root.resolve())):
                raise ValueError('unsafe tar member path')
        tf.extractall(path=extract_root)

    node_bin_dir = extract_root / 'node-v22.14.0-linux-x64' / 'bin'
    node_exe = node_bin_dir / 'node'
    npm_exe = node_bin_dir / 'npm'
    if not node_exe.is_file() or not npm_exe.is_file():
        raise ValueError('extracted node/npm binaries missing')
    return node_bin_dir, node_exe, npm_exe


def locate_chromium():
    explicit = os.environ.get('DEV25_CHROME_BIN', '').strip()
    if explicit and Path(explicit).is_file():
        return explicit
    for candidate in ('google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser'):
        found = shutil.which(candidate)
        if found:
            return found
    raise RuntimeError('chromium executable not found in PATH or DEV25_CHROME_BIN')


def resolve_dev10_11_schemas(repo, schemas):
    """Resolve DEV-10 & DEV-11 isolated migration files (non-symlink regular files)."""
    default_10 = repo / 'docs/development/DEV-10/migrations/001_isolated_identity_session.sql'
    default_11 = repo / 'docs/development/DEV-11/migrations/001_isolated_mfa.sql'
    schema_10 = None
    schema_11 = None
    for s in schemas:
        if not s.is_file() or s.is_symlink():
            raise ValueError('missing schema')
        name = s.name.lower()
        if 'identity' in name or 'dev-10' in str(s).lower():
            schema_10 = s
        elif 'mfa' in name or 'dev-11' in str(s).lower():
            schema_11 = s
    if schema_10 is None:
        schema_10 = schemas[0] if len(schemas) >= 1 else default_10
    if schema_11 is None:
        schema_11 = schemas[1] if len(schemas) >= 2 else default_11
    for s in (schema_10, schema_11):
        if not s.is_file() or s.is_symlink():
            raise ValueError('missing schema')
    return schema_10, schema_11


def extract_single_artifact_exe(stdout_bytes, target_name):
    artifacts = [
        json.loads(line) for line in stdout_bytes.splitlines() if line.startswith(b'{')
    ]
    bins = {
        v['executable']
        for v in artifacts
        if v.get('reason') == 'compiler-artifact'
        and v.get('executable')
        and v['target']['name'] == target_name
    }
    if len(bins) != 1:
        raise ValueError(f'expected one built {target_name} binary')
    return next(iter(bins))


def verify_mini_app_dist(dist_dir):
    if not dist_dir.is_dir():
        raise ValueError('mini-app dist directory missing')
    index_html = dist_dir / 'index.html'
    vendor_js = dist_dir / 'vendor' / 'telegram-web-app.js'
    if not index_html.is_file() or index_html.is_symlink():
        raise ValueError('mini-app dist/index.html missing')
    if not vendor_js.is_file() or vendor_js.is_symlink():
        raise ValueError('mini-app dist/vendor/telegram-web-app.js missing')
    assets_dir = dist_dir / 'assets'
    js_files = list(assets_dir.glob('*.js')) if assets_dir.is_dir() else []
    css_files = list(assets_dir.glob('*.css')) if assets_dir.is_dir() else []
    if not js_files or not css_files:
        raise ValueError('mini-app dist/assets missing hashed JS or CSS')
    map_files = list(dist_dir.rglob('*.map'))
    if map_files:
        raise ValueError('unexpected source map files in mini-app dist')


def verify_png_file(path, min_w, min_h):
    if not path.is_file() or path.is_symlink():
        raise ValueError(f'missing screenshot file {path.name}')
    data = path.read_bytes()
    if len(data) <= 64 or data[:8] != PNG_MAGIC or data[12:16] != b'IHDR':
        raise ValueError(f'invalid PNG format for screenshot {path.name}')
    width, height = struct.unpack('>II', data[16:24])
    if width < min_w or height < min_h:
        raise ValueError(f'screenshot {path.name} dims {width}x{height} below {min_w}x{min_h}')
    return {'bytes': len(data), 'width': width, 'height': height, 'sha256': hashlib.sha256(data).hexdigest()}


def cap_bytes(data, limit=MAX_STDOUT_BYTES):
    if len(data) <= limit:
        return data
    marker = b'\n...[truncated]...\n'
    keep = (limit - len(marker)) // 2
    return data[:keep] + marker + data[-keep:]


def run(repo, output, schemas, source_override=None, tree_override=None):
    if output.exists():
        raise ValueError('output already exists; preserve the prior attempt')
    output.mkdir(parents=True)
    screenshots_dir = output / 'screenshots'
    screenshots_dir.mkdir(parents=True)

    steps = []
    containers = []
    stage = 'preflight'
    last_cmd_stdout = b''
    last_cmd_stderr = b''
    gui_executed = False
    result = dict(
        status='FAILED',
        production_ready=False,
        achieved_level='NONE',
        steps=steps,
    )
    private_values = [
        b'postgresql://',
        b'postgres://',
        b'-----BEGIN',
        b'PRIVATE KEY-----',
        b'genezis_session=',
        b'genezis_csrf=',
        b'Set-Cookie:',
        b'Authorization: Bearer',
    ]

    def command(name, argv, data=None, check=True, public=False, timeout=120, cwd=None, env=None):
        nonlocal stage, last_cmd_stdout, last_cmd_stderr
        stage = name
        last_cmd_stdout = b''
        last_cmd_stderr = b''
        p = subprocess.run(
            argv,
            cwd=cwd or repo,
            env=env,
            input=data,
            capture_output=True,
            timeout=timeout,
        )
        steps.append(dict(step=name, argv=argv, actual_exit=p.returncode))
        if public:
            if contains_sensitive_output(p.stdout, private_values) or contains_sensitive_output(
                p.stderr, private_values
            ):
                raise ValueError('private material in output; raw output withheld')
            (output / (name + '.stdout.txt')).write_bytes(cap_bytes(p.stdout))
            (output / (name + '.stderr.txt')).write_bytes(cap_bytes(p.stderr))
        if check and p.returncode:
            if not contains_sensitive_output(p.stdout, private_values) and not contains_sensitive_output(
                p.stderr, private_values
            ):
                last_cmd_stdout = p.stdout
                last_cmd_stderr = p.stderr
            raise ValueError(f'{name} failed')
        return p

    def cargo_step(name, argv, env, timeout=1800):
        nonlocal stage, last_cmd_stdout, last_cmd_stderr
        stage = name
        last_cmd_stdout = b''
        last_cmd_stderr = b''
        p = subprocess.run(argv, cwd=repo, env=env, capture_output=True, timeout=timeout)
        steps.append(dict(step=name, argv=argv, actual_exit=p.returncode))
        (output / (name + '.stdout.txt')).write_bytes(cap_bytes(p.stdout))
        (output / (name + '.stderr.txt')).write_bytes(cap_bytes(p.stderr))
        if p.returncode:
            last_cmd_stdout = p.stdout
            last_cmd_stderr = p.stderr
            raise ValueError(name + ' failed')
        return p

    with tempfile.TemporaryDirectory(prefix='dev25-functional-private-') as tmp:
        private = Path(tmp)
        try:
            result['source'] = (
                source_override
                if source_override
                else command('source', ['git', 'rev-parse', 'HEAD']).stdout.decode().strip()
            )
            result['tree'] = (
                tree_override
                if tree_override
                else command('tree', ['git', 'rev-parse', 'HEAD^{tree}']).stdout.decode().strip()
            )
            if command('clean', ['git', 'status', '--porcelain']).stdout:
                raise ValueError('commit the composed inputs before the single run')

            schema_10, schema_11 = resolve_dev10_11_schemas(repo, schemas)

            # 1. Pin & SHA-256 verify Node 22.14.0 + locate Chromium.
            stage = 'node-pin'
            node_bin_dir, node_exe, npm_exe = ensure_pinned_node(private)
            chrome_bin = locate_chromium()

            node_env = dict(os.environ)
            node_env['PATH'] = str(node_bin_dir) + os.pathsep + node_env.get('PATH', '')
            node_ver = command('node-version', [str(node_exe), '-v'], env=node_env, public=True).stdout.decode().strip()
            if node_ver != NODE_VERSION:
                raise ValueError(f'unexpected node version {node_ver}, expected {NODE_VERSION}')

            # 2. Build apps/mini-app with pinned Node 22.14.0 and verify compiled dist.
            mini_app_dir = repo / 'apps' / 'mini-app'
            command(
                'npm-ci',
                [str(npm_exe), 'ci', '--engine-strict'],
                cwd=mini_app_dir,
                env=node_env,
                public=True,
                timeout=300,
            )
            command(
                'npm-build',
                [str(npm_exe), 'run', 'build'],
                cwd=mini_app_dir,
                env=node_env,
                public=True,
                timeout=180,
            )
            stage = 'verify-mini-app-dist'
            verify_mini_app_dist(mini_app_dir / 'dist')

            # 3. Locked Rust unit tests + release genezis-core + dev25_functional test binary.
            cargo_env = dict(os.environ, CARGO_TARGET_DIR=str(private / 'target'), CARGO_INCREMENTAL='0')
            for key in ('RUSTFLAGS', 'RUSTDOCFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER'):
                cargo_env.pop(key, None)

            cargo_step(
                'unit-core-ops',
                ['cargo', '+1.85.0', 'test', '--locked', '-p', 'genezis-runtime', '--lib', 'core_ops::'],
                cargo_env,
            )
            cargo_step(
                'unit-authority',
                ['cargo', '+1.85.0', 'test', '--locked', '-p', 'genezis-runtime', '--lib', 'authority::'],
                cargo_env,
            )
            p_core = cargo_step(
                'build-core',
                [
                    'cargo', '+1.85.0', 'build',
                    '--locked', '--release',
                    '--bin', 'genezis-core',
                    '--message-format=json',
                ],
                cargo_env,
            )
            core_bin = extract_single_artifact_exe(p_core.stdout, 'genezis-core')

            p_test25 = cargo_step(
                'build-dev25-functional',
                [
                    'cargo', '+1.85.0', 'test',
                    '--locked', '--no-run',
                    '-p', 'genezis-runtime',
                    '--test', 'dev25_functional',
                    '--features', 'dev07-isolated-harness',
                    '--message-format=json',
                ],
                cargo_env,
            )
            probe25_bin = extract_single_artifact_exe(p_test25.stdout, 'dev25_functional')

            # 4. Disposable TLS PostgreSQL 16.8-alpine container bound strictly to 127.0.0.1:0.
            suffix = uuid.uuid4().hex[:8]
            pg = f's9-dev25-pg-{suffix}'

            command(
                'ca',
                [
                    'openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(private / 'ca.key'),
                    '-out', str(private / 'ca.crt'),
                    '-days', '1',
                    '-subj', '/CN=DEV25 isolated synthetic CA',
                    '-addext', 'basicConstraints=critical,CA:TRUE',
                    '-addext', 'keyUsage=critical,keyCertSign,cRLSign',
                ],
            )
            command(
                'leaf',
                [
                    'openssl', 'req', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(private / 'server.key'),
                    '-out', str(private / 'server.csr'),
                    '-subj', '/CN=localhost',
                ],
            )
            (private / 'ext').write_text(
                'subjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\n',
                encoding='utf-8',
            )
            command(
                'sign',
                [
                    'openssl', 'x509', '-req',
                    '-in', str(private / 'server.csr'),
                    '-CA', str(private / 'ca.crt'),
                    '-CAkey', str(private / 'ca.key'),
                    '-CAcreateserial',
                    '-out', str(private / 'server.crt'),
                    '-days', '1',
                    '-extfile', str(private / 'ext'),
                ],
            )

            command(
                'pg-create',
                [
                    'docker', 'create',
                    '--name', pg,
                    '--tmpfs', '/var/lib/postgresql/data',
                    '-p', '127.0.0.1:0:5432',
                    '-e', 'POSTGRES_HOST_AUTH_METHOD=trust',
                    'postgres:16.8-alpine',
                    'sh', '-c',
                    'chown postgres:postgres /tmp/server.key /tmp/server.crt; '
                    'chmod 600 /tmp/server.key; '
                    'exec docker-entrypoint.sh postgres -c ssl=on '
                    '-c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key',
                ],
            )
            containers.append(pg)
            for name in ('server.key', 'server.crt'):
                command('pg-copy-' + name, ['docker', 'cp', str(private / name), pg + ':/tmp/' + name])
            command('pg-start', ['docker', 'start', pg])

            deadline = time.monotonic() + 30
            while command(
                'pg-ready',
                ['docker', 'exec', pg, 'pg_isready', '-h', '127.0.0.1', '-U', 'postgres'],
                check=False,
            ).returncode:
                if time.monotonic() > deadline:
                    raise ValueError('PG not ready')
                time.sleep(0.2)

            port_out = command('pg-port', ['docker', 'port', pg, '5432/tcp']).stdout.decode().strip()
            m_port = re.search(r':(\d+)\s*$', port_out.splitlines()[0])
            if not m_port:
                raise ValueError('unable to resolve published postgres port')
            pg_port = m_port.group(1)

            command(
                'pg-create-dev25-db',
                [
                    'docker', 'exec', pg,
                    'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'postgres',
                    '-X', '-v', 'ON_ERROR_STOP=1',
                    '-c', 'CREATE DATABASE dev25_core;',
                ],
            )
            blank_25 = command(
                'pg-blank-dev25-core',
                [
                    'docker', 'exec', pg,
                    'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'dev25_core',
                    '-X', '-tAc',
                    "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public';",
                ],
            )
            if blank_25.stdout.decode().strip() != '0':
                raise ValueError('expected blank dev25_core database')

            pg_password = secrets.token_urlsafe(24)
            private_values.append(pg_password.encode())

            # 5. Execute dev25_functional (Core Instance #1 -> Chromium Phase 1 -> SIGTERM -> Core Instance #2 -> Phase 2).
            stage = 'dev25-functional'
            func_env = dict(node_env)
            func_env.update({
                'DEV25_CORE_BIN': str(core_bin),
                'DEV25_NODE_BIN': str(node_exe),
                'DEV25_CHROME_BIN': str(chrome_bin),
                'DEV25_REPO_ROOT': str(repo),
                'DEV25_PG_HOST': '127.0.0.1',
                'DEV25_PG_PORT': pg_port,
                'DEV25_PG_DB': 'dev25_core',
                'DEV25_PG_USER': 'postgres',
                'DEV25_PG_PASSWORD': pg_password,
                'DEV25_PG_CA_PATH': str(private / 'ca.crt'),
                'DEV25_SCHEMA_10': str(schema_10),
                'DEV25_SCHEMA_11': str(schema_11),
                'DEV25_WORK_DIR': str(private / 'work'),
                'DEV25_SCREENSHOT_DIR': str(screenshots_dir),
            })

            argv25 = [
                str(probe25_bin),
                '--exact', 'dev25_mini_app_shell_functional_test',
                '--nocapture',
                '--test-threads=1',
            ]
            proc = subprocess.Popen(argv25, cwd=repo, env=func_env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                stdout25, stderr25 = proc.communicate(timeout=420)
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.communicate()
            steps.append(dict(step='dev25-functional', argv=argv25, actual_exit=proc.returncode))
            last_cmd_stdout = stdout25
            last_cmd_stderr = stderr25

            if contains_sensitive_output(stdout25, private_values) or contains_sensitive_output(
                stderr25, private_values
            ):
                last_cmd_stdout = b''
                last_cmd_stderr = b''
                raise ValueError('private material in functional output; withheld')

            (output / 'functional.stdout.txt').write_bytes(cap_bytes(stdout25))
            (output / 'functional.stderr.txt').write_bytes(cap_bytes(stderr25))

            if proc.returncode:
                raise ValueError('dev25_functional failed')
            if not re.search(rb'test result: ok\. 1 passed; 0 failed; 0 ignored;', stdout25):
                raise ValueError('no actual single dev25 test body')
            for number in range(1, 11):
                if (f'DEV25_CRITERION_{number:02d}=PASS').encode() not in stdout25:
                    raise ValueError('missing asserted criterion')

            # 6. Verify all 10 rendered Chromium PNG screenshots.
            stage = 'verify-screenshots'
            shot_meta = {}
            for shot_name, min_w, min_h in REQUIRED_SCREENSHOTS:
                shot_meta[shot_name] = verify_png_file(screenshots_dir / shot_name, min_w, min_h)

            gui_executed = True
            result.update(
                status='FUNCTIONAL_SCENARIOS_PASSED',
                criteria={str(n): 'PASS' for n in range(1, 11)},
                screenshots=shot_meta,
            )
        except Exception as error:
            diag_class = classify_safe_failure(stage, last_cmd_stdout, last_cmd_stderr, error)
            result.update(status='FAILED', failed_stage=stage, failure_class=diag_class)
        finally:
            clean = True
            for container in reversed(containers):
                try:
                    rc = command(
                        'cleanup-container',
                        ['docker', 'rm', '-f', '-v', container],
                        check=False,
                    ).returncode
                    clean = (rc == 0) and clean
                except Exception:
                    clean = False
            result['cleanup_ok'] = clean
            if not clean:
                result['status'] = 'FAILED'
                result.setdefault('failed_stage', 'cleanup')
                result.setdefault('failure_class', 'CleanupError')

    (output / 'RESULT.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')

    build_steps = (
        'npm-ci',
        'npm-build',
        'unit-core-ops',
        'unit-authority',
        'build-core',
        'build-dev25-functional',
    )
    build_step_exits = [row['actual_exit'] for row in steps if row['step'] in build_steps]
    if not build_step_exits:
        build_exit = None
    elif any(code != 0 for code in build_step_exits):
        build_exit = next(code for code in build_step_exits if code != 0)
    elif len(build_step_exits) == len(build_steps):
        build_exit = 0
    else:
        build_exit = None

    func_exits = [row['actual_exit'] for row in steps if row['step'] == 'dev25-functional']
    if not func_exits:
        test_exit = None
    else:
        test_exit = func_exits[-1]

    summary = {
        'status': result['status'],
        'source': result.get('source'),
        'tree': result.get('tree'),
        'failed_stage': result.get('failed_stage'),
        'failure_class': result.get('failure_class'),
        'cleanup_ok': result['cleanup_ok'],
        'production_ready': False,
        'achieved_level': 'NONE',
        'build_exit': build_exit,
        'test_exit': test_exit,
        'GUI_NOT_RUN': not gui_executed,
    }
    if 'criteria' in result:
        summary['criteria'] = result['criteria']

    (output / 'RESULT_SUMMARY.json').write_text(
        json.dumps(summary, indent=2) + '\n',
        encoding='utf-8',
    )
    print(json.dumps({k: v for k, v in result.items() if k not in ('steps', 'screenshots')}))
    return 0 if result['status'] == 'FUNCTIONAL_SCENARIOS_PASSED' else 1


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[3])
    parser.add_argument('--output', '--output-dir', dest='output', type=Path, required=True)
    parser.add_argument('--schema', type=Path, action='append', default=[])
    parser.add_argument('--source', type=str, default=None)
    parser.add_argument('--tree', type=str, default=None)
    parser.add_argument('--run-once', action='store_true', default=False)
    args = parser.parse_args()
    raise SystemExit(
        run(
            args.repo.resolve(),
            args.output.resolve(),
            [p.resolve() for p in args.schema],
            source_override=args.source,
            tree_override=args.tree,
        )
    )
