"""Final-only DEV05 exact-X5 clean regression plus real installed CLI custody.
No auditor is launched. Prepare Docker/signing dependencies before independent replay.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys

HERE = "docs/development/DEV-05/"
PARENT = "docs/development/DEV-04/CORRECTION-R1/evidence/run_checks.py"
BASE = "40edefad9af396fe3069ccf20a531149f1bbb1f1"
INPUTS = ["fixtures/generate.py", "fixtures/cli_cases.json", "fixtures/requirements.txt", "evidence/Dockerfile",
          "evidence/custody.py", "evidence/custody_suite.py", "evidence/run_checks.py", "evidence/test_requirements.json", "evidence/artifact_paths.json"]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for n in ("repo", "output", "cargo-home", "rustup-home", "signing-python"):
        p.add_argument("--" + n, type=Path, required=True)
    for n in ("source-sha", "source-tree", "checker-sha"):
        p.add_argument("--" + n, required=True)
    p.add_argument("--qualification-authorized", action="store_true")
    a = p.parse_args()
    if not __debug__ or not a.qualification_authorized or a.source_sha != a.checker_sha:
        p.error("Wait for chief's exact X5 containing all checker inputs")

    def git(*args):
        return subprocess.check_output(["git", "-C", str(a.repo.resolve()), *args])

    assert git("rev-parse", a.source_sha + "^{commit}").decode().strip() == a.source_sha
    assert git("rev-parse", a.source_sha + "^{tree}").decode().strip() == a.source_tree
    assert Path(__file__).read_bytes() == git("show", a.source_sha + ":" + HERE + "evidence/run_checks.py")
    assert git("rev-parse", a.source_sha + ":docs/d2/v2") == git("rev-parse", BASE + ":docs/d2/v2")

    def entries(commit):
        return {entry.split(b"\t", 1)[1]: entry.split(b"\t", 1)[0] for entry in git("ls-tree", "-r", "-z", commit).split(b"\0") if entry}

    baseline_entries, source_entries = entries(BASE), entries(a.source_sha)
    for path, metadata in baseline_entries.items():
        if path.startswith((b"docs/auditor/", b"docs/development/DEV-01/", b"docs/development/DEV-02/", b"docs/development/DEV-03/", b"docs/development/DEV-04/")):
            assert source_entries.get(path) == metadata, "Historical input changed: " + path.decode()
    out = a.output.resolve()
    assert not out.exists(), "Fresh source and target required"
    out.mkdir(parents=True)
    logs = out / "logs"
    logs.mkdir()
    checker = out / "checker"
    pins = {}
    for name in INPUTS:
        data = git("show", a.source_sha + ":" + HERE + name)
        path = checker / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        pins[HERE + name] = sha(data)
    req = json.loads((checker / "evidence/test_requirements.json").read_bytes())
    cases = json.loads((checker / "fixtures/cli_cases.json").read_bytes())
    allow = json.loads((checker / "evidence/artifact_paths.json").read_bytes())["final_paths"]
    env = {k: v for k, v in os.environ.items() if not k.startswith(("CARGO_", "RUSTUP_")) and k not in ("RUSTFLAGS", "RUSTDOCFLAGS", "RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER")}
    env.update(PYTHONDONTWRITEBYTECODE="1", CARGO_HOME=str(a.cargo_home.resolve()), RUSTUP_HOME=str(a.rustup_home.resolve()))
    env["PATH"] = str(a.cargo_home.resolve() / "bin") + os.pathsep + env.get("PATH", "")
    r = {"status": "CHANGES_REQUIRED", "source_sha": a.source_sha, "source_tree": a.source_tree,
         "checker_sha": a.checker_sha, "checker_inputs": pins, "steps": [], "source_inputs": [],
         "DEV03_audit_1": "PASS", "DEV04_audit_1": "PASS", "DEV05_audit_1": "PENDING_AUDIT",
         "audit_2": "UNASSIGNED", "independent_PASS": "NOT_ASSIGNED", "achieved_level": "NONE",
         "limits": "Synthetic installed CLI, UID0 authorized operator per chief DECISIONS. No setuid/override, auditor, extra AI, SQL execution, startup/live/deploy/main/DEV06."}
    r["frozen_history_checks"] = {"baseline": BASE, "D2_subtree_unchanged": True, "existing_audit_and_DEV01_04_entries_unchanged": True}
    root = None

    def run(name, argv, timeout=120):
        process = subprocess.run(argv, env=env, capture_output=True, timeout=timeout)
        for stream, data in (("stdout", process.stdout), ("stderr", process.stderr)):
            (logs / (name + "." + stream + ".txt")).write_bytes(data)
        r["steps"].append({"id": name, "argv": argv, "actual_exit": process.returncode, "expected_exit": 0,
                           "stdout_sha256": sha(process.stdout), "stderr_sha256": sha(process.stderr)})
        assert process.returncode == 0, (name, process.returncode)
        return process.stdout

    try:
        image = "genezis-dev05-s5-tools:bookworm"
        dockerfile = checker / "evidence/Dockerfile"
        run("custody_tools_build", ["docker", "build", "--tag", image, "--label", "genezis.dev05.dockerfile_sha256=" + sha(dockerfile.read_bytes()), "--file", str(dockerfile), str(dockerfile.parent)], timeout=600)
        parent = out / "parent_runner.py"
        parent.write_bytes(git("show", a.source_sha + ":" + PARENT))
        command = [sys.executable, str(parent), "--repo", str(a.repo.resolve()), "--source-sha", a.source_sha,
                   "--source-tree", a.source_tree, "--checker-sha", a.source_sha, "--mode", "final", "--qualification-authorized",
                   "--output", str(out / "regression"), "--cargo-home", str(a.cargo_home.resolve()), "--rustup-home", str(a.rustup_home.resolve())]
        run("full_regression", command, timeout=2400)
        previous = json.loads((out / "regression/RESULT.json").read_bytes())
        r["clean_regression"] = previous
        r["steps"].extend(previous["steps"])
        r["source_inputs"] = previous["source_inputs"]
        root = out / "regression/regression/regression/regression/regression/regression/source"
        for path in (out / "regression/logs").iterdir():
            (logs / path.name).write_bytes(path.read_bytes())
        assert previous["status"] == "S5_DEV04_R1_ENGINEERING_CHECKS_COMPLETE"
        assert set(req["old166_tests"]) <= set(previous["Rust_tests"]["names"])
        assert previous["directory_probes"]["matched"] == 49
        executable = root.parent / "target/release/genezis-core"
        r["binary"] = {"sha256": sha(executable.read_bytes()), "bytes": executable.stat().st_size}
        clock = run("fixture_clock", ["docker", "run", "--rm", "--network", "none", "--read-only", image,
            "python3", "-c", "from datetime import datetime,timezone; print(datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))"]).decode().strip()
        run("material_generate", [str(a.signing_python.resolve()), str(checker / "fixtures/generate.py"), "--utc", clock, "--output", str(out / "material")])
        provenance = json.loads((out / "material/provenance.json").read_bytes())
        assert provenance["generator_sha256"] == pins[HERE + "fixtures/generate.py"]
        assert provenance["dependencies"] == req["signing_dependencies"]
        assert provenance["material_sha256"] == sha((out / "material/material.json").read_bytes())
        run("custody_cli_suite", [sys.executable, str(checker / "evidence/custody_suite.py"), "--binary", str(executable),
            "--material", str(out / "material/material.json"), "--output", str(out / "custody"), "--image", image], timeout=2400)
        suite = json.loads((out / "custody/RESULT.json").read_bytes())
        r["installed_CLI"] = suite
        assert suite["status"] == "REAL_INSTALLED_CLI_CASES_COMPLETE" and not suite["capability_only"]
        assert len(suite["cases"]) == len(cases) == req["real_CLI_cases"]
        assert [v["id"] for v in suite["cases"]] == [v["id"] for v in cases]
        assert all(v["actual_exit"] == v["expected_exit"] and v["observed_network_syscalls"] == 0 and v["observed_exec_calls"] == 1 and v["payload_marker_absent"] for v in suite["cases"])
        assert suite["binary_sha256"] == r["binary"]["sha256"]
        image_metadata = json.loads((out / "custody/image.stdout.txt").read_bytes())[0]
        assert image_metadata["Config"]["Labels"]["genezis.dev05.dockerfile_sha256"] == pins[HERE + "evidence/Dockerfile"]
        r["Rust_tests"] = previous["Rust_tests"]
        r["status"] = "S5_DEV05_ENGINEERING_CHECKS_COMPLETE"
        r["own_scope_status"] = "OWN_SCOPE_COMPLETE"
    except Exception as error:
        r["failure"] = {"class": type(error).__name__, "detail": str(error)}
    finally:
        changed = [v["path"] for v in r["source_inputs"] if root is None or not (root / v["path"]).is_file() or sha((root / v["path"]).read_bytes()) != v["sha256"]]
        r["source_files_changed"] = changed
        if root is not None and not changed:
            count = 0
            for entry in git("ls-tree", "-r", "-z", a.source_sha).split(b"\0"):
                if not entry:
                    continue
                metadata, path = entry.split(b"\t", 1)
                mode, kind, _ = metadata.split()
                candidate = root / path.decode()
                assert kind == b"blob" and stat.S_ISREG(candidate.lstat().st_mode)
                assert bool(candidate.stat().st_mode & 0o111) == (mode == b"100755")
                count += 1
            r["source_mode_type_checked"] = count
            assert count == len(r["source_inputs"])
        required = [v.split("/final/", 1)[1] for v in allow]
        missing = [v for v in required if v != "RESULT.json" and not (out / v).is_file()]
        r["missing_allowlisted_outputs"] = missing
        if changed or missing:
            r["status"] = "CHANGES_REQUIRED"
            r.pop("own_scope_status", None)
        r["output_hashes"] = {v: sha((out / v).read_bytes()) for v in required if v != "RESULT.json" and (out / v).is_file()}
        (out / "RESULT.json").write_text(json.dumps(r, indent=2) + "\n")
        print(json.dumps({"status": r["status"], "steps": len(r["steps"]), "source_files_changed": len(changed), "missing_outputs": len(missing)}))
    return r["status"] != "S5_DEV05_ENGINEERING_CHECKS_COMPLETE"


if __name__ == "__main__":
    raise SystemExit(main())
