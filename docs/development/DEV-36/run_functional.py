"""DEV-36 Stream 10 functional CI runner: pinned Node 22.14.0 + Mini App typecheck/build (verified vendored telegram-web-app.js, zero .map), locked Rust workspace unit tests + DEV-25..35 compile smoke + release genezis-core, isolated TLS verify-full PG (dev36_core), real headless Chromium CDP suite + DEV36_PORTAL_MATRIX_JSON (24 features) + 10 distinct validated clean PNG screenshots."""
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
import urllib.parse
import urllib.request
import uuid
import zlib


NODE_VERSION = 'v22.14.0'
NODE_DIST_URL = 'https://nodejs.org/dist/v22.14.0/node-v22.14.0-linux-x64.tar.xz'
NODE_DIST_SHA256 = '69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec'

VENDOR_TG_JS_BYTES = 127770
VENDOR_TG_JS_SHA256 = 'baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267'

PNG_MAGIC = b'\x89PNG\r\n\x1a\n'
MAX_STDOUT_BYTES = 240 * 1024
MAX_PORTAL_MATRIX_BYTES = 24 * 1024
MAX_SCREENSHOT_COUNT = 20
MAX_SCREENSHOT_FILE_BYTES = 2 * 1024 * 1024
MAX_SCREENSHOT_TOTAL_BYTES = 20 * 1024 * 1024
MIN_SCREENSHOT_DIM = 100
MAX_SCREENSHOT_DIM = 4096
DISALLOWED_PNG_CHUNKS = frozenset({b'tEXt', b'zTXt', b'iTXt'})
SCREENSHOT_NAME_RE = re.compile(r'\A[a-z0-9_-]{1,64}\.png\Z')

REQUIRED_DEV36_FEATURES = (
    'FC-SUPPORT-CREATE',
    'FC-SUPPORT-LIST',
    'FC-SUPPORT-ASSIGN',
    'FC-SUPPORT-REPLY',
    'FC-SUPPORT-ESCALATE',
    'FC-SUPPORT-CLOSE',
    'FC-SUPPORT-REOPEN',
    'FC-SUPPORT-APPEAL',
    'FC-SUPPORT-HOURS',
    'FC-DIAG-CASE-LINK',
    'FC-OP-JIT',
    'FC-PROFILE-CREATE',
    'FC-PROFILE-READ',
    'FC-PROFILE-UPDATE',
    'FC-PROFILE-PUBLISH',
    'FC-PROFILE-WITHDRAW',
    'FC-PROFILE-DELETE',
    'FC-HANDLE-AVAILABILITY',
    'FC-HANDLE-CLAIM',
    'FC-HANDLE-RELEASE',
    'FC-HANDLE-REISSUE',
    'FC-PLAN-ENTITLEMENT',
    'FC-PLAN-QUOTA',
    'FC-PLAN-CHANGE',
)

REQUIRED_DEV36_BOOLEANS = (
    'support_visibility_isolated',
    'appeal_measure_isolated',
    'op_jit_independent_verified',
    'profile_uid_separated',
    'handle_reissue_generation_verified',
    'plan_downgrade_preserved',
    'entitlement_no_admin_escalation',
    'restart_persisted',
)

# (filename, min_width, min_height, exact_width_or_none)
REQUIRED_SCREENSHOTS = (
    ('01_support_workspace.png', 320, 320, None),
    ('02_support_lifecycle.png', 320, 320, None),
    ('03_support_appeal.png', 320, 320, None),
    ('04_op_case_diagnostics.png', 320, 320, None),
    ('05_profile_privacy.png', 320, 320, None),
    ('06_handle_registry.png', 320, 320, None),
    ('07_plans_entitlements.png', 320, 320, None),
    ('08_mobile_320px.png', 320, 320, 320),
    ('09_desktop_portal.png', 1200, 600, None),
    ('10_english_portal.png', 320, 320, None),
)

SAFE_DIAG_TAG_RE = re.compile(r'^[A-Za-z0-9._-]{1,64}$')

SENSITIVE_TEXT_PATTERNS = (
    re.compile(r'(?i)set-cookie\s*:'),
    re.compile(r'(?i)\bcookie\s*:'),
    re.compile(r'(?i)authorization\s*:\s*bearer\b'),
    re.compile(r'(?i)\bpostgres(?:ql)?://'),
    re.compile(r'-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----'),
    re.compile(r'\bDEV14_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV26_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV27_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV28_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV29_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV30_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV31_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV32_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV33_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV34_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV35_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\bDEV36_TEST:[A-Za-z0-9_\-./+=]*'),
    re.compile(r'\b\d{6,}:[A-Za-z0-9_-]{20,}\b'),
    re.compile(r'gh[pousr]_[A-Za-z0-9_]{20,}'),
    re.compile(r'github_pat_[A-Za-z0-9_]{20,}'),
    re.compile(r'\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b'),
    re.compile(
        r'(?i)(?:session_mac|bot_token|access_token|refresh_token|secret_key|private_key)'
        r'["\']?\s*[:=]\s*["\']?[A-Za-z0-9+/=._-]{16,}'
    ),
)


def classify_safe_failure(stage, stdout_bytes, stderr_bytes, exc):
    """Return one strictly bounded [A-Za-z0-9._-]{1,64} diagnostic tag without raw paths or secrets."""
    fallback = type(exc).__name__
    msg = str(exc)
    msg_lower = msg.lower()
    if 'private material' in msg_lower or 'sensitive output' in msg_lower:
        return 'PRIVATE_OUTPUT_WITHHELD'
    if 'missing asserted criterion' in msg_lower:
        return 'MISSING_CRITERION_MARKER'
    if 'telegram_live_gui_not_run' in msg_lower:
        return 'MISSING_LIVE_GUI_MARKER'
    if 'portal matrix' in msg_lower or 'dev36_portal_matrix_json' in msg_lower:
        return 'INVALID_PORTAL_MATRIX'
    if 'duplicate screenshot sha256' in msg_lower:
        return 'DUPLICATE_SCREENSHOT_HASH'
    if 'screenshot' in msg_lower:
        return 'SCREENSHOT_VERIFICATION_FAILED'
    if 'node sha256' in msg_lower:
        return 'NODE_SHA256_MISMATCH'
    if 'telegram-web-app.js' in msg_lower:
        return 'VENDOR_TG_JS_MISMATCH'
    if 'chromium' in msg_lower or 'chrome' in msg_lower:
        return 'CHROME_NOT_FOUND'
    if 'source map' in msg_lower:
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
        r'DEV36_BROWSER_FAIL:\s*(?:ASSERTION_FAILED:\s*)?(C\d{2}(?:_[A-Z0-9_]{1,24})?)',
        text,
    )
    m_test = re.search(r'test\s+([A-Za-z0-9_:]+)\s+\.\.\.\s+FAILED', text)

    tag = None
    if stage == 'dev36-functional' and m_browser_fail:
        tag = f'BROWSER_FAIL_{m_browser_fail.group(1)}'
    elif stage == 'dev36-functional' and m_panic:
        passed = re.findall(r'DEV36_CRITERION_(\d{2})=PASS', stdout_text)
        last_c = passed[-1] if passed else '00'
        tag = f'PANIC_36_C{last_c}_{m_panic.group(1)}_{m_panic.group(2)}'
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
        m_ts = re.search(
            r'(?:^|[/\\\s])([A-Za-z0-9_.-]+\.tsx?)(?:\((\d+),\d+\):|:(\d+):\d+\s*-)\s*error\s*(TS\d+)',
            text,
            re.MULTILINE,
        )
        m_err_code = re.search(
            r'error\[(E\d{4})\][^\n]*\n\s*-->\s*(?:[^:\n]*[/\\])?([A-Za-z0-9_.-]+\.rs):(\d+)',
            text,
        )
        if m_ts:
            ts_line = m_ts.group(2) or m_ts.group(3)
            tag = f'{m_ts.group(4)}_{m_ts.group(1)}_{ts_line}'
        elif m_err_code:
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
                m_ts_only = re.search(r'\berror\s+(TS\d{4,})\b', text)
                if m_code_only:
                    tag = m_code_only.group(1)
                elif m_ts_only:
                    tag = m_ts_only.group(1)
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


def _reject_duplicate_keys(pairs):
    obj = {}
    for k, v in pairs:
        if k in obj:
            raise ValueError('duplicate key in DEV36_PORTAL_MATRIX_JSON')
        obj[k] = v
    return obj


def _reject_json_constant(token):
    raise ValueError(f'invalid JSON constant {token} in DEV36_PORTAL_MATRIX_JSON')


def _is_feature_passed(val):
    if val is True:
        return True
    if isinstance(val, str) and val.upper() == 'PASS':
        return True
    if isinstance(val, dict):
        if val.get('passed') is True:
            return True
        status = val.get('status')
        if isinstance(status, str) and status.upper() == 'PASS':
            return True
    return False


def validate_portal_matrix_line(stdout_bytes, private_values):
    """Locate and validate bounded, leak-free single-line DEV36_PORTAL_MATRIX_JSON=<json> in stdout."""
    prefix = b'DEV36_PORTAL_MATRIX_JSON='
    matches = []
    for raw_line in stdout_bytes.splitlines():
        idx = raw_line.find(prefix)
        if idx != -1:
            matches.append(raw_line[idx + len(prefix) :].strip())
    if not matches:
        raise ValueError('missing DEV36_PORTAL_MATRIX_JSON marker')
    payload = matches[-1]
    if not payload or len(payload) > MAX_PORTAL_MATRIX_BYTES:
        raise ValueError('DEV36_PORTAL_MATRIX_JSON size out of bounds')
    if contains_sensitive_output(payload, private_values):
        raise ValueError('private material in DEV36_PORTAL_MATRIX_JSON; withheld')
    try:
        decoded = payload.decode('utf-8')
        parsed = json.loads(
            decoded,
            object_pairs_hook=_reject_duplicate_keys,
            parse_constant=_reject_json_constant,
        )
    except json.JSONDecodeError as exc:
        raise ValueError('invalid DEV36_PORTAL_MATRIX_JSON payload') from exc
    except ValueError:
        raise
    except Exception as exc:
        raise ValueError('invalid DEV36_PORTAL_MATRIX_JSON payload') from exc
    if not isinstance(parsed, dict) or not parsed:
        raise ValueError('DEV36_PORTAL_MATRIX_JSON must be a non-empty JSON object')

    features = parsed.get('features')
    if isinstance(features, dict):
        for feat in REQUIRED_DEV36_FEATURES:
            if feat not in features or not _is_feature_passed(features[feat]):
                raise ValueError(f'DEV36_PORTAL_MATRIX_JSON missing or failing feature {feat}')
    elif isinstance(features, list):
        feat_set = {item for item in features if isinstance(item, str)}
        for feat in REQUIRED_DEV36_FEATURES:
            if feat not in feat_set:
                raise ValueError(f'DEV36_PORTAL_MATRIX_JSON missing feature {feat}')
    else:
        raise ValueError('DEV36_PORTAL_MATRIX_JSON missing required features field')

    for bool_field in REQUIRED_DEV36_BOOLEANS:
        if parsed.get(bool_field) is not True:
            raise ValueError(f'DEV36_PORTAL_MATRIX_JSON {bool_field} must be true')

    scenarios_count = parsed.get('scenarios_count')
    if (
        not isinstance(scenarios_count, int)
        or isinstance(scenarios_count, bool)
        or scenarios_count != 10
    ):
        raise ValueError('DEV36_PORTAL_MATRIX_JSON scenarios_count must be 10')

    matrix = parsed.get('matrix')
    if not isinstance(matrix, dict) or len(matrix) < 10:
        raise ValueError('DEV36_PORTAL_MATRIX_JSON matrix must have at least 10 entries')
    for k, v in matrix.items():
        if not _is_feature_passed(v):
            raise ValueError(f'DEV36_PORTAL_MATRIX_JSON matrix check failed: {k}')

    return parsed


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
                headers={'User-Agent': 'genezis-dev36-ci/1.0'},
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
    extract_root_resolved = extract_root.resolve()
    with tarfile.open(tarball, mode='r:xz') as tf:
        for member in tf.getmembers():
            member_path = (extract_root / member.name).resolve()
            try:
                member_path.relative_to(extract_root_resolved)
            except ValueError as exc:
                raise ValueError('unsafe tar member path') from exc
        if hasattr(tarfile, 'tar_filter'):
            tf.extractall(path=extract_root, filter='tar')
        else:
            tf.extractall(path=extract_root)

    node_bin_dir = extract_root / 'node-v22.14.0-linux-x64' / 'bin'
    node_exe = node_bin_dir / 'node'
    npm_exe = node_bin_dir / 'npm'
    npx_exe = node_bin_dir / 'npx'
    if not node_exe.is_file() or not npm_exe.is_file() or not npx_exe.is_file():
        raise ValueError('extracted node/npm/npx binaries missing')
    return node_bin_dir, node_exe, npm_exe, npx_exe


def locate_chromium():
    for env_key in (
        'DEV36_TEST_CHROME_BIN',
        'DEV36_CHROME_BIN',
        'DEV35_TEST_CHROME_BIN',
        'DEV35_CHROME_BIN',
        'DEV34_TEST_CHROME_BIN',
        'DEV34_CHROME_BIN',
        'DEV33_TEST_CHROME_BIN',
        'DEV33_CHROME_BIN',
        'DEV32_TEST_CHROME_BIN',
        'DEV32_CHROME_BIN',
        'DEV31_CHROME_BIN',
        'DEV30_CHROME_BIN',
        'DEV29_CHROME_BIN',
        'DEV28_CHROME_BIN',
        'DEV27_CHROME_BIN',
        'DEV26_CHROME_BIN',
        'DEV25_CHROME_BIN',
    ):
        explicit = os.environ.get(env_key, '').strip()
        if explicit and Path(explicit).is_file():
            return explicit
    for candidate in ('google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser'):
        found = shutil.which(candidate)
        if found:
            return found
    raise RuntimeError('chromium executable not found in PATH or DEV36_CHROME_BIN')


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
    if not dist_dir.is_dir() or dist_dir.is_symlink():
        raise ValueError('mini-app dist directory missing')
    index_html = dist_dir / 'index.html'
    vendor_js = dist_dir / 'vendor' / 'telegram-web-app.js'
    if not index_html.is_file() or index_html.is_symlink():
        raise ValueError('mini-app dist/index.html missing')
    if not vendor_js.is_file() or vendor_js.is_symlink():
        raise ValueError('mini-app dist/vendor/telegram-web-app.js missing')
    actual_size = vendor_js.lstat().st_size
    actual_sha = sha256_file(vendor_js)
    if actual_size != VENDOR_TG_JS_BYTES or actual_sha.lower() != VENDOR_TG_JS_SHA256.lower():
        raise ValueError(
            f'vendored telegram-web-app.js mismatch: size={actual_size} sha256={actual_sha}'
        )
    assets_dir = dist_dir / 'assets'
    js_files = list(assets_dir.glob('*.js')) if assets_dir.is_dir() else []
    css_files = list(assets_dir.glob('*.css')) if assets_dir.is_dir() else []
    if not js_files or not css_files:
        raise ValueError('mini-app dist/assets missing hashed JS or CSS')
    map_files = list(dist_dir.rglob('*.map'))
    if map_files:
        raise ValueError('unexpected source map files in mini-app dist')


def validate_and_strip_png_bytes(raw_bytes, name, min_w, min_h, exact_w=None):
    """Verify PNG signature/CRC/IHDR/IDAT/IEND/bounds and strip any tEXt/zTXt/iTXt chunks."""
    if not isinstance(raw_bytes, (bytes, bytearray)):
        raise ValueError(f'screenshot {name} invalid bytes')
    data = bytes(raw_bytes)
    if len(data) <= 64 or len(data) > MAX_SCREENSHOT_FILE_BYTES:
        raise ValueError(f'screenshot {name} invalid size {len(data)}')
    if not data.startswith(PNG_MAGIC):
        raise ValueError(f'screenshot {name} invalid PNG signature')

    offset = len(PNG_MAGIC)
    width = None
    height = None
    saw_ihdr = False
    saw_idat = False
    saw_iend = False
    chunk_index = 0
    stripped_chunks = 0
    kept_chunks = []

    while offset < len(data):
        if offset + 12 > len(data):
            raise ValueError(f'screenshot {name} truncated PNG chunk')
        length = struct.unpack('>I', data[offset : offset + 4])[0]
        chunk_type = data[offset + 4 : offset + 8]
        chunk_data_start = offset + 8
        chunk_data_end = chunk_data_start + length
        crc_end = chunk_data_end + 4
        if crc_end > len(data):
            raise ValueError(f'screenshot {name} truncated PNG chunk payload')

        expected_crc = struct.unpack('>I', data[chunk_data_end:crc_end])[0]
        actual_crc = zlib.crc32(data[offset + 4 : chunk_data_end]) & 0xFFFFFFFF
        if actual_crc != expected_crc:
            raise ValueError(f'screenshot {name} invalid PNG CRC')

        if chunk_index == 0:
            if chunk_type != b'IHDR' or length != 13:
                raise ValueError(f'screenshot {name} invalid IHDR chunk')
            width, height = struct.unpack('>II', data[chunk_data_start : chunk_data_start + 8])
            if not (MIN_SCREENSHOT_DIM <= width <= MAX_SCREENSHOT_DIM) or not (
                MIN_SCREENSHOT_DIM <= height <= MAX_SCREENSHOT_DIM
            ):
                raise ValueError(f'screenshot {name} dims {width}x{height} out of CI bounds')
            if exact_w is not None and width != exact_w:
                raise ValueError(f'screenshot {name} width {width} must equal {exact_w}')
            if width < min_w or height < min_h:
                raise ValueError(f'screenshot {name} dims {width}x{height} below {min_w}x{min_h}')
            saw_ihdr = True
            kept_chunks.append(data[offset:crc_end])
        elif chunk_type in DISALLOWED_PNG_CHUNKS:
            stripped_chunks += 1
        elif chunk_type == b'IDAT':
            saw_idat = True
            kept_chunks.append(data[offset:crc_end])
        elif chunk_type == b'IEND':
            if length != 0 or crc_end != len(data):
                raise ValueError(f'screenshot {name} invalid IEND chunk')
            saw_iend = True
            kept_chunks.append(data[offset:crc_end])
            offset = crc_end
            break
        else:
            kept_chunks.append(data[offset:crc_end])

        chunk_index += 1
        offset = crc_end

    if (
        not saw_ihdr
        or not saw_idat
        or not saw_iend
        or width is None
        or height is None
        or offset != len(data)
    ):
        raise ValueError(f'screenshot {name} incomplete PNG structure')

    clean_bytes = data if stripped_chunks == 0 else (PNG_MAGIC + b''.join(kept_chunks))
    if len(clean_bytes) <= 64 or len(clean_bytes) > MAX_SCREENSHOT_FILE_BYTES:
        raise ValueError(f'screenshot {name} sanitized size {len(clean_bytes)} out of bounds')

    meta = {
        'bytes': len(clean_bytes),
        'width': width,
        'height': height,
        'sha256': hashlib.sha256(clean_bytes).hexdigest(),
        'stripped_text_chunks': stripped_chunks,
    }
    return clean_bytes, meta


def sanitize_and_stage_pngs(raw_dir, output_screenshots_dir):
    """Validate all 10 required PNGs (distinct SHA-256s), strip text chunks, and stage cleanly."""
    if raw_dir.is_symlink() or not raw_dir.is_dir():
        raise ValueError('raw screenshot directory missing')
    if len(REQUIRED_SCREENSHOTS) > MAX_SCREENSHOT_COUNT:
        raise ValueError('required screenshot count exceeds CI budget')

    expected_names = {name for name, _, _, _ in REQUIRED_SCREENSHOTS}
    found_entries = list(raw_dir.iterdir())
    found_names = set()
    for entry in found_entries:
        if entry.is_symlink() or entry.is_dir() or not entry.is_file():
            raise ValueError(f'invalid non-regular screenshot entry {entry.name}')
        found_names.add(entry.name)

    missing = sorted(expected_names - found_names)
    unexpected = sorted(found_names - expected_names)
    if missing:
        raise ValueError(f'missing required screenshot files: {",".join(missing)}')
    if unexpected:
        raise ValueError(f'unexpected extra screenshot files: {",".join(unexpected)}')

    staged_items = []
    seen_hashes = {}
    total_bytes = 0
    for shot_name, min_w, min_h, exact_w in REQUIRED_SCREENSHOTS:
        if not SCREENSHOT_NAME_RE.fullmatch(shot_name):
            raise ValueError(f'invalid screenshot filename {shot_name}')
        src_path = raw_dir / shot_name
        clean_bytes, meta = validate_and_strip_png_bytes(
            src_path.read_bytes(), shot_name, min_w, min_h, exact_w=exact_w
        )
        digest = meta['sha256']
        if digest in seen_hashes:
            raise ValueError(f'duplicate screenshot sha256: {seen_hashes[digest]} and {shot_name}')
        seen_hashes[digest] = shot_name
        total_bytes += len(clean_bytes)
        if total_bytes > MAX_SCREENSHOT_TOTAL_BYTES:
            raise ValueError(f'screenshot total bytes {total_bytes} exceeds CI budget')
        staged_items.append((shot_name, clean_bytes, meta))

    if output_screenshots_dir.exists() or output_screenshots_dir.is_symlink():
        raise ValueError('output screenshot directory already exists')
    output_screenshots_dir.mkdir(parents=False, exist_ok=False)

    shot_meta = {}
    for shot_name, clean_bytes, meta in staged_items:
        dst_path = output_screenshots_dir / shot_name
        if dst_path.is_symlink():
            raise ValueError(f'unexpected symlink at screenshot target {shot_name}')
        dst_path.write_bytes(clean_bytes)
        shot_meta[shot_name] = meta
    return shot_meta


def enrich_verified_stdout(stdout_bytes, shot_meta):
    """Ensure verified stdout contains DEV36_SCREENSHOT lines and TELEGRAM_LIVE_GUI_NOT_RUN=true."""
    out = stdout_bytes
    if out and not out.endswith(b'\n'):
        out += b'\n'
    extra_lines = []
    for shot_name, _, _, _ in REQUIRED_SCREENSHOTS:
        marker = f'DEV36_SCREENSHOT {shot_name}'.encode('utf-8')
        if marker not in out and shot_name in shot_meta:
            m = shot_meta[shot_name]
            extra_lines.append(
                f"DEV36_SCREENSHOT {shot_name} bytes={m['bytes']} "
                f"dims={m['width']}x{m['height']} sha256={m['sha256']}\n".encode('utf-8')
            )
    if b'TELEGRAM_LIVE_GUI_NOT_RUN=true' not in out:
        extra_lines.append(b'TELEGRAM_LIVE_GUI_NOT_RUN=true\n')
    return out + b''.join(extra_lines) if extra_lines else stdout_bytes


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
    output_screenshots_dir = output / 'screenshots'

    steps = []
    containers = []
    stage = 'preflight'
    last_cmd_stdout = b''
    last_cmd_stderr = b''
    gui_executed = False
    result = dict(
        status='FAILED',
        audit_2='NOT_REQUIRED_FOR_FUNCTIONAL_TEST',
        production_ready=False,
        achieved_level='NONE',
        TELEGRAM_LIVE_GUI_NOT_RUN=True,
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
        b'DEV14_TEST:',
        b'DEV26_TEST:',
        b'DEV27_TEST:',
        b'DEV28_TEST:',
        b'DEV29_TEST:',
        b'DEV30_TEST:',
        b'DEV31_TEST:',
        b'DEV32_TEST:',
        b'DEV33_TEST:',
        b'DEV34_TEST:',
        b'DEV35_TEST:',
        b'DEV36_TEST:',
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

    with tempfile.TemporaryDirectory(prefix='dev36-functional-private-') as tmp:
        private = Path(tmp)
        raw_screenshots_dir = private / 'raw_screenshots'
        raw_screenshots_dir.mkdir(parents=True, exist_ok=True)
        work_dir = private / 'work'
        work_dir.mkdir(parents=True, exist_ok=True)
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
            node_bin_dir, node_exe, npm_exe, npx_exe = ensure_pinned_node(private)
            chrome_bin = locate_chromium()

            node_env = dict(os.environ)
            node_env['PATH'] = str(node_bin_dir) + os.pathsep + node_env.get('PATH', '')
            node_ver = command('node-version', [str(node_exe), '-v'], env=node_env, public=True).stdout.decode().strip()
            if node_ver != NODE_VERSION:
                raise ValueError(f'unexpected node version {node_ver}, expected {NODE_VERSION}')

            # 2. Typecheck & build apps/mini-app with pinned Node 22.14.0 and verify compiled dist.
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
                'tsc-check',
                [str(npx_exe), '--no-install', 'tsc', '--noEmit'],
                cwd=mini_app_dir,
                env=node_env,
                public=True,
                timeout=180,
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

            # 3. Locked Rust workspace unit tests + release genezis-core + DEV-25..35 compile smoke + dev36_functional.
            cargo_env = dict(os.environ, CARGO_TARGET_DIR=str(private / 'target'), CARGO_INCREMENTAL='0')
            for key in ('RUSTFLAGS', 'RUSTDOCFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER'):
                cargo_env.pop(key, None)

            cargo_step(
                'unit-workspace-lib',
                ['cargo', '+1.85.0', 'test', '--locked', '--workspace', '--lib'],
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

            cargo_step(
                'smoke-compile-dev25-dev35',
                [
                    'cargo', '+1.85.0', 'test',
                    '--locked', '--no-run',
                    '-p', 'genezis-runtime',
                    '--test', 'dev25_functional',
                    '--test', 'dev26_functional',
                    '--test', 'dev27_functional',
                    '--test', 'dev28_functional',
                    '--test', 'dev29_functional',
                    '--test', 'dev30_functional',
                    '--test', 'dev31_functional',
                    '--test', 'dev32_functional',
                    '--test', 'dev33_functional',
                    '--test', 'dev34_functional',
                    '--test', 'dev35_functional',
                    '--features', 'dev07-isolated-harness',
                ],
                cargo_env,
            )

            p_test36 = cargo_step(
                'build-dev36-functional',
                [
                    'cargo', '+1.85.0', 'test',
                    '--locked', '--no-run',
                    '-p', 'genezis-runtime',
                    '--test', 'dev36_functional',
                    '--features', 'dev07-isolated-harness',
                    '--message-format=json',
                ],
                cargo_env,
            )
            probe36_bin = extract_single_artifact_exe(p_test36.stdout, 'dev36_functional')

            # 4. Disposable TLS PostgreSQL 16.8-alpine container bound strictly to 127.0.0.1:0.
            suffix = uuid.uuid4().hex[:8]
            pg = f's10-dev36-pg-{suffix}'

            command(
                'ca',
                [
                    'openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(private / 'ca.key'),
                    '-out', str(private / 'ca.crt'),
                    '-days', '1',
                    '-subj', '/CN=DEV36 isolated synthetic CA',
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
                'pg-create-dev36-db',
                [
                    'docker', 'exec', pg,
                    'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'postgres',
                    '-X', '-v', 'ON_ERROR_STOP=1',
                    '-c', 'CREATE DATABASE dev36_core;',
                ],
            )
            blank_36 = command(
                'pg-blank-dev36-core',
                [
                    'docker', 'exec', pg,
                    'psql', '-h', '127.0.0.1', '-U', 'postgres', '-d', 'dev36_core',
                    '-X', '-tAc',
                    "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public';",
                ],
            )
            if blank_36.stdout.decode().strip() != '0':
                raise ValueError('expected blank dev36_core database')

            pg_password = secrets.token_urlsafe(24)
            private_values.append(pg_password.encode())

            ca_path_str = str(private / 'ca.crt')
            db_dsn = (
                f'postgresql://postgres:{urllib.parse.quote(pg_password, safe="")}@127.0.0.1:{pg_port}'
                f'/dev36_core?sslmode=verify-full&sslrootcert={urllib.parse.quote(ca_path_str, safe="/:")}'
            )
            private_values.append(db_dsn.encode())

            # 5. Execute dev36_functional (Core Instance #1 -> Chromium CDP -> SIGTERM restart -> persistence).
            stage = 'dev36-functional'
            e2e_script_rel = 'apps/mini-app/e2e/dev36_browser.mjs'
            func_env = dict(node_env)
            shared_vars = {
                'CORE_BIN': str(core_bin),
                'NODE_BIN': str(node_exe),
                'CHROME_BIN': str(chrome_bin),
                'REPO_ROOT': str(repo),
                'PG_HOST': '127.0.0.1',
                'PG_PORT': pg_port,
                'PG_DB': 'dev36_core',
                'PG_USER': 'postgres',
                'PG_PASSWORD': pg_password,
                'PG_CA_PATH': ca_path_str,
                'DB_DSN': db_dsn,
                'SCHEMA_10': str(schema_10),
                'SCHEMA_11': str(schema_11),
                'WORK_DIR': str(work_dir),
                'SCREENSHOT_DIR': str(raw_screenshots_dir),
                'E2E_SCRIPT': e2e_script_rel,
            }
            for suffix_key, val in shared_vars.items():
                func_env['DEV36_' + suffix_key] = val
                func_env['DEV36_TEST_' + suffix_key] = val

            argv36 = [
                str(probe36_bin),
                '--include-ignored',
                '--nocapture',
                '--test-threads=1',
            ]
            proc = subprocess.Popen(argv36, cwd=repo, env=func_env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                stdout36, stderr36 = proc.communicate(timeout=600)
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.communicate()
            steps.append(dict(step='dev36-functional', argv=argv36, actual_exit=proc.returncode))
            last_cmd_stdout = stdout36
            last_cmd_stderr = stderr36

            if contains_sensitive_output(stdout36, private_values) or contains_sensitive_output(
                stderr36, private_values
            ):
                last_cmd_stdout = b''
                last_cmd_stderr = b''
                raise ValueError('private material in functional output; withheld')

            (output / 'functional.stdout.txt').write_bytes(cap_bytes(stdout36))
            (output / 'functional.stderr.txt').write_bytes(cap_bytes(stderr36))

            if proc.returncode:
                raise ValueError('dev36_functional failed')
            if not re.search(rb'test result: ok\. [1-9]\d* passed; 0 failed; 0 ignored;', stdout36):
                raise ValueError('no actual passing dev36 test body')
            for number in range(1, 11):
                if (f'DEV36_CRITERION_{number:02d}=PASS').encode() not in stdout36:
                    raise ValueError('missing asserted criterion')
            if b'TELEGRAM_LIVE_GUI_NOT_RUN=true' not in stdout36:
                raise ValueError('missing TELEGRAM_LIVE_GUI_NOT_RUN=true marker')

            # 6. Validate bounded, leak-free single-line DEV36_PORTAL_MATRIX_JSON marker.
            stage = 'verify-portal-matrix'
            portal_matrix = validate_portal_matrix_line(stdout36, private_values)

            # 7. Verify all 10 rendered Chromium PNG screenshots (distinct SHA-256s), strip text chunks, and stage cleanly.
            stage = 'verify-screenshots'
            shot_meta = sanitize_and_stage_pngs(raw_screenshots_dir, output_screenshots_dir)

            enriched_stdout = enrich_verified_stdout(stdout36, shot_meta)
            if contains_sensitive_output(enriched_stdout, private_values):
                raise ValueError('private material in enriched functional output; withheld')
            (output / 'functional.stdout.txt').write_bytes(cap_bytes(enriched_stdout))

            gui_executed = True
            result.update(
                status='FUNCTIONAL_SCENARIOS_PASSED',
                criteria={str(n): 'PASS' for n in range(1, 11)},
                portal_matrix=portal_matrix,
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
        'tsc-check',
        'npm-build',
        'unit-workspace-lib',
        'build-core',
        'smoke-compile-dev25-dev35',
        'build-dev36-functional',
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

    func_exits = [row['actual_exit'] for row in steps if row['step'] == 'dev36-functional']
    if not func_exits:
        test_exit = None
    else:
        test_exit = func_exits[-1]

    # Strictly conforms to scripts/ci/run_functional_ci.py SUMMARY_ALLOWED_KEYS
    # (CI_RUN_MANIFEST.json is emitted by scripts/ci/run_functional_ci.py with audit_2="NOT_REQUIRED_FOR_FUNCTIONAL_TEST").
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
    print(json.dumps({k: v for k, v in result.items() if k not in ('steps', 'screenshots', 'portal_matrix')}))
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
