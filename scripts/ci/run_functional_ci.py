"""Hardened isolated Linux CI wrapper for GENEZIS smoke and functional runs (no production secrets)."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import time
import uuid
import zlib


HEX40_RE = re.compile(r"\A[0-9a-f]{40}\Z")
RUN_LABEL_RE = re.compile(r"\A[A-Za-z0-9._-]{1,48}\Z")
DOCKER_IMAGE_RE = re.compile(r"\A[a-z0-9][a-z0-9._/:@-]{1,127}\Z")
DIAG_TAG_RE = re.compile(r"\A[A-Za-z0-9._-]{1,64}\Z")
CRITERION_KEY_RE = re.compile(r"\A[A-Za-z0-9._-]{1,32}\Z")
ERROR_TAG_RE = re.compile(r"\A[A-Za-z0-9._:-]{1,96}\Z")

ENV_VARS_TO_UNSET = (
    "RUSTFLAGS",
    "RUSTDOCFLAGS",
    "RUSTC_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER",
    "PYTHONOPTIMIZE",
    "PYTHONPATH",
)

MAX_SUMMARY_BYTES = 64 * 1024
MAX_STDOUT_BYTES = 256 * 1024
RUNNER_TIMEOUT_SECONDS = 2400

SCREENSHOT_NAME_RE = re.compile(r"\A[a-z0-9_-]{1,64}\.png\Z")
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
MAX_SCREENSHOT_COUNT = 20
MAX_SCREENSHOT_FILE_BYTES = 2 * 1024 * 1024
MAX_SCREENSHOT_TOTAL_BYTES = 20 * 1024 * 1024
MIN_SCREENSHOT_DIM = 100
MAX_SCREENSHOT_DIM = 4096
DISALLOWED_PNG_CHUNKS = frozenset({b"tEXt", b"zTXt", b"iTXt"})

SUMMARY_ALLOWED_KEYS = frozenset(
    {
        "status",
        "source",
        "tree",
        "criteria",
        "failed_stage",
        "failure_class",
        "cleanup_ok",
        "production_ready",
        "achieved_level",
        "build_exit",
        "test_exit",
        "GUI_NOT_RUN",
    }
)
SUMMARY_REQUIRED_KEYS = frozenset(
    {
        "status",
        "source",
        "tree",
        "cleanup_ok",
        "production_ready",
        "achieved_level",
        "build_exit",
        "test_exit",
    }
)
SUMMARY_ALLOWED_STATUSES = frozenset({"FUNCTIONAL_SCENARIOS_PASSED", "FAILED"})
CRITERION_ALLOWED_VALUES = frozenset({"PASS", "FAIL", "SKIPPED"})

STAGE_ALLOWED_BY_MODE: dict[str, frozenset[str]] = {
    "smoke": frozenset({"CI_RUN_MANIFEST.json"}),
    "functional": frozenset(
        {"CI_RUN_MANIFEST.json", "RESULT_SUMMARY.json", "functional.stdout.txt"}
    ),
}
FAILURE_MANIFEST_ALLOWED = frozenset({"CI_FAILURE_MANIFEST.json"})

SENSITIVE_STDOUT_PATTERNS: tuple[re.Pattern[str], ...] = (
    re.compile(r"postgresql://", re.IGNORECASE),
    re.compile(r"postgres://", re.IGNORECASE),
    re.compile(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----"),
    re.compile(r"gh[pousr]_[A-Za-z0-9_]{20,}"),
    re.compile(r"github_pat_[A-Za-z0-9_]{20,}"),
    re.compile(r"(?i)(authorization\s*:\s*bearer|set-cookie\s*:|cookie\s*:)"),
    re.compile(
        r"(?i)(session_mac|bot_token|access_token|refresh_token|secret_key|private_key)"
        r"\s*[:=]\s*['\"]?[A-Za-z0-9_\-./+=]{16,}"
    ),
)


class PreflightError(ValueError):
    """Fail-closed preflight, smoke, or staging validation error."""


def build_clean_env() -> dict[str, str]:
    """Return a copy of the process environment with untrusted override vars removed."""
    clean_env = dict(os.environ)
    for key in ENV_VARS_TO_UNSET:
        clean_env.pop(key, None)
    return clean_env


def _is_strict_int(value: object) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _reject_duplicate_keys(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise PreflightError("result_summary_duplicate_key")
        result[key] = value
    return result


def _reject_json_constant(token: str) -> object:
    raise PreflightError(f"result_summary_invalid_constant:{token}")


def _sanitize_error_tag(error: object) -> str:
    if isinstance(error, str) and ERROR_TAG_RE.fullmatch(error):
        return error
    return "unknown_failure"


def _clear_dir_contents(directory: Path) -> None:
    """Remove all files, symlinks, and subdirectories inside directory without deleting directory."""
    if directory.is_symlink():
        raise PreflightError("invalid_directory_symlink")
    if not directory.exists():
        return
    if not directory.is_dir():
        raise PreflightError("invalid_directory_not_dir")

    for entry in list(directory.iterdir()):
        if entry.is_symlink() or not entry.is_dir():
            entry.unlink()
        else:
            shutil.rmtree(entry)

    if any(directory.iterdir()):
        raise PreflightError("clear_dir_contents_failed")


def parse_expected_criteria(raw: str) -> list[str]:
    """Parse and validate comma-separated expected criterion keys, returning a sorted unique list."""
    if not isinstance(raw, str) or not raw.strip():
        raise PreflightError("missing_expected_criteria")

    parts = [part.strip() for part in raw.split(",")]
    if not parts or any(not part for part in parts):
        raise PreflightError("invalid_expected_criteria")

    seen: set[str] = set()
    for key in parts:
        if not CRITERION_KEY_RE.fullmatch(key):
            raise PreflightError("invalid_expected_criteria")
        if key in seen:
            raise PreflightError("duplicate_expected_criteria")
        seen.add(key)

    return sorted(seen)


def run_capture(
    argv: list[str],
    cwd: Path | None = None,
    timeout: int = 30,
    env: dict[str, str] | None = None,
) -> str:
    """Run a bounded command and return its first non-empty stdout line."""
    try:
        proc = subprocess.run(
            argv,
            cwd=cwd,
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
            check=False,
        )
    except FileNotFoundError as exc:
        raise PreflightError(f"command_not_found:{argv[0]}") from exc
    except subprocess.TimeoutExpired as exc:
        raise PreflightError(f"command_timeout:{argv[0]}") from exc

    if proc.returncode != 0:
        raise PreflightError(f"command_failed:{argv[0]}:exit_{proc.returncode}")
    lines = [line.strip() for line in proc.stdout.splitlines() if line.strip()]
    return lines[0] if lines else ""


def validate_repo_relative_path(
    repo: Path,
    rel_str: str,
    label: str,
    *,
    expect_dir: bool = False,
) -> Path:
    """Ensure a repo-relative POSIX path has no traversal or symlinks and stays inside repo."""
    if not rel_str or "\x00" in rel_str or "\\" in rel_str or rel_str.startswith("/"):
        raise PreflightError(f"invalid_relative_path:{label}")

    parts = rel_str.split("/")
    if any(part in ("", ".", "..") for part in parts):
        raise PreflightError(f"unsafe_relative_path:{label}")

    rel = Path(*parts)
    if rel.is_absolute():
        raise PreflightError(f"unsafe_relative_path:{label}")

    cur = repo
    for part in parts:
        cur = cur / part
        if cur.is_symlink():
            raise PreflightError(f"symlink_not_allowed:{label}")

    resolved = cur.resolve()
    try:
        resolved.relative_to(repo)
    except ValueError as exc:
        raise PreflightError(f"path_escapes_repo:{label}") from exc

    if expect_dir:
        if not resolved.is_dir():
            raise PreflightError(f"missing_directory:{label}")
    else:
        if not resolved.is_file():
            raise PreflightError(f"missing_regular_file:{label}")
    return resolved


def validate_repo_relative_file(repo: Path, rel_str: str, label: str) -> Path:
    """Ensure a CLI-supplied path is strictly a non-symlink regular file inside repo."""
    return validate_repo_relative_path(repo, rel_str, label, expect_dir=False)


def verify_pinned_workspace(repo: Path) -> None:
    """Verify Cargo workspace, lockfile, toolchain pin, and vendor patches exist unchanged."""
    for rel in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        validate_repo_relative_file(repo, rel, rel)

    for vendor_dir in ("vendor/sqlx-core", "vendor/sqlx-postgres"):
        validate_repo_relative_path(repo, vendor_dir, vendor_dir, expect_dir=True)

    toolchain_text = (repo / "rust-toolchain.toml").read_text(encoding="utf-8")
    if not re.search(r'^\s*channel\s*=\s*"1\.85\.0"\s*$', toolchain_text, re.MULTILINE):
        raise PreflightError("rust_toolchain_not_1_85_0")


def verify_git_provenance(
    repo: Path,
    expected_commit: str,
    expected_tree: str,
    env: dict[str, str],
) -> tuple[str, str]:
    """Check exact HEAD commit, HEAD^{tree}, and clean checkout."""
    head = run_capture(["git", "-C", str(repo), "rev-parse", "HEAD"], env=env)
    tree = run_capture(["git", "-C", str(repo), "rev-parse", "HEAD^{tree}"], env=env)
    if head != expected_commit:
        raise PreflightError("source_commit_mismatch")
    if tree != expected_tree:
        raise PreflightError("source_tree_mismatch")

    try:
        dirty = subprocess.run(
            ["git", "-C", str(repo), "status", "--porcelain"],
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=30,
            check=False,
        )
    except FileNotFoundError as exc:
        raise PreflightError("command_not_found:git") from exc
    except subprocess.TimeoutExpired as exc:
        raise PreflightError("command_timeout:git") from exc

    if dirty.returncode != 0 or dirty.stdout.strip():
        raise PreflightError("dirty_source_checkout")
    return head, tree


def verify_linux_tools(env: dict[str, str]) -> dict[str, str]:
    """Verify Linux platform and required execution tools, returning safe version strings."""
    if sys.platform != "linux":
        raise PreflightError("unsupported_platform_not_linux")

    rustc_ver = run_capture(["rustc", "+1.85.0", "--version"], env=env)
    if "1.85.0" not in rustc_ver:
        raise PreflightError("rustc_1_85_0_mismatch")
    cargo_ver = run_capture(["cargo", "+1.85.0", "--version"], env=env)
    if "1.85.0" not in cargo_ver:
        raise PreflightError("cargo_1_85_0_mismatch")
    python_ver = run_capture(["python3", "--version"], env=env)
    if not python_ver:
        raise PreflightError("python3_unavailable")
    openssl_ver = run_capture(["openssl", "version"], env=env)
    if not openssl_ver:
        raise PreflightError("openssl_unavailable")
    docker_ver = run_capture(["docker", "--version"], env=env)
    if not docker_ver:
        raise PreflightError("docker_unavailable")
    docker_server = run_capture(
        ["docker", "info", "--format", "{{.ServerVersion}}"],
        env=env,
    )
    if not docker_server:
        raise PreflightError("docker_daemon_unreachable")
    return {
        "rustc": rustc_ver,
        "cargo": cargo_ver,
        "python": python_ver,
        "openssl": openssl_ver,
        "docker": docker_ver,
        "docker_server": docker_server,
    }


def validate_and_sanitize_summary(
    raw_summary_bytes: bytes,
    verified_commit: str,
    verified_tree: str,
) -> dict[str, object]:
    """Fail-closed validation and canonical sanitization of RESULT_SUMMARY.json bytes."""
    if not isinstance(raw_summary_bytes, (bytes, bytearray)):
        raise PreflightError("result_summary_invalid_bytes")
    if len(raw_summary_bytes) > MAX_SUMMARY_BYTES:
        raise PreflightError("result_summary_too_large")
    if not isinstance(verified_commit, str) or not HEX40_RE.fullmatch(verified_commit):
        raise PreflightError("invalid_verified_commit")
    if not isinstance(verified_tree, str) or not HEX40_RE.fullmatch(verified_tree):
        raise PreflightError("invalid_verified_tree")

    try:
        decoded = bytes(raw_summary_bytes).decode("utf-8")
    except UnicodeDecodeError as exc:
        raise PreflightError("result_summary_invalid_utf8") from exc

    try:
        data = json.loads(
            decoded,
            object_pairs_hook=_reject_duplicate_keys,
            parse_constant=_reject_json_constant,
        )
    except json.JSONDecodeError as exc:
        raise PreflightError("result_summary_invalid_json") from exc

    if not isinstance(data, dict):
        raise PreflightError("result_summary_not_object")

    keys = set(data.keys())
    if keys - SUMMARY_ALLOWED_KEYS:
        raise PreflightError("result_summary_disallowed_keys")
    if SUMMARY_REQUIRED_KEYS - keys:
        raise PreflightError("result_summary_missing_required_keys")

    source = data["source"]
    tree = data["tree"]
    if not isinstance(source, str) or source != verified_commit:
        raise PreflightError("result_summary_source_mismatch")
    if not isinstance(tree, str) or tree != verified_tree:
        raise PreflightError("result_summary_tree_mismatch")

    status = data["status"]
    if not isinstance(status, str) or status not in SUMMARY_ALLOWED_STATUSES:
        raise PreflightError("result_summary_invalid_status")

    cleanup_ok = data["cleanup_ok"]
    if not isinstance(cleanup_ok, bool):
        raise PreflightError("result_summary_invalid_cleanup_ok")

    production_ready = data["production_ready"]
    if production_ready is not False:
        raise PreflightError("result_summary_production_ready_not_false")

    achieved_level = data["achieved_level"]
    if not isinstance(achieved_level, str) or achieved_level != "NONE":
        raise PreflightError("result_summary_achieved_level_not_none")

    build_exit = data["build_exit"]
    if build_exit is not None and not _is_strict_int(build_exit):
        raise PreflightError("result_summary_invalid_build_exit")

    test_exit = data["test_exit"]
    if test_exit is not None and not _is_strict_int(test_exit):
        raise PreflightError("result_summary_invalid_test_exit")

    sanitized: dict[str, object] = {
        "status": status,
        "source": source,
        "tree": tree,
        "cleanup_ok": cleanup_ok,
        "production_ready": False,
        "achieved_level": "NONE",
        "build_exit": build_exit,
        "test_exit": test_exit,
    }

    for tag_field in ("failed_stage", "failure_class"):
        if tag_field in data:
            tag_val = data[tag_field]
            if tag_val is None:
                sanitized[tag_field] = None
            elif isinstance(tag_val, str) and DIAG_TAG_RE.fullmatch(tag_val):
                sanitized[tag_field] = tag_val
            else:
                raise PreflightError(f"result_summary_invalid_{tag_field}")

    if "GUI_NOT_RUN" in data:
        gui_val = data["GUI_NOT_RUN"]
        if not isinstance(gui_val, bool):
            raise PreflightError("result_summary_invalid_gui_not_run")
        sanitized["GUI_NOT_RUN"] = gui_val

    if "criteria" in data:
        criteria_val = data["criteria"]
        if not isinstance(criteria_val, dict) or not criteria_val:
            raise PreflightError("result_summary_invalid_criteria")
        clean_criteria: dict[str, str] = {}
        for c_key, c_val in criteria_val.items():
            if not isinstance(c_key, str) or not CRITERION_KEY_RE.fullmatch(c_key):
                raise PreflightError("result_summary_invalid_criteria_key")
            if not isinstance(c_val, str) or c_val not in CRITERION_ALLOWED_VALUES:
                raise PreflightError("result_summary_invalid_criteria_value")
            clean_criteria[c_key] = c_val
        sanitized["criteria"] = clean_criteria

    return sanitized


def inspect_stdout_bytes(raw_stdout: bytes) -> str:
    """Validate functional stdout size, encoding, character safety, and absence of secrets."""
    if not isinstance(raw_stdout, (bytes, bytearray)):
        raise PreflightError("functional_stdout_invalid_bytes")
    raw = bytes(raw_stdout)
    if len(raw) > MAX_STDOUT_BYTES:
        raise PreflightError("functional_stdout_too_large")
    if b"\x00" in raw:
        raise PreflightError("functional_stdout_nul_byte")

    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise PreflightError("functional_stdout_invalid_utf8") from exc

    for ch in text:
        if ch not in ("\n", "\r", "\t") and not ch.isprintable():
            raise PreflightError("functional_stdout_binary_control_char")

    for pattern in SENSITIVE_STDOUT_PATTERNS:
        if pattern.search(text):
            raise PreflightError("sensitive_material_detected_in_stdout")

    return text


def stage_safe_outputs(
    private_output: Path,
    stage_dir: Path,
    verified_commit: str,
    verified_tree: str,
) -> tuple[list[str], dict[str, object] | None]:
    """Validate and stage ONLY safe canonical summary and inspected stdout into stage_dir."""
    if private_output.is_symlink():
        raise PreflightError("symlink_not_allowed:private_output")
    if not private_output.exists():
        return [], None
    if not private_output.is_dir():
        raise PreflightError("invalid_private_output_dir")

    summary_src = private_output / "RESULT_SUMMARY.json"
    stdout_src = private_output / "functional.stdout.txt"

    sanitized_summary: dict[str, object] | None = None
    canonical_summary_bytes: bytes | None = None
    if summary_src.is_symlink():
        raise PreflightError("symlink_not_allowed:RESULT_SUMMARY.json")
    if summary_src.exists():
        if not summary_src.is_file():
            raise PreflightError("non_regular_file:RESULT_SUMMARY.json")
        sanitized_summary = validate_and_sanitize_summary(
            summary_src.read_bytes(),
            verified_commit,
            verified_tree,
        )
        canonical_summary_bytes = (
            json.dumps(sanitized_summary, indent=2, sort_keys=True) + "\n"
        ).encode("utf-8")

    safe_stdout_bytes: bytes | None = None
    if stdout_src.is_symlink():
        raise PreflightError("symlink_not_allowed:functional.stdout.txt")
    if stdout_src.exists():
        if not stdout_src.is_file():
            raise PreflightError("non_regular_file:functional.stdout.txt")
        safe_stdout_text = inspect_stdout_bytes(stdout_src.read_bytes())
        safe_stdout_bytes = safe_stdout_text.encode("utf-8")

    staged: list[str] = []
    if canonical_summary_bytes is not None:
        summary_dst = stage_dir / "RESULT_SUMMARY.json"
        if summary_dst.is_symlink():
            raise PreflightError("unexpected_staging_files")
        summary_dst.write_bytes(canonical_summary_bytes)
        staged.append("RESULT_SUMMARY.json")

    if safe_stdout_bytes is not None:
        stdout_dst = stage_dir / "functional.stdout.txt"
        if stdout_dst.is_symlink():
            raise PreflightError("unexpected_staging_files")
        stdout_dst.write_bytes(safe_stdout_bytes)
        staged.append("functional.stdout.txt")

    return staged, sanitized_summary


def validate_png_bytes(raw_bytes: bytes) -> tuple[int, int, str]:
    """Fail-closed validation of PNG signature, chunk structure/CRC, IHDR bounds, and IEND."""
    if not isinstance(raw_bytes, (bytes, bytearray)):
        raise PreflightError("screenshot_invalid_bytes")
    data = bytes(raw_bytes)
    if len(data) == 0 or len(data) > MAX_SCREENSHOT_FILE_BYTES:
        raise PreflightError("screenshot_invalid_size")
    if len(data) < len(PNG_SIGNATURE) + 12 or not data.startswith(PNG_SIGNATURE):
        raise PreflightError("screenshot_invalid_png_header")

    offset = len(PNG_SIGNATURE)
    width: int | None = None
    height: int | None = None
    saw_ihdr = False
    saw_idat = False
    saw_iend = False
    chunk_index = 0

    while offset < len(data):
        if offset + 12 > len(data):
            raise PreflightError("screenshot_truncated_png_chunk")
        length = struct.unpack(">I", data[offset : offset + 4])[0]
        chunk_type = data[offset + 4 : offset + 8]
        chunk_data_start = offset + 8
        chunk_data_end = chunk_data_start + length
        crc_end = chunk_data_end + 4
        if crc_end > len(data):
            raise PreflightError("screenshot_truncated_png_chunk")

        expected_crc = struct.unpack(">I", data[chunk_data_end:crc_end])[0]
        actual_crc = zlib.crc32(data[offset + 4 : chunk_data_end]) & 0xFFFFFFFF
        if actual_crc != expected_crc:
            raise PreflightError("screenshot_invalid_png_crc")

        if chunk_type in DISALLOWED_PNG_CHUNKS:
            raise PreflightError("screenshot_disallowed_png_text_chunk")

        if chunk_index == 0:
            if chunk_type != b"IHDR" or length != 13:
                raise PreflightError("screenshot_invalid_ihdr")
            width, height = struct.unpack(">II", data[chunk_data_start : chunk_data_start + 8])
            if not (MIN_SCREENSHOT_DIM <= width <= MAX_SCREENSHOT_DIM) or not (
                MIN_SCREENSHOT_DIM <= height <= MAX_SCREENSHOT_DIM
            ):
                raise PreflightError("screenshot_invalid_dimensions")
            saw_ihdr = True
        elif chunk_type == b"IDAT":
            saw_idat = True
        elif chunk_type == b"IEND":
            if length != 0 or crc_end != len(data):
                raise PreflightError("screenshot_invalid_iend")
            saw_iend = True
            offset = crc_end
            break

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
        raise PreflightError("screenshot_invalid_png_structure")

    digest = hashlib.sha256(data).hexdigest()
    return width, height, digest


def stage_safe_screenshots(
    private_output: Path,
    stage_dir: Path,
) -> list[dict[str, object]]:
    """Validate and stage optional safe PNG screenshots from private_output/screenshots."""
    if private_output.is_symlink():
        raise PreflightError("symlink_not_allowed:private_output")
    src_dir = private_output / "screenshots"
    if src_dir.is_symlink():
        raise PreflightError("symlink_not_allowed:screenshots")
    if not src_dir.exists():
        return []
    if not src_dir.is_dir():
        raise PreflightError("invalid_screenshots_dir")

    entries = sorted(src_dir.iterdir(), key=lambda p: p.name)
    if not entries:
        return []
    if len(entries) > MAX_SCREENSHOT_COUNT:
        raise PreflightError("too_many_screenshots")

    dst_dir = stage_dir / "screenshots"
    if dst_dir.is_symlink():
        raise PreflightError("unexpected_staging_files")

    validated: list[tuple[str, bytes, int, int, str]] = []
    total_bytes = 0
    for entry in entries:
        if entry.is_symlink():
            raise PreflightError("symlink_not_allowed:screenshot_file")
        if entry.is_dir() or not entry.is_file():
            raise PreflightError("non_regular_file:screenshot_file")
        if not SCREENSHOT_NAME_RE.fullmatch(entry.name):
            raise PreflightError("invalid_screenshot_filename")
        file_size = entry.lstat().st_size
        if file_size <= 0:
            raise PreflightError("screenshot_invalid_size")
        if file_size > MAX_SCREENSHOT_FILE_BYTES:
            raise PreflightError("screenshot_file_too_large")
        if total_bytes + file_size > MAX_SCREENSHOT_TOTAL_BYTES:
            raise PreflightError("screenshots_total_too_large")
        raw_bytes = entry.read_bytes()
        if len(raw_bytes) == 0:
            raise PreflightError("screenshot_invalid_size")
        if len(raw_bytes) > MAX_SCREENSHOT_FILE_BYTES:
            raise PreflightError("screenshot_file_too_large")
        total_bytes += len(raw_bytes)
        if total_bytes > MAX_SCREENSHOT_TOTAL_BYTES:
            raise PreflightError("screenshots_total_too_large")
        width, height, sha256_hex = validate_png_bytes(raw_bytes)
        validated.append((entry.name, raw_bytes, width, height, sha256_hex))

    dst_dir.mkdir(parents=False, exist_ok=False)
    inventory: list[dict[str, object]] = []
    for name, raw_bytes, width, height, sha256_hex in validated:
        dst_file = dst_dir / name
        if dst_file.is_symlink():
            raise PreflightError("unexpected_staging_files")
        dst_file.write_bytes(raw_bytes)
        inventory.append(
            {
                "name": name,
                "bytes": len(raw_bytes),
                "width": width,
                "height": height,
                "sha256": sha256_hex,
            }
        )
    return inventory


def audit_stage_dir(stage_dir: Path, mode: str) -> list[str]:
    """Verify every entry in stage_dir is a safe regular file or validated functional PNG."""
    allowed = STAGE_ALLOWED_BY_MODE.get(mode)
    if allowed is None:
        raise PreflightError("invalid_mode")
    if stage_dir.is_symlink() or not stage_dir.is_dir():
        raise PreflightError("unexpected_staging_files")

    found: list[str] = []
    for entry in stage_dir.iterdir():
        if entry.is_symlink():
            raise PreflightError("unexpected_staging_files")
        if entry.is_dir():
            if mode != "functional" or entry.name != "screenshots":
                raise PreflightError("unexpected_staging_files")
            shot_entries = sorted(entry.iterdir(), key=lambda p: p.name)
            if not shot_entries or len(shot_entries) > MAX_SCREENSHOT_COUNT:
                raise PreflightError("unexpected_staging_files")
            total_bytes = 0
            for shot in shot_entries:
                if shot.is_symlink() or shot.is_dir() or not shot.is_file():
                    raise PreflightError("unexpected_staging_files")
                if not SCREENSHOT_NAME_RE.fullmatch(shot.name):
                    raise PreflightError("unexpected_staging_files")
                shot_size = shot.lstat().st_size
                if shot_size <= 0 or shot_size > MAX_SCREENSHOT_FILE_BYTES:
                    raise PreflightError("unexpected_staging_files")
                if total_bytes + shot_size > MAX_SCREENSHOT_TOTAL_BYTES:
                    raise PreflightError("unexpected_staging_files")
                raw_bytes = shot.read_bytes()
                if len(raw_bytes) == 0 or len(raw_bytes) > MAX_SCREENSHOT_FILE_BYTES:
                    raise PreflightError("unexpected_staging_files")
                total_bytes += len(raw_bytes)
                if total_bytes > MAX_SCREENSHOT_TOTAL_BYTES:
                    raise PreflightError("unexpected_staging_files")
                validate_png_bytes(raw_bytes)
                found.append(f"screenshots/{shot.name}")
            continue
        if not entry.is_file():
            raise PreflightError("unexpected_staging_files")
        if entry.name not in allowed:
            raise PreflightError("unexpected_staging_files")
        found.append(entry.name)

    found.sort()
    return found


def audit_failure_manifest_dir(failure_manifest_dir: Path) -> list[str]:
    """Verify failure_manifest_dir contains strictly CI_FAILURE_MANIFEST.json only."""
    if failure_manifest_dir.is_symlink() or not failure_manifest_dir.is_dir():
        raise PreflightError("unexpected_failure_manifest_files")

    found: list[str] = []
    for entry in failure_manifest_dir.iterdir():
        if entry.is_symlink() or entry.is_dir() or not entry.is_file():
            raise PreflightError("unexpected_failure_manifest_files")
        if entry.name not in FAILURE_MANIFEST_ALLOWED:
            raise PreflightError("unexpected_failure_manifest_files")
        found.append(entry.name)

    found.sort()
    if found != ["CI_FAILURE_MANIFEST.json"]:
        raise PreflightError("unexpected_failure_manifest_files")
    return found


def _evaluate_functional_pass(
    *,
    preflight_ok: bool,
    runner_exit: int | None,
    summary: dict[str, object] | None,
    verified_commit: str,
    verified_tree: str,
    staged_files: list[str],
    stage_dir: Path,
    expected_criteria: set[str],
) -> tuple[bool, str | None]:
    if not preflight_ok:
        return False, "preflight_failed"
    if not expected_criteria:
        return False, "missing_expected_criteria"
    if runner_exit != 0:
        return False, f"runner_exit_{runner_exit}"
    if summary is None:
        return False, "missing_result_summary"
    if summary.get("status") != "FUNCTIONAL_SCENARIOS_PASSED":
        return False, "functional_status_not_passed"
    if summary.get("source") != verified_commit or summary.get("tree") != verified_tree:
        return False, "result_summary_provenance_mismatch"
    if summary.get("cleanup_ok") is not True:
        return False, "runner_cleanup_failed"
    if summary.get("production_ready") is not False or summary.get("achieved_level") != "NONE":
        return False, "policy_boundary_violation"
    if summary.get("build_exit") != 0 or isinstance(summary.get("build_exit"), bool):
        return False, "build_exit_nonzero"
    if summary.get("test_exit") != 0 or isinstance(summary.get("test_exit"), bool):
        return False, "test_exit_nonzero"

    criteria = summary.get("criteria")
    if not isinstance(criteria, dict) or set(criteria.keys()) != expected_criteria:
        return False, "criteria_set_mismatch"
    if not all(criteria[k] == "PASS" for k in expected_criteria):
        return False, "criteria_not_all_pass"

    stdout_path = stage_dir / "functional.stdout.txt"
    if (
        "functional.stdout.txt" not in staged_files
        or stdout_path.is_symlink()
        or not stdout_path.is_file()
    ):
        return False, "missing_functional_stdout"

    return True, None


def _run_smoke_infra(
    *,
    pg_image: str,
    probe_image: str,
    work_root: Path,
    run_label: str,
    env: dict[str, str],
) -> tuple[dict[str, object], bool, str | None]:
    """Run infrastructure-only disposable smoke check including PG TLS verify-full."""
    smoke_info: dict[str, object] = {
        "pg_image": pg_image,
        "pg_image_id": None,
        "probe_image": probe_image,
        "probe_image_id": None,
        "tls_self_signed_ok": False,
        "internal_network_ok": False,
        "pg_ready_ok": False,
        "pg_tls_verify_full_ok": False,
        "probe_uid_10001_ok": False,
    }

    run_hex = uuid.uuid4().hex[:8]
    net_name = f"ci-smoke-net-{run_hex}"
    pg_name = f"ci-smoke-pg-{run_hex}"
    tls_client_name = f"ci-smoke-tls-client-{run_hex}"
    probe_name = f"ci-smoke-probe-{run_hex}"
    cert_dir = work_root / f"smoke-tls-{run_label}-{run_hex}"

    created_containers: list[str] = []
    network_created = False
    cert_dir_created = False
    cleanup_ok = False
    error_tag: str | None = None

    try:
        run_capture(["docker", "pull", pg_image], timeout=300, env=env)
        pg_image_id = run_capture(
            ["docker", "image", "inspect", "--format", "{{.Id}}", pg_image],
            timeout=30,
            env=env,
        )
        if not pg_image_id:
            raise PreflightError("pg_image_inspect_empty")
        smoke_info["pg_image_id"] = pg_image_id

        run_capture(["docker", "pull", probe_image], timeout=300, env=env)
        probe_image_id = run_capture(
            ["docker", "image", "inspect", "--format", "{{.Id}}", probe_image],
            timeout=30,
            env=env,
        )
        if not probe_image_id:
            raise PreflightError("probe_image_inspect_empty")
        smoke_info["probe_image_id"] = probe_image_id

        cert_dir.mkdir(mode=0o700, parents=True, exist_ok=False)
        cert_dir_created = True
        ca_key = cert_dir / "ca.key"
        ca_crt = cert_dir / "ca.crt"
        server_key = cert_dir / "server.key"
        server_csr = cert_dir / "server.csr"
        server_crt = cert_dir / "server.crt"
        server_ext = cert_dir / "server.ext"

        run_capture(
            [
                "openssl",
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-keyout",
                str(ca_key),
                "-out",
                str(ca_crt),
                "-days",
                "1",
                "-subj",
                "/CN=GENEZIS CI Smoke Isolated CA",
                "-addext",
                "basicConstraints=critical,CA:TRUE",
                "-addext",
                "keyUsage=critical,keyCertSign,cRLSign",
            ],
            timeout=60,
            env=env,
        )
        run_capture(
            [
                "openssl",
                "req",
                "-new",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-keyout",
                str(server_key),
                "-out",
                str(server_csr),
                "-subj",
                "/CN=ci-smoke-db",
            ],
            timeout=60,
            env=env,
        )
        server_ext.write_text(
            "subjectAltName=DNS:ci-smoke-db\nextendedKeyUsage=serverAuth\n",
            encoding="utf-8",
        )
        run_capture(
            [
                "openssl",
                "x509",
                "-req",
                "-in",
                str(server_csr),
                "-CA",
                str(ca_crt),
                "-CAkey",
                str(ca_key),
                "-CAcreateserial",
                "-out",
                str(server_crt),
                "-days",
                "1",
                "-extfile",
                str(server_ext),
            ],
            timeout=60,
            env=env,
        )
        for cert_file in (ca_key, ca_crt, server_key, server_crt):
            if not cert_file.is_file() or cert_file.stat().st_size == 0:
                raise PreflightError("smoke_tls_cert_generation_failed")
        smoke_info["tls_self_signed_ok"] = True

        run_capture(
            ["docker", "network", "create", "--internal", net_name],
            timeout=30,
            env=env,
        )
        network_created = True
        smoke_info["internal_network_ok"] = True

        run_capture(
            [
                "docker",
                "create",
                "--name",
                pg_name,
                "--network",
                net_name,
                "--network-alias",
                "ci-smoke-db",
                "--tmpfs",
                "/var/lib/postgresql/data",
                "-e",
                "POSTGRES_HOST_AUTH_METHOD=trust",
                "--entrypoint",
                "sh",
                pg_image,
                "-c",
                "chown postgres:postgres /tmp/server.key /tmp/server.crt "
                "&& chmod 600 /tmp/server.key && chmod 644 /tmp/server.crt "
                "&& exec docker-entrypoint.sh postgres -c ssl=on "
                "-c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key",
            ],
            timeout=60,
            env=env,
        )
        created_containers.append(pg_name)

        run_capture(
            ["docker", "cp", str(server_key), f"{pg_name}:/tmp/server.key"],
            timeout=30,
            env=env,
        )
        run_capture(
            ["docker", "cp", str(server_crt), f"{pg_name}:/tmp/server.crt"],
            timeout=30,
            env=env,
        )
        run_capture(["docker", "start", pg_name], timeout=60, env=env)

        pg_ready = False
        for _ in range(30):
            probe_pg = subprocess.run(
                ["docker", "exec", pg_name, "pg_isready", "-h", "127.0.0.1", "-U", "postgres"],
                env=env,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=10,
                check=False,
            )
            if probe_pg.returncode == 0:
                pg_ready = True
                break
            time.sleep(1)
        if not pg_ready:
            raise PreflightError("smoke_pg_not_ready")
        smoke_info["pg_ready_ok"] = True

        run_capture(
            [
                "docker",
                "create",
                "--name",
                tls_client_name,
                "--network",
                net_name,
                "--entrypoint",
                "sleep",
                pg_image,
                "120",
            ],
            timeout=60,
            env=env,
        )
        created_containers.append(tls_client_name)

        run_capture(
            ["docker", "cp", str(ca_crt), f"{tls_client_name}:/ca.crt"],
            timeout=30,
            env=env,
        )
        run_capture(["docker", "start", tls_client_name], timeout=60, env=env)
        run_capture(
            ["docker", "exec", tls_client_name, "chmod", "644", "/ca.crt"],
            timeout=30,
            env=env,
        )

        tls_proc = subprocess.run(
            [
                "docker",
                "exec",
                tls_client_name,
                "psql",
                "host=ci-smoke-db port=5432 dbname=postgres user=postgres "
                "sslmode=verify-full sslrootcert=/ca.crt",
                "-X",
                "-tAc",
                "SELECT current_setting('ssl'), ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid();",
            ],
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=30,
            check=False,
        )
        if tls_proc.returncode != 0 or tls_proc.stdout.strip() != "on|t":
            raise PreflightError("smoke_pg_tls_verify_full_failed")
        smoke_info["pg_tls_verify_full_ok"] = True

        run_capture(
            [
                "docker",
                "run",
                "-d",
                "--name",
                probe_name,
                "--network",
                net_name,
                "--tmpfs",
                "/private:mode=0700",
                probe_image,
                "sleep",
                "120",
            ],
            timeout=60,
            env=env,
        )
        created_containers.append(probe_name)

        uid_out = run_capture(
            ["docker", "exec", "--user", "10001:10001", probe_name, "id", "-u"],
            timeout=30,
            env=env,
        )
        if uid_out.strip() != "10001":
            raise PreflightError("smoke_probe_uid_mismatch")
        smoke_info["probe_uid_10001_ok"] = True
    except Exception as exc:  # noqa: BLE001 - fail closed with safe error tag only
        error_tag = str(exc) if isinstance(exc, PreflightError) else type(exc).__name__
    finally:
        cleanup_steps_ok: list[bool] = []
        for container_name in reversed(created_containers):
            try:
                rm_proc = subprocess.run(
                    ["docker", "rm", "-f", "-v", container_name],
                    env=env,
                    capture_output=True,
                    timeout=30,
                    check=False,
                )
                cleanup_steps_ok.append(rm_proc.returncode == 0)
            except Exception:  # noqa: BLE001
                cleanup_steps_ok.append(False)

        if network_created:
            try:
                net_proc = subprocess.run(
                    ["docker", "network", "rm", net_name],
                    env=env,
                    capture_output=True,
                    timeout=30,
                    check=False,
                )
                cleanup_steps_ok.append(net_proc.returncode == 0)
            except Exception:  # noqa: BLE001
                cleanup_steps_ok.append(False)

        if cert_dir_created or cert_dir.exists():
            shutil.rmtree(cert_dir, ignore_errors=True)
            cleanup_steps_ok.append(not cert_dir.exists())

        cleanup_ok = bool(cleanup_steps_ok) and all(cleanup_steps_ok)

    return smoke_info, cleanup_ok, error_tag


def _write_manifest(stage_dir: Path, manifest: dict[str, object]) -> None:
    manifest_path = stage_dir / "CI_RUN_MANIFEST.json"
    if manifest_path.is_symlink():
        raise PreflightError("unexpected_staging_files")
    manifest_path.write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )


def _write_failure_manifest(
    failure_manifest_dir: Path,
    failure_manifest: dict[str, object],
) -> None:
    manifest_path = failure_manifest_dir / "CI_FAILURE_MANIFEST.json"
    if manifest_path.is_symlink():
        raise PreflightError("unexpected_failure_manifest_files")
    manifest_path.write_text(
        json.dumps(failure_manifest, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )


def _write_github_outputs(
    github_output_path: Path | None,
    *,
    publish_verified: bool,
    publish_failure_manifest: bool,
    publish_screenshots: bool = False,
) -> None:
    if github_output_path is None:
        return
    if github_output_path.is_symlink():
        raise PreflightError("invalid_github_output_symlink")
    with github_output_path.open("a", encoding="utf-8", newline="\n") as fh:
        fh.write(f"publish_verified={'true' if publish_verified else 'false'}\n")
        fh.write(f"publish_failure_manifest={'true' if publish_failure_manifest else 'false'}\n")
        fh.write(f"publish_screenshots={'true' if publish_screenshots else 'false'}\n")


def _paths_overlap(path_a: Path, path_b: Path) -> bool:
    if path_a == path_b:
        return True
    try:
        path_a.relative_to(path_b)
        return True
    except ValueError:
        pass
    try:
        path_b.relative_to(path_a)
        return True
    except ValueError:
        return False


def build_arg_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", required=True, choices=["smoke", "functional"])
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--expected-commit", required=True)
    parser.add_argument("--expected-tree", required=True)
    parser.add_argument("--run-label", required=True)
    parser.add_argument("--stage-dir", type=Path, required=True)
    parser.add_argument("--failure-manifest-dir", type=Path, required=True)
    parser.add_argument("--work-root", type=Path, required=True)
    parser.add_argument("--github-output", default=None)
    parser.add_argument("--runner", default="")
    parser.add_argument("--schemas", default="")
    parser.add_argument("--expected-criteria", default="")
    parser.add_argument("--pg-image", default="postgres:16.8-alpine")
    parser.add_argument("--probe-image", default="debian:trixie-slim")
    return parser


def _build_safe_failure_manifest(
    *,
    mode: str,
    run_label: str,
    expected_commit: str,
    expected_tree: str,
    verified_commit: str | None,
    verified_tree: str | None,
    expected_criteria: list[str],
    preflight_ok: bool,
    runner_exit: int | None,
    cleanup_ok: bool,
    summary_data: dict[str, object] | None,
    error: str,
) -> dict[str, object]:
    summary_status: str | None = None
    failed_stage: str | None = None
    failure_class: str | None = None
    if summary_data is not None:
        raw_status = summary_data.get("status")
        if isinstance(raw_status, str) and raw_status in SUMMARY_ALLOWED_STATUSES:
            summary_status = raw_status
        raw_stage = summary_data.get("failed_stage")
        if isinstance(raw_stage, str) and DIAG_TAG_RE.fullmatch(raw_stage):
            failed_stage = raw_stage
        raw_class = summary_data.get("failure_class")
        if isinstance(raw_class, str) and DIAG_TAG_RE.fullmatch(raw_class):
            failure_class = raw_class

    return {
        "schema": "GENEZIS_CI_FAILURE_MANIFEST_V1",
        "mode": mode,
        "run_label": run_label if RUN_LABEL_RE.fullmatch(run_label) else None,
        "expected_commit": expected_commit if HEX40_RE.fullmatch(expected_commit) else None,
        "expected_tree": expected_tree if HEX40_RE.fullmatch(expected_tree) else None,
        "verified_commit": verified_commit,
        "verified_tree": verified_tree,
        "expected_criteria": list(expected_criteria),
        "preflight_ok": bool(preflight_ok),
        "runner_exit": runner_exit if _is_strict_int(runner_exit) else None,
        "cleanup_ok": bool(cleanup_ok),
        "summary_status": summary_status,
        "failed_stage": failed_stage,
        "failure_class": failure_class,
        "status": "FAILED",
        "error": _sanitize_error_tag(error),
        "production_ready": False,
        "achieved_level": "NONE",
        "audit_2": "NOT_REQUIRED_FOR_FUNCTIONAL_TEST",
    }


def _emit_failure_and_exit(
    *,
    mode: str,
    stage_dir: Path | None,
    clear_stage_dir: bool,
    failure_manifest_dir: Path | None,
    github_output_path: Path | None,
    failure_manifest: dict[str, object],
) -> int:
    if clear_stage_dir and stage_dir is not None:
        try:
            _clear_dir_contents(stage_dir)
        except Exception:  # noqa: BLE001 - keep fail-closed
            pass

    publish_failure_manifest = False
    if failure_manifest_dir is not None:
        try:
            _clear_dir_contents(failure_manifest_dir)
            _write_failure_manifest(failure_manifest_dir, failure_manifest)
            audit_failure_manifest_dir(failure_manifest_dir)
            publish_failure_manifest = True
        except Exception:  # noqa: BLE001 - fail closed if failure dir itself is compromised
            publish_failure_manifest = False

    try:
        _write_github_outputs(
            github_output_path,
            publish_verified=False,
            publish_failure_manifest=publish_failure_manifest,
        )
    except Exception:  # noqa: BLE001
        pass

    print(
        json.dumps(
            {
                "status": "FAILED",
                "mode": mode,
                "error": failure_manifest["error"],
            }
        )
    )
    return 1


def main(argv: list[str] | None = None) -> int:
    parser = build_arg_parser()
    args = parser.parse_args(argv)

    raw_gh_out = (
        args.github_output
        if args.github_output is not None
        else os.environ.get("GITHUB_OUTPUT", "")
    )
    raw_gh_out_str = str(raw_gh_out).strip()
    github_output_path: Path | None = Path(raw_gh_out_str) if raw_gh_out_str else None

    raw_failure_dir: Path = args.failure_manifest_dir
    if raw_failure_dir.is_symlink():
        return _emit_failure_and_exit(
            mode=args.mode,
            stage_dir=None,
            clear_stage_dir=False,
            failure_manifest_dir=None,
            github_output_path=github_output_path,
            failure_manifest=_build_safe_failure_manifest(
                mode=args.mode,
                run_label=args.run_label,
                expected_commit=args.expected_commit,
                expected_tree=args.expected_tree,
                verified_commit=None,
                verified_tree=None,
                expected_criteria=[],
                preflight_ok=False,
                runner_exit=None,
                cleanup_ok=False,
                summary_data=None,
                error="invalid_failure_manifest_dir",
            ),
        )

    failure_manifest_dir = raw_failure_dir.resolve()
    if failure_manifest_dir.exists():
        if not failure_manifest_dir.is_dir():
            return _emit_failure_and_exit(
                mode=args.mode,
                stage_dir=None,
                clear_stage_dir=False,
                failure_manifest_dir=None,
                github_output_path=github_output_path,
                failure_manifest=_build_safe_failure_manifest(
                    mode=args.mode,
                    run_label=args.run_label,
                    expected_commit=args.expected_commit,
                    expected_tree=args.expected_tree,
                    verified_commit=None,
                    verified_tree=None,
                    expected_criteria=[],
                    preflight_ok=False,
                    runner_exit=None,
                    cleanup_ok=False,
                    summary_data=None,
                    error="invalid_failure_manifest_dir",
                ),
            )
        if any(failure_manifest_dir.iterdir()):
            return _emit_failure_and_exit(
                mode=args.mode,
                stage_dir=None,
                clear_stage_dir=False,
                failure_manifest_dir=None,
                github_output_path=github_output_path,
                failure_manifest=_build_safe_failure_manifest(
                    mode=args.mode,
                    run_label=args.run_label,
                    expected_commit=args.expected_commit,
                    expected_tree=args.expected_tree,
                    verified_commit=None,
                    verified_tree=None,
                    expected_criteria=[],
                    preflight_ok=False,
                    runner_exit=None,
                    cleanup_ok=False,
                    summary_data=None,
                    error="failure_manifest_dir_not_empty",
                ),
            )
    else:
        failure_manifest_dir.mkdir(parents=True, exist_ok=True)

    raw_stage_dir: Path = args.stage_dir
    if raw_stage_dir.is_symlink():
        return _emit_failure_and_exit(
            mode=args.mode,
            stage_dir=None,
            clear_stage_dir=False,
            failure_manifest_dir=failure_manifest_dir,
            github_output_path=github_output_path,
            failure_manifest=_build_safe_failure_manifest(
                mode=args.mode,
                run_label=args.run_label,
                expected_commit=args.expected_commit,
                expected_tree=args.expected_tree,
                verified_commit=None,
                verified_tree=None,
                expected_criteria=[],
                preflight_ok=False,
                runner_exit=None,
                cleanup_ok=False,
                summary_data=None,
                error="invalid_stage_dir",
            ),
        )

    stage_dir = raw_stage_dir.resolve()
    if _paths_overlap(stage_dir, failure_manifest_dir):
        return _emit_failure_and_exit(
            mode=args.mode,
            stage_dir=None,
            clear_stage_dir=False,
            failure_manifest_dir=None,
            github_output_path=github_output_path,
            failure_manifest=_build_safe_failure_manifest(
                mode=args.mode,
                run_label=args.run_label,
                expected_commit=args.expected_commit,
                expected_tree=args.expected_tree,
                verified_commit=None,
                verified_tree=None,
                expected_criteria=[],
                preflight_ok=False,
                runner_exit=None,
                cleanup_ok=False,
                summary_data=None,
                error="overlapping_stage_and_failure_dirs",
            ),
        )

    if stage_dir.exists():
        if not stage_dir.is_dir():
            return _emit_failure_and_exit(
                mode=args.mode,
                stage_dir=None,
                clear_stage_dir=False,
                failure_manifest_dir=failure_manifest_dir,
                github_output_path=github_output_path,
                failure_manifest=_build_safe_failure_manifest(
                    mode=args.mode,
                    run_label=args.run_label,
                    expected_commit=args.expected_commit,
                    expected_tree=args.expected_tree,
                    verified_commit=None,
                    verified_tree=None,
                    expected_criteria=[],
                    preflight_ok=False,
                    runner_exit=None,
                    cleanup_ok=False,
                    summary_data=None,
                    error="invalid_stage_dir",
                ),
            )
        if any(stage_dir.iterdir()):
            return _emit_failure_and_exit(
                mode=args.mode,
                stage_dir=None,
                clear_stage_dir=False,
                failure_manifest_dir=failure_manifest_dir,
                github_output_path=github_output_path,
                failure_manifest=_build_safe_failure_manifest(
                    mode=args.mode,
                    run_label=args.run_label,
                    expected_commit=args.expected_commit,
                    expected_tree=args.expected_tree,
                    verified_commit=None,
                    verified_tree=None,
                    expected_criteria=[],
                    preflight_ok=False,
                    runner_exit=None,
                    cleanup_ok=False,
                    summary_data=None,
                    error="stage_dir_not_empty",
                ),
            )
    else:
        stage_dir.mkdir(parents=True, exist_ok=True)

    raw_schemas_str = args.schemas.strip()
    schema_list = (
        [part.strip() for part in raw_schemas_str.split(",") if part.strip()]
        if raw_schemas_str
        else []
    )
    expected_criteria_list: list[str] = []

    manifest: dict[str, object] = {
        "schema": "GENEZIS_CI_FUNCTIONAL_MANIFEST_V1",
        "mode": args.mode,
        "run_label": args.run_label,
        "expected_commit": args.expected_commit,
        "expected_tree": args.expected_tree,
        "verified_commit": None,
        "verified_tree": None,
        "runner": args.runner if args.mode == "functional" else None,
        "schemas": schema_list if args.mode == "functional" else [],
        "expected_criteria": expected_criteria_list,
        "tools": {},
        "preflight_ok": False,
        "runner_exit": None,
        "smoke": None,
        "cleanup_ok": False,
        "staged_files": [],
        "status": "FAILED",
        "error": None,
        "production_ready": False,
        "achieved_level": "NONE",
        "audit_2": "NOT_REQUIRED_FOR_FUNCTIONAL_TEST",
    }

    clean_env = build_clean_env()
    private_output: Path | None = None
    private_cleanup_ok = True
    summary_data: dict[str, object] | None = None
    screenshots_inventory: list[dict[str, object]] = []
    verified_commit: str | None = None
    verified_tree: str | None = None

    try:
        if not HEX40_RE.fullmatch(args.expected_commit):
            raise PreflightError("invalid_expected_commit")
        if not HEX40_RE.fullmatch(args.expected_tree):
            raise PreflightError("invalid_expected_tree")
        if not RUN_LABEL_RE.fullmatch(args.run_label):
            raise PreflightError("invalid_run_label")

        if args.repo.is_symlink():
            raise PreflightError("symlink_not_allowed:repo")
        repo = args.repo.resolve()
        if not repo.is_dir():
            raise PreflightError("missing_repo_dir")

        if args.mode == "smoke":
            if args.runner.strip():
                raise PreflightError("runner_not_allowed_in_smoke_mode")
            if not DOCKER_IMAGE_RE.fullmatch(args.pg_image):
                raise PreflightError("invalid_pg_image")
            if not DOCKER_IMAGE_RE.fullmatch(args.probe_image):
                raise PreflightError("invalid_probe_image")
            runner_path: Path | None = None
            schema_paths: list[Path] = []
        else:
            if not args.runner.strip():
                raise PreflightError("empty_runner")
            if not raw_schemas_str:
                raise PreflightError("empty_schemas")
            raw_parts = [part.strip() for part in raw_schemas_str.split(",")]
            if any(not part for part in raw_parts):
                raise PreflightError("invalid_schemas")
            expected_criteria_list = parse_expected_criteria(args.expected_criteria)
            manifest["expected_criteria"] = expected_criteria_list
            schema_list = raw_parts
            manifest["schemas"] = schema_list
            runner_path = validate_repo_relative_file(repo, args.runner, "runner")
            schema_paths = [
                validate_repo_relative_file(repo, s, f"schema_{idx}")
                for idx, s in enumerate(schema_list)
            ]

        verify_pinned_workspace(repo)
        verified_commit, verified_tree = verify_git_provenance(
            repo,
            args.expected_commit,
            args.expected_tree,
            env=clean_env,
        )
        manifest["verified_commit"] = verified_commit
        manifest["verified_tree"] = verified_tree

        tools = verify_linux_tools(env=clean_env)
        manifest["tools"] = tools
        manifest["preflight_ok"] = True

        if args.work_root.is_symlink():
            raise PreflightError("symlink_not_allowed:work_root")
        work_root = args.work_root.resolve()
        work_root.mkdir(parents=True, exist_ok=True)

        if args.mode == "smoke":
            smoke_info, smoke_cleanup_ok, smoke_err = _run_smoke_infra(
                pg_image=args.pg_image,
                probe_image=args.probe_image,
                work_root=work_root,
                run_label=args.run_label,
                env=clean_env,
            )
            manifest["smoke"] = smoke_info
            manifest["cleanup_ok"] = smoke_cleanup_ok

            if (
                smoke_err is None
                and smoke_cleanup_ok is True
                and smoke_info.get("pg_image_id")
                and smoke_info.get("probe_image_id")
                and smoke_info.get("tls_self_signed_ok") is True
                and smoke_info.get("internal_network_ok") is True
                and smoke_info.get("pg_ready_ok") is True
                and smoke_info.get("pg_tls_verify_full_ok") is True
                and smoke_info.get("probe_uid_10001_ok") is True
            ):
                manifest["status"] = "SMOKE_PASSED"
            else:
                manifest["status"] = "FAILED"
                manifest["error"] = smoke_err or (
                    "smoke_cleanup_failed" if not smoke_cleanup_ok else "smoke_infra_check_failed"
                )
        else:
            assert runner_path is not None
            private_output = work_root / f"private-{args.run_label}-{uuid.uuid4().hex[:8]}"
            cmd = [
                sys.executable,
                str(runner_path),
                "--repo",
                str(repo),
                "--output",
                str(private_output),
            ]
            for schema_path in schema_paths:
                cmd.extend(["--schema", str(schema_path)])
            cmd.append("--run-once")

            proc = subprocess.run(
                cmd,
                cwd=repo,
                env=clean_env,
                capture_output=True,
                timeout=RUNNER_TIMEOUT_SECONDS,
                check=False,
            )
            manifest["runner_exit"] = proc.returncode

            staged_files, summary_data = stage_safe_outputs(
                private_output,
                stage_dir,
                verified_commit,
                verified_tree,
            )

            runner_cleanup_ok = bool(
                summary_data is not None and summary_data.get("cleanup_ok") is True
            )
            manifest["cleanup_ok"] = runner_cleanup_ok

            passed, fail_reason = _evaluate_functional_pass(
                preflight_ok=bool(manifest["preflight_ok"]),
                runner_exit=proc.returncode,
                summary=summary_data,
                verified_commit=verified_commit,
                verified_tree=verified_tree,
                staged_files=staged_files,
                stage_dir=stage_dir,
                expected_criteria=set(expected_criteria_list),
            )
            if passed:
                screenshots_inventory = stage_safe_screenshots(private_output, stage_dir)
                if screenshots_inventory:
                    if summary_data is None or summary_data.get("GUI_NOT_RUN") is not False:
                        raise PreflightError("screenshots_disallowed_when_gui_not_run")
                    staged_files = sorted(
                        set(staged_files)
                        | {f"screenshots/{item['name']}" for item in screenshots_inventory}
                    )
                    manifest["screenshots"] = screenshots_inventory
                manifest["staged_files"] = staged_files
                manifest["status"] = "RUNNER_PASSED"
            else:
                manifest["staged_files"] = staged_files
                manifest["status"] = "FAILED"
                manifest["error"] = fail_reason
    except Exception as exc:  # noqa: BLE001 - fail closed with safe error tag only
        manifest["status"] = "FAILED"
        manifest["error"] = str(exc) if isinstance(exc, PreflightError) else type(exc).__name__
    finally:
        if private_output is not None and private_output.exists():
            shutil.rmtree(private_output, ignore_errors=True)
            private_cleanup_ok = not private_output.exists()

    if args.mode == "functional" and not private_cleanup_ok:
        manifest["cleanup_ok"] = False
        manifest["status"] = "FAILED"
        if manifest["error"] is None:
            manifest["error"] = "private_output_cleanup_failed"

    expected_ok = "SMOKE_PASSED" if args.mode == "smoke" else "RUNNER_PASSED"
    if manifest["status"] == expected_ok:
        staged_set = set(manifest["staged_files"])  # type: ignore[arg-type]
        staged_set.add("CI_RUN_MANIFEST.json")
        manifest["staged_files"] = sorted(staged_set)
        try:
            _write_manifest(stage_dir, manifest)
            audited_files = audit_stage_dir(stage_dir, args.mode)
            expected_files = (
                ["CI_RUN_MANIFEST.json"]
                if args.mode == "smoke"
                else sorted(
                    ["CI_RUN_MANIFEST.json", "RESULT_SUMMARY.json", "functional.stdout.txt"]
                    + [f"screenshots/{item['name']}" for item in screenshots_inventory]
                )
            )
            if audited_files != expected_files:
                raise PreflightError("unexpected_staging_files")
            if audited_files != manifest["staged_files"]:
                manifest["staged_files"] = audited_files
                _write_manifest(stage_dir, manifest)
                if audit_stage_dir(stage_dir, args.mode) != expected_files:
                    raise PreflightError("unexpected_staging_files")
            _write_github_outputs(
                github_output_path,
                publish_verified=True,
                publish_failure_manifest=False,
                publish_screenshots=bool(screenshots_inventory),
            )
            print(
                json.dumps(
                    {
                        "status": manifest["status"],
                        "mode": args.mode,
                        "error": None,
                    }
                )
            )
            return 0
        except Exception as exc:  # noqa: BLE001 - fail closed on staging/output failure
            manifest["status"] = "FAILED"
            manifest["error"] = (
                str(exc)
                if isinstance(exc, PreflightError)
                else "unexpected_staging_files"
            )

    failure_manifest = _build_safe_failure_manifest(
        mode=args.mode,
        run_label=args.run_label,
        expected_commit=args.expected_commit,
        expected_tree=args.expected_tree,
        verified_commit=verified_commit,
        verified_tree=verified_tree,
        expected_criteria=expected_criteria_list,
        preflight_ok=bool(manifest["preflight_ok"]),
        runner_exit=manifest["runner_exit"] if isinstance(manifest["runner_exit"], int) else None,
        cleanup_ok=bool(manifest["cleanup_ok"]),
        summary_data=summary_data,
        error=str(manifest["error"] or "run_failed"),
    )
    return _emit_failure_and_exit(
        mode=args.mode,
        stage_dir=stage_dir,
        clear_stage_dir=True,
        failure_manifest_dir=failure_manifest_dir,
        github_output_path=github_output_path,
        failure_manifest=failure_manifest,
    )


if __name__ == "__main__":
    raise SystemExit(main())
