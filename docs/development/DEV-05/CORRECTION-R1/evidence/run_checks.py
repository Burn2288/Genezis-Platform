"""Exact old-X5 baseline and chief-authorized X-prime DEV05-R1 qualification.
Saved auditor probes execute as external synthetic tests, never as an auditor session.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile

HERE = "docs/development/DEV-05/CORRECTION-R1/"
OLD = "a790e34b7f94ac4a960c3fb37c931472193f4d54"
AUDIT_BASE = "359490c38dfd94a67f8f45248ed28da8dc2049e9"
AUDIT = "docs/auditor/DEV-05-AUDIT-2026-11-30/evidence/"
PARENT = "docs/development/DEV-05/evidence/run_checks.py"
EXPECTED_SIX = {"auth_65537", "auth_131072", "registry_over", "root_array", "migration_array", "key_crosses_expiry"}


def sha(b):
    return hashlib.sha256(b).hexdigest()


def verify_final_test_names(old_names, replacements, reported_names, raw_stdout):
    old = set(old_names)
    assert len(old_names) == len(old) == 198
    assert len(replacements) == 2 and set(replacements) <= old
    unchanged = old - set(replacements)
    assert len(unchanged) == 196
    equivalents = {name for names in replacements.values() for name in names}
    assert all(names for names in replacements.values())
    raw_names = re.findall(r"^test (\S+) \.\.\. ok$", raw_stdout.decode(), re.M)
    required = unchanged | equivalents
    assert required <= set(reported_names), "Required legacy/equivalent test absent from reported execution"
    assert required <= set(raw_names), "Required legacy/equivalent test absent from raw successful test lines"
    return {"old_test_count": 198, "unchanged_required_count": 196,
            "unchanged_names_executed": sorted(unchanged),
            "equivalent_names_executed": sorted(equivalents),
            "normative_replacements": [{"old_name": old_name, "required_equivalents": names,
                "executed_equivalents": [{"name": name, "raw_success_line_count": raw_names.count(name)} for name in names]}
                for old_name, names in sorted(replacements.items())],
            "raw_workspace_tests_stdout_sha256": sha(raw_stdout)}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for n in ("repo", "output", "cargo-home", "rustup-home", "signing-python"):
        p.add_argument("--" + n, type=Path, required=True)
    for n in ("source-sha", "source-tree", "checker-sha"):
        p.add_argument("--" + n, required=True)
    p.add_argument("--mode", choices=("baseline", "final"), required=True)
    p.add_argument("--qualification-authorized", action="store_true")
    a = p.parse_args()
    if not __debug__ or (a.mode == "baseline" and a.source_sha != OLD):
        p.error("Assertions enabled and exact old X5 required for baseline")
    if a.mode == "final" and (not a.qualification_authorized or a.source_sha != a.checker_sha):
        p.error("Wait for chief's fixed exact X-prime containing this checker")
    signing = a.signing_python.absolute()
    if signing != signing.resolve():
        p.error("Signing Python must be Python3.12 venv --copies, not a symlink")

    def git(*args):
        return subprocess.check_output(["git", "-C", str(a.repo.resolve()), *args])

    assert git("rev-parse", a.source_sha + "^{commit}").decode().strip() == a.source_sha
    assert git("rev-parse", a.source_sha + "^{tree}").decode().strip() == a.source_tree
    assert Path(__file__).read_bytes() == git("show", a.checker_sha + ":" + HERE + "evidence/run_checks.py")
    assert git("show", a.checker_sha + ":" + HERE + "fixtures/audit/probes.py") == git("show", AUDIT_BASE + ":" + AUDIT + "probes.py")
    assert git("show", a.checker_sha + ":" + HERE + "fixtures/audit/observations.json") == git("show", AUDIT_BASE + ":" + AUDIT + "PROBE_RESULTS.json")
    assert git("rev-parse", a.source_sha + ":docs/d2/v2") == git("rev-parse", OLD + ":docs/d2/v2")
    out = a.output.resolve()
    assert not out.exists()
    out.mkdir(parents=True)
    logs = out / "logs"
    logs.mkdir()
    program = out / "program"
    pins = {}
    paths = json.loads(git("show", a.checker_sha + ":" + HERE + "evidence/program_paths.json"))
    for path in paths:
        data = git("show", a.checker_sha + ":" + path)
        pins[path] = sha(data)
        if path.startswith(HERE):
            target = program / path.removeprefix(HERE)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
    req = json.loads((program / "evidence/test_requirements.json").read_bytes())
    ledger = json.loads((program / "evidence/normative_test_changes.json").read_bytes())
    allow = json.loads((program / "evidence/artifact_paths.json").read_bytes())[a.mode + "_paths"]
    env = {k: v for k, v in os.environ.items() if not k.startswith(("CARGO_", "RUSTUP_")) and k not in ("RUSTFLAGS", "RUSTDOCFLAGS", "RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER")}
    env.update(PYTHONDONTWRITEBYTECODE="1", CARGO_HOME=str(a.cargo_home.resolve()), RUSTUP_HOME=str(a.rustup_home.resolve()), CARGO_INCREMENTAL="0")
    env["PATH"] = str(a.cargo_home.resolve() / "bin") + os.pathsep + env.get("PATH", "")
    r = {"status": "CHANGES_REQUIRED", "mode": a.mode, "source_sha": a.source_sha,
         "source_tree": a.source_tree, "checker_sha": a.checker_sha, "checker_inputs": pins,
         "steps": [], "source_inputs": [], "DEV05_audit_1": "CHANGES_REQUIRED", "audit_2": "UNASSIGNED",
         "independent_PASS": "NOT_ASSIGNED", "scope": "DEV05-R1 only; external synthetic auditor-harness delay, no production override, extra AI, auditor launch, D2/main/DEV06 work"}
    root = None

    def run(name, argv, expected=0, cwd=None, timeout=600):
        ran = subprocess.run(argv, cwd=cwd or out, env=env, capture_output=True, timeout=timeout)
        for stream, data in (("stdout", ran.stdout), ("stderr", ran.stderr)):
            (logs / (name + "." + stream + ".txt")).write_bytes(data)
        r["steps"].append({"id": name, "argv": argv, "expected_exit": expected, "actual_exit": ran.returncode,
                           "stdout_sha256": sha(ran.stdout), "stderr_sha256": sha(ran.stderr)})
        assert ran.returncode == expected, (name, ran.returncode)
        return ran.stdout

    try:
        signing_versions = subprocess.check_output([str(signing), "-c", "import sys,importlib.metadata,json; assert sys.version_info[:2]==(3,12); print(json.dumps({n:importlib.metadata.version(n)for n in ['cryptography','rfc8785','cffi','pycparser']}))"])
        assert json.loads(signing_versions) == req["signing_dependencies"]
        r["signing_dependencies"] = json.loads(signing_versions)
        cargo = [str(a.cargo_home.resolve() / "bin/cargo"), "+1.85.0"]
        if a.mode == "baseline":
            root = out / "source"
            root.mkdir()
            archive = git("archive", "--format=tar", a.source_sha)
            r["archive_sha256"] = sha(archive)
            with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
                for item in tar:
                    path = Path(item.name)
                    assert not path.is_absolute() and ".." not in path.parts
                    if item.isdir():
                        continue
                    assert item.isfile()
                    data = tar.extractfile(item).read()
                    dest = root / path
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    dest.write_bytes(data)
                    dest.chmod(0o755 if item.mode & 0o111 else 0o644)
                    r["source_inputs"].append({"path": str(path), "bytes": len(data), "sha256": sha(data)})
            env.update(CARGO_TARGET_DIR=str(out / "target"), SOURCE_DATE_EPOCH=git("show", "-s", "--format=%ct", a.source_sha).decode().strip())
            run("rustc_version", [str(a.cargo_home.resolve() / "bin/rustc"), "+1.85.0", "--version", "--verbose"])
            run("cargo_version", cargo + ["--version"])
            run("linux", ["uname", "-srmo"])
            run("glibc", ["getconf", "GNU_LIBC_VERSION"])
            run("openssl_version", ["openssl", "version"])
            run("workspace", cargo + ["metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=root)
            run("release_build", cargo + ["build", "--workspace", "--release", "--locked"], cwd=root)
            stdout = run("workspace_tests", cargo + ["test", "--workspace", "--locked", "--", "--test-threads=1"], cwd=root, timeout=1200)
            names = re.findall(r"^test (\S+) \.\.\. ok$", stdout.decode(), re.M)
            assert len(names) == 198 and set(req["old198_tests"]) == set(names)
            r["Rust_tests"] = {"passed": len(names), "names": names}
            binary = out / "target/release/genezis-core"
            run("help", [str(binary), "--help"])
            run("version", [str(binary), "--version"])
            run("artifact_verify_cli", [str(binary), "artifact", "verify"], expected=64)
            source_tools = root / "docs/development/DEV-05"
            run("tools_build", ["docker", "build", "--tag", "genezis-dev05-s5-tools:bookworm", "--file", str(source_tools / "evidence/Dockerfile"), str(source_tools / "evidence")])
            clock = run("fixture_clock", ["docker", "run", "--rm", "--network", "none", "genezis-dev05-s5-tools:bookworm", "python3", "-c", "from datetime import datetime,timezone;print(datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))"]).decode().strip()
            run("material_generate", [str(signing), str(source_tools / "fixtures/generate.py"), "--utc", clock, "--output", str(out / "material")])
            material = out / "material/material.json"
        else:
            parent = out / "parent_runner.py"
            parent.write_bytes(git("show", a.source_sha + ":" + PARENT))
            run("full_regression", [sys.executable, str(parent), "--repo", str(a.repo.resolve()), "--source-sha", a.source_sha,
                "--source-tree", a.source_tree, "--checker-sha", a.source_sha, "--output", str(out / "regression"),
                "--cargo-home", str(a.cargo_home.resolve()), "--rustup-home", str(a.rustup_home.resolve()),
                "--signing-python", str(signing), "--qualification-authorized"], timeout=3600)
            previous = json.loads((out / "regression/RESULT.json").read_bytes())
            r["clean_regression"] = previous
            r["steps"].extend(previous["steps"])
            r["source_inputs"] = previous["source_inputs"]
            root = out / "regression/regression/regression/regression/regression/regression/regression/source"
            assert previous["status"] == "S5_DEV05_ENGINEERING_CHECKS_COMPLETE"
            r["legacy_test_name_verification"] = verify_final_test_names(
                req["old198_tests"], ledger["rust_test_name_replacements"],
                previous["Rust_tests"]["names"], (out / "regression/logs/workspace_tests.stdout.txt").read_bytes())
            r["Rust_tests"] = previous["Rust_tests"]
            binary = root.parent / "target/release/genezis-core"
            material = out / "regression/material/material.json"
            source_tools = root / "docs/development/DEV-05"
        r["binary"] = {"sha256": sha(binary.read_bytes()), "bytes": binary.stat().st_size}
        run("audit_probes", [sys.executable, str(program / "fixtures/audit/probes.py"), str(source_tools), str(out / "audit"), str(binary), str(material)], timeout=900)
        audit = json.loads((out / "audit/out/RESULT.json").read_bytes())
        assert audit["status"] == "REAL_INSTALLED_CLI_CASES_COMPLETE" and len(audit["cases"]) == 9
        mismatch = {v["id"] for v in audit["cases"] if v["actual_exit"] != v["expected_exit"]}
        r["audit9"] = {"cases": 9, "mismatch_ids": sorted(mismatch), "rows": audit["cases"], "saved_script_sha256": pins[HERE + "fixtures/audit/probes.py"]}
        assert mismatch == (EXPECTED_SIX if a.mode == "baseline" else set()), mismatch
        run("material_augment", [str(signing), str(program / "fixtures/augment_material.py"), "--material", str(material), "--output", str(out / "r1_material")])
        run("extra_controls", [sys.executable, str(program / "evidence/run_extra.py"), "--source-fixtures", str(source_tools), "--program", str(program),
            "--output", str(out / "extra"), "--binary", str(binary), "--material", str(out / "r1_material/material.json")], timeout=1200)
        extra = json.loads((out / "extra/out/RESULT.json").read_bytes())
        assert extra["status"] == "REAL_INSTALLED_CLI_CASES_COMPLETE" and len(extra["cases"]) == req["extra_controls"]
        mismatches = [v["id"] for v in extra["cases"] if v["actual_exit"] != v["expected_exit"]]
        r["extra_controls"] = {"cases": len(extra["cases"]), "mismatch_ids": mismatches, "rows": extra["cases"], "baseline_observation_only": a.mode == "baseline"}
        if a.mode == "final":
            assert not mismatches, mismatches
        r["status"] = "BASELINE_6_AUDIT_MISMATCHES_REPRODUCED" if a.mode == "baseline" else "S5_DEV05_R1_ENGINEERING_CHECKS_COMPLETE"
        if a.mode == "final":
            r["own_scope_status"] = "OWN_SCOPE_COMPLETE"
    except Exception as error:
        r["failure"] = {"class": type(error).__name__, "detail": str(error)}
    finally:
        changed = [v["path"] for v in r["source_inputs"] if root is None or not (root / v["path"]).is_file() or sha((root / v["path"]).read_bytes()) != v["sha256"]]
        r["source_files_changed"] = changed
        rel = [path.split("/" + a.mode + "/", 1)[1] for path in allow]
        missing = [v for v in rel if v != "RESULT.json" and not (out / v).is_file()]
        r["missing_allowlisted_outputs"] = missing
        r["output_hashes"] = {v: sha((out / v).read_bytes()) for v in rel if v != "RESULT.json" and (out / v).is_file()}
        if changed or missing:
            r["status"] = "CHANGES_REQUIRED"
            r.pop("own_scope_status", None)
        (out / "RESULT.json").write_text(json.dumps(r, indent=2) + "\n")
        print(json.dumps({"status": r["status"], "steps": len(r["steps"]), "changed_inputs": len(changed), "missing_outputs": len(missing)}))
    return r["status"] not in ("BASELINE_6_AUDIT_MISMATCHES_REPRODUCED", "S5_DEV05_R1_ENGINEERING_CHECKS_COMPLETE")


if __name__ == "__main__":
    raise SystemExit(main())
