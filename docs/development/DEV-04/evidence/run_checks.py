"""Final DEV04 qualification only after chief supplies exact integrated X4.
Uses unchanged DEV03-R1 runner: clean locked release/workspace tests plus all
134 prior tests, 66 snapshot variants, 35 signed paths, 151 vectors, 12/86/106 probes.
No startup, SQL execution, CLI implementation, live actions, or independent PASS.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = "docs/development/DEV-04/evidence/"
PARENT = "docs/development/DEV-03/CORRECTION-R1/evidence/run_checks.py"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("repo", "output", "cargo-home", "rustup-home"):
        parser.add_argument("--" + name, type=Path, required=True)
    for name in ("source-sha", "source-tree", "checker-sha"):
        parser.add_argument("--" + name, required=True)
    parser.add_argument("--qualification-authorized", action="store_true")
    args = parser.parse_args()
    if not __debug__ or not args.qualification_authorized or args.source_sha != args.checker_sha:
        parser.error("Chief exact integrated X4 and source-contained checker required")

    def git(*argv):
        return subprocess.check_output(["git", "-C", str(args.repo.resolve()), *argv])

    assert git("rev-parse", args.source_sha + "^{commit}").decode().strip() == args.source_sha
    assert git("rev-parse", args.source_sha + "^{tree}").decode().strip() == args.source_tree
    assert Path(__file__).read_bytes() == git("show", args.source_sha + ":" + HERE + "run_checks.py")
    requirements = json.loads(git("show", args.source_sha + ":" + HERE + "test_requirements.json"))
    allowlist = json.loads(git("show", args.source_sha + ":" + HERE + "artifact_paths.json"))["final_paths"]
    out = args.output.resolve()
    assert not out.exists(), "Fresh output and target required"
    out.mkdir(parents=True)
    logs = out / "logs"
    logs.mkdir()
    env = {k: v for k, v in os.environ.items() if not k.startswith(("CARGO_", "RUSTUP_")) and k not in ("RUSTFLAGS", "RUSTDOCFLAGS", "RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER")}
    env.update(PYTHONDONTWRITEBYTECODE="1", CARGO_HOME=str(args.cargo_home.resolve()), RUSTUP_HOME=str(args.rustup_home.resolve()))
    env["PATH"] = str(args.cargo_home.resolve() / "bin") + os.pathsep + env.get("PATH", "")
    result = {"status": "CHANGES_REQUIRED", "source_sha": args.source_sha,
              "source_tree": args.source_tree, "checker_sha": args.checker_sha,
              "steps": [], "source_inputs": [],
              "DEV03_audit_1": "BLOCKED_INDEPENDENT_REPLAY",
              "independent_PASS": "NOT_ASSIGNED", "audit_2": "UNASSIGNED",
              "scope": "Engineering synthetic real Linux trees only. No extra AI, startup, SQL, full artifact verifier CLI, live, deployment, or general atomic filesystem snapshot guarantee."}
    root = None
    try:
        capability = out / "linux_capability.py"
        capability.write_bytes(git("show", args.source_sha + ":" + HERE + "linux_capability.py"))
        command = [sys.executable, str(capability)]
        ran = subprocess.run(command, env=env, capture_output=True, timeout=30)
        for stream, data in (("stdout", ran.stdout), ("stderr", ran.stderr)):
            (logs / ("linux_capability." + stream + ".txt")).write_bytes(data)
        capability_step = {"id": "linux_capability", "argv": command,
                           "expected_exit": 0, "actual_exit": ran.returncode,
                           "stdout_sha256": sha(ran.stdout), "stderr_sha256": sha(ran.stderr)}
        result["steps"].append(capability_step)
        assert ran.returncode == 0
        result["linux_capability"] = json.loads(ran.stdout)
        parent = out / "parent_runner.py"
        parent.write_bytes(git("show", args.source_sha + ":" + PARENT))
        command = [sys.executable, str(parent), "--repo", str(args.repo.resolve()),
                   "--source-sha", args.source_sha, "--source-tree", args.source_tree,
                   "--checker-sha", args.source_sha, "--output", str(out / "regression"),
                   "--cargo-home", str(args.cargo_home.resolve()),
                   "--rustup-home", str(args.rustup_home.resolve()), "--qualification-authorized"]
        ran = subprocess.run(command, env=env, capture_output=True, timeout=2400)
        result["parent_invocation"] = {"argv": command, "actual_exit": ran.returncode,
                                       "expected_exit": 0, "runner_sha256": sha(parent.read_bytes()),
                                       "stdout": ran.stdout.decode(errors="replace"),
                                       "stderr": ran.stderr.decode(errors="replace")}
        r = json.loads((out / "regression/RESULT.json").read_bytes())
        result["clean_regression"] = r
        result["steps"].extend(r["steps"])
        result["source_inputs"] = r["source_inputs"]
        root = out / "regression/regression/regression/regression/source"
        for path in (out / "regression/logs").iterdir():
            (logs / path.name).write_bytes(path.read_bytes())
        assert ran.returncode == 0 and r["status"] == "S5_DEV03_R1_ENGINEERING_CHECKS_COMPLETE"
        actual = r["Rust_tests"]
        assert set(requirements["old134_tests"]) <= set(actual["names"])
        assert set(requirements["DEV04_required_tests"]) <= set(actual["names"])
        assert r["path_probes"]["matched"] == 35
        old = r["clean_regression"]
        assert old["DEV03"]["snapshot_variants"] == 66 and old["UTC106"]["matched"] == 106
        assert old["clean_regression"]["audit86"]["matched"] == 86
        legacy = old["clean_regression"]["clean_regression"]
        assert legacy["finding_probes"]["matched"] == 12 and legacy["Rust_tests"]["DEV02_vector_cases"] == 151
        result["Rust_tests"] = actual
        result["DEV04"] = {"required_test_names": requirements["DEV04_required_tests"],
                           "material_DEV03_variants": 53, "real_signed_path_controls": 35,
                           "deterministic_mutation_and_read_error": "S3 private unit tests execute as part of workspace; inspect names/raw logs",
                           "mount_boundary": "Kernel existing-mount EXDEV probe; no new namespace permitted. Not claimed as deterministic adapter mount test."}
        result["binary"] = r["binary"]
        result["log_hashes"] = {p.name: sha(p.read_bytes()) for p in sorted(logs.iterdir())}
        result["status"] = "S5_DEV04_ENGINEERING_CHECKS_COMPLETE"
        result["own_scope_status"] = "OWN_SCOPE_COMPLETE"
    except Exception as error:
        result["failure"] = {"class": type(error).__name__, "detail": str(error)}
    finally:
        changed = [v["path"] for v in result["source_inputs"] if root is None or not (root / v["path"]).is_file() or sha((root / v["path"]).read_bytes()) != v["sha256"]]
        result["source_files_changed"] = changed
        if changed:
            result["status"] = "CHANGES_REQUIRED"
            result.pop("own_scope_status", None)
        expected = {p.removeprefix(HERE + "final/") for p in allowlist}
        actual_files = {"RESULT.json"} | {"logs/" + p.name for p in logs.iterdir()}
        result["output_allowlist_matches"] = expected == actual_files
        if expected != actual_files:
            result["status"] = "CHANGES_REQUIRED"
            result.pop("own_scope_status", None)
        (out / "RESULT.json").write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps({"status": result["status"], "steps": len(result["steps"]), "changed_source_files": len(changed)}))
    return result["status"] != "S5_DEV04_ENGINEERING_CHECKS_COMPLETE"


if __name__ == "__main__":
    raise SystemExit(main())
