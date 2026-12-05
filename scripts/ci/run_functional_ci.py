"""Isolated Linux CI wrapper for GENEZIS functional runs (no production secrets)."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import uuid


HEX40_RE = re.compile(r"^[0-9a-f]{40}$")
RUN_LABEL_RE = re.compile(r"^[A-Za-z0-9._-]{1,48}$")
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


class PreflightError(ValueError):
    """Fail-closed preflight or staging validation error."""


def run_capture(argv: list[str], cwd: Path | None = None, timeout: int = 30) -> str:
    """Run a quick read-only command and return its single-line stdout."""
    proc = subprocess.run(
        argv,
        cwd=cwd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
        check=False,
    )
    if proc.returncode != 0:
        raise PreflightError(f"command_failed:{argv[0]}:exit_{proc.returncode}")
    lines = [line.strip() for line in proc.stdout.splitlines() if line.strip()]
    return lines[0] if lines else ""


def validate_repo_relative_file(repo: Path, rel_str: str, label: str) -> Path:
    """Ensure a CLI-supplied path is strictly a non-symlink regular file inside repo."""
    if not rel_str or "\\" in rel_str or rel_str.startswith("/"):
        raise PreflightError(f"invalid_relative_path:{label}")
    rel = Path(rel_str)
    if rel.is_absolute() or ".." in rel.parts:
        raise PreflightError(f"unsafe_relative_path:{label}")

    cur = repo
    for part in rel.parts:
        cur = cur / part
        if cur.is_symlink():
            raise PreflightError(f"symlink_not_allowed:{label}")

    resolved = cur.resolve()
    try:
        resolved.relative_to(repo)
    except ValueError as exc:
        raise PreflightError(f"path_escapes_repo:{label}") from exc

    if not resolved.is_file():
        raise PreflightError(f"missing_regular_file:{label}")
    return resolved


def verify_pinned_workspace(repo: Path) -> None:
    """Verify Cargo workspace, lockfile, toolchain pin, and vendor patches exist unchanged."""
    required_files = (
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
    )
    for rel in required_files:
        validate_repo_relative_file(repo, rel, rel)

    for vendor_dir in ("vendor/sqlx-core", "vendor/sqlx-postgres"):
        target = repo / vendor_dir
        if target.is_symlink() or not target.is_dir():
            raise PreflightError(f"missing_vendor_dir:{vendor_dir}")

    toolchain_text = (repo / "rust-toolchain.toml").read_text(encoding="utf-8")
    if not re.search(r'^\s*channel\s*=\s*"1\.85\.0"\s*$', toolchain_text, re.MULTILINE):
        raise PreflightError("rust_toolchain_not_1_85_0")


def verify_git_provenance(repo: Path, expected_commit: str, expected_tree: str) -> tuple[str, str]:
    """Check exact HEAD commit, HEAD^{tree}, and clean checkout."""
    head = run_capture(["git", "-C", str(repo), "rev-parse", "HEAD"])
    tree = run_capture(["git", "-C", str(repo), "rev-parse", "HEAD^{tree}"])
    if head != expected_commit:
        raise PreflightError("source_commit_mismatch")
    if tree != expected_tree:
        raise PreflightError("source_tree_mismatch")

    dirty = subprocess.run(
        ["git", "-C", str(repo), "status", "--porcelain"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=30,
        check=False,
    )
    if dirty.returncode != 0 or dirty.stdout.strip():
        raise PreflightError("dirty_source_checkout")
    return head, tree


def verify_linux_tools() -> dict[str, str]:
    """Verify required Linux execution tools and return safe version strings."""
    rustc_ver = run_capture(["rustc", "+1.85.0", "--version"])
    if "1.85.0" not in rustc_ver:
        raise PreflightError("rustc_1_85_0_mismatch")
    cargo_ver = run_capture(["cargo", "+1.85.0", "--version"])
    if "1.85.0" not in cargo_ver:
        raise PreflightError("cargo_1_85_0_mismatch")
    python_ver = run_capture([sys.executable, "--version"])
    openssl_ver = run_capture(["openssl", "version"])
    docker_ver = run_capture(["docker", "--version"])
    docker_server = run_capture(["docker", "info", "--format", "{{.ServerVersion}}"])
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


def stage_safe_outputs(private_output: Path, stage_dir: Path) -> tuple[list[str], dict | None]:
    """Copy ONLY bounded safe artifacts into stage_dir; never copy private traces."""
    staged: list[str] = []
    parsed_summary: dict | None = None

    summary_src = private_output / "RESULT_SUMMARY.json"
    if summary_src.is_file() and not summary_src.is_symlink():
        raw_summary = summary_src.read_bytes()
        if len(raw_summary) > MAX_SUMMARY_BYTES:
            raise PreflightError("result_summary_too_large")
        data = json.loads(raw_summary.decode("utf-8"))
        if not isinstance(data, dict) or "steps" in data:
            raise PreflightError("unsafe_result_summary_shape")
        parsed_summary = data
        (stage_dir / "RESULT_SUMMARY.json").write_bytes(raw_summary)
        staged.append("RESULT_SUMMARY.json")

    stdout_src = private_output / "functional.stdout.txt"
    if stdout_src.is_file() and not stdout_src.is_symlink():
        raw_stdout = stdout_src.read_bytes()
        if len(raw_stdout) > MAX_STDOUT_BYTES:
            raise PreflightError("functional_stdout_too_large")
        (stage_dir / "functional.stdout.txt").write_bytes(raw_stdout)
        staged.append("functional.stdout.txt")

    return staged, parsed_summary


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--expected-commit", required=True)
    parser.add_argument("--expected-tree", required=True)
    parser.add_argument("--runner", required=True)
    parser.add_argument("--schemas", required=True)
    parser.add_argument("--run-label", required=True)
    parser.add_argument("--stage-dir", type=Path, required=True)
    parser.add_argument("--work-root", type=Path, required=True)
    args = parser.parse_args()

    stage_dir = args.stage_dir.resolve()
    if stage_dir.exists():
        if any(stage_dir.iterdir()):
            raise PreflightError("stage_dir_not_empty")
    else:
        stage_dir.mkdir(parents=True, exist_ok=True)

    schema_list = [s.strip() for s in args.schemas.split(",") if s.strip()]
    manifest: dict[str, object] = {
        "schema": "GENEZIS_CI_FUNCTIONAL_MANIFEST_V1",
        "run_label": args.run_label,
        "expected_commit": args.expected_commit,
        "expected_tree": args.expected_tree,
        "verified_commit": None,
        "verified_tree": None,
        "runner": args.runner,
        "schemas": schema_list,
        "tools": {},
        "preflight_ok": False,
        "runner_exit": None,
        "staged_files": [],
        "status": "FAILED",
        "error": None,
        "production_ready": False,
        "achieved_level": "NONE",
        "audit_2": "NOT_REQUIRED_FOR_FUNCTIONAL_TEST",
    }

    private_output: Path | None = None
    try:
        if not HEX40_RE.fullmatch(args.expected_commit):
            raise PreflightError("invalid_expected_commit")
        if not HEX40_RE.fullmatch(args.expected_tree):
            raise PreflightError("invalid_expected_tree")
        if not RUN_LABEL_RE.fullmatch(args.run_label):
            raise PreflightError("invalid_run_label")
        if not schema_list:
            raise PreflightError("empty_schemas")

        repo = args.repo.resolve()
        if not repo.is_dir():
            raise PreflightError("missing_repo_dir")

        runner_path = validate_repo_relative_file(repo, args.runner, "runner")
        schema_paths = [
            validate_repo_relative_file(repo, s, f"schema_{idx}")
            for idx, s in enumerate(schema_list)
        ]
        verify_pinned_workspace(repo)
        verified_commit, verified_tree = verify_git_provenance(
            repo, args.expected_commit, args.expected_tree
        )
        manifest["verified_commit"] = verified_commit
        manifest["verified_tree"] = verified_tree

        tools = verify_linux_tools()
        manifest["tools"] = tools
        manifest["preflight_ok"] = True

        work_root = args.work_root.resolve()
        work_root.mkdir(parents=True, exist_ok=True)
        private_output = work_root / f"private-{args.run_label}-{uuid.uuid4().hex[:8]}"

        clean_env = dict(os.environ)
        for key in ENV_VARS_TO_UNSET:
            clean_env.pop(key, None)

        argv = [
            sys.executable,
            str(runner_path),
            "--repo",
            str(repo),
            "--output",
            str(private_output),
        ]
        for schema_path in schema_paths:
            argv.extend(["--schema", str(schema_path)])
        argv.append("--run-once")

        proc = subprocess.run(
            argv,
            cwd=repo,
            env=clean_env,
            capture_output=True,
            timeout=2400,
            check=False,
        )
        manifest["runner_exit"] = proc.returncode

        staged_files, summary_data = stage_safe_outputs(private_output, stage_dir)
        manifest["staged_files"] = staged_files

        if (
            proc.returncode == 0
            and summary_data is not None
            and summary_data.get("status") == "FUNCTIONAL_SCENARIOS_PASSED"
            and summary_data.get("cleanup_ok") is True
        ):
            manifest["status"] = "RUNNER_PASSED"
        else:
            manifest["status"] = "FAILED"
            if proc.returncode != 0:
                manifest["error"] = f"runner_exit_{proc.returncode}"
            elif summary_data is None:
                manifest["error"] = "missing_result_summary"
            else:
                manifest["error"] = "functional_status_or_cleanup_failed"
    except Exception as exc:  # noqa: BLE001 - fail closed with safe error tag only
        manifest["status"] = "FAILED"
        manifest["error"] = str(exc) if isinstance(exc, PreflightError) else type(exc).__name__
    finally:
        if private_output is not None and private_output.exists():
            shutil.rmtree(private_output, ignore_errors=True)

    staged_manifest = list(manifest["staged_files"])  # type: ignore[arg-type]
    staged_manifest.append("CI_RUN_MANIFEST.json")
    manifest["staged_files"] = staged_manifest
    (stage_dir / "CI_RUN_MANIFEST.json").write_text(
        json.dumps(manifest, indent=2) + "\n",
        encoding="utf-8",
    )
    print(json.dumps({"status": manifest["status"], "error": manifest["error"]}))
    return 0 if manifest["status"] == "RUNNER_PASSED" else 1


if __name__ == "__main__":
    raise SystemExit(main())
