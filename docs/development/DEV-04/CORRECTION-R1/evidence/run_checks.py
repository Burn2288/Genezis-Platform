"""Pinned DEV04-R1 old-X4 baseline and chief-authorized exact-X-prime qualification."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = "docs/development/DEV-04/CORRECTION-R1/"
PARENT = "docs/development/DEV-04/evidence/run_checks.py"
OLD = "b59637172fe87cd5d60de4ed0901c64b9a19a09f"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for n in ("repo", "output", "cargo-home", "rustup-home"):
        p.add_argument("--" + n, type=Path, required=True)
    for n in ("source-sha", "source-tree", "checker-sha"):
        p.add_argument("--" + n, required=True)
    p.add_argument("--mode", choices=("baseline", "final"), required=True)
    p.add_argument("--qualification-authorized", action="store_true")
    a = p.parse_args()
    if not __debug__ or (a.mode == "baseline" and a.source_sha != OLD):
        p.error("Baseline requires exact old X4, assertions enabled")
    if a.mode == "final" and (not a.qualification_authorized or a.source_sha != a.checker_sha):
        p.error("Wait for chief-authorized exact X-prime with source-contained checker")

    def git(*args):
        return subprocess.check_output(["git", "-C", str(a.repo.resolve()), *args])

    assert git("rev-parse", a.source_sha + "^{commit}").decode().strip() == a.source_sha
    assert git("rev-parse", a.source_sha + "^{tree}").decode().strip() == a.source_tree
    assert Path(__file__).read_bytes() == git("show", a.checker_sha + ":" + HERE + "evidence/run_checks.py")
    pinned = {}
    for name in ("fixtures/cases.jsonl", "fixtures/provenance.json", "fixtures/probe.rs", "evidence/test_requirements.json", "evidence/generate_cases.py", "evidence/artifact_paths.json", "evidence/run_checks.py"):
        pinned[HERE + name] = sha(git("show", a.checker_sha + ":" + HERE + name))
    raw = git("show", a.checker_sha + ":" + HERE + "fixtures/cases.jsonl")
    cases = [json.loads(s) for s in raw.splitlines()]
    provenance = json.loads(git("show", a.checker_sha + ":" + HERE + "fixtures/provenance.json"))
    assert len(cases) == 49 and sha(raw) == provenance["cases_sha256"]
    assert pinned[HERE + "evidence/generate_cases.py"] == provenance["generator_sha256"]
    for path, digest in provenance["inputs"].items():
        assert sha(git("show", OLD + ":" + path)) == digest
        assert git("show", OLD + ":" + path) == git("show", a.source_sha + ":" + path)
    req = json.loads(git("show", a.checker_sha + ":" + HERE + "evidence/test_requirements.json"))
    allow = json.loads(git("show", a.checker_sha + ":" + HERE + "evidence/artifact_paths.json"))[a.mode + "_paths"]
    out = a.output.resolve()
    assert not out.exists(), "Fresh output and target required"
    out.mkdir(parents=True)
    logs = out / "logs"
    logs.mkdir()
    env = {k: v for k, v in os.environ.items() if not k.startswith(("CARGO_", "RUSTUP_")) and k not in ("RUSTFLAGS", "RUSTDOCFLAGS", "RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER")}
    env.update(PYTHONDONTWRITEBYTECODE="1", CARGO_HOME=str(a.cargo_home.resolve()), RUSTUP_HOME=str(a.rustup_home.resolve()))
    env["PATH"] = str(a.cargo_home.resolve() / "bin") + os.pathsep + env.get("PATH", "")
    r = {"status": "CHANGES_REQUIRED", "mode": a.mode, "source_sha": a.source_sha,
         "source_tree": a.source_tree, "checker_sha": a.checker_sha, "checker_inputs": pinned,
         "steps": [], "source_inputs": [], "DEV03_audit_1": "BLOCKED_INDEPENDENT_REPLAY",
         "DEV04_audit_1": "CHANGES_REQUIRED", "independent_PASS": "NOT_ASSIGNED", "audit_2": "UNASSIGNED",
         "limits": "Engineering only; original literal component set. No extra AI, new privileged mount namespace, content scan, SQL, startup, full artifact verifier CLI, live/deploy/main/DEV05."}
    root = None
    try:
        parent = out / "parent_runner.py"
        parent.write_bytes(git("show", a.source_sha + ":" + PARENT))
        argv = [sys.executable, str(parent), "--repo", str(a.repo.resolve()), "--source-sha", a.source_sha,
                "--source-tree", a.source_tree, "--checker-sha", a.source_sha, "--output", str(out / "regression"),
                "--cargo-home", str(a.cargo_home.resolve()), "--rustup-home", str(a.rustup_home.resolve()), "--qualification-authorized"]
        ran = subprocess.run(argv, env=env, capture_output=True, timeout=2400)
        r["parent_invocation"] = {"argv": argv, "expected_exit": 0, "actual_exit": ran.returncode,
                                  "runner_sha256": sha(parent.read_bytes()), "stdout": ran.stdout.decode(errors="replace"),
                                  "stderr": ran.stderr.decode(errors="replace"),
                                  "interpretation": "Unchanged old runner used for baseline regression execution" if a.mode == "baseline" else "Final regression execution"}
        previous = json.loads((out / "regression/RESULT.json").read_bytes())
        r["clean_regression"] = previous
        r["steps"].extend(previous["steps"])
        r["source_inputs"] = previous["source_inputs"]
        root = out / "regression/regression/regression/regression/regression/source"
        target = root.parent / "target"
        for path in (out / "regression/logs").iterdir():
            (logs / path.name).write_bytes(path.read_bytes())
        assert ran.returncode == 0 and previous["status"] == "S5_DEV04_ENGINEERING_CHECKS_COMPLETE"
        assert set(req["old163_tests"]) <= set(previous["Rust_tests"]["names"])
        probe = out / "directories.rs"
        probe.write_bytes(git("show", a.checker_sha + ":" + HERE + "fixtures/probe.rs"))
        deps = target / "release/deps"
        argv = [str(a.cargo_home.resolve() / "bin/rustc"), "+1.85.0", "--edition=2024", str(probe), "-L", "dependency=" + str(deps), "-o", str(out / "directories")]
        libraries = {}
        for name in ("genezis_runtime", "serde_json"):
            candidates = list(deps.glob("lib" + name + "-*.rlib"))
            assert len(candidates) == 1
            argv += ["--extern", name + "=" + str(candidates[0])]
            libraries[name] = sha(candidates[0].read_bytes())

        def run(name, command, data=None):
            process = subprocess.run(command, input=data, env=env, cwd=out, capture_output=True, timeout=180)
            for stream, body in (("stdout", process.stdout), ("stderr", process.stderr)):
                (logs / (name + "." + stream + ".txt")).write_bytes(body)
            r["steps"].append({"id": name, "argv": command, "expected_exit": 0, "actual_exit": process.returncode,
                               "stdout_sha256": sha(process.stdout), "stderr_sha256": sha(process.stderr)})
            assert process.returncode == 0
            return process.stdout

        run("empty_directories_compile", argv)
        rows = [json.loads(s) for s in run("empty_directories_execute", [str(out / "directories")], raw).splitlines()]
        assert len(rows) == 49 and [v["id"] for v in rows] == [c["id"] for c in cases]
        mismatch = []
        for case, row in zip(cases, rows):
            wanted = True if a.mode == "baseline" else case["expected_snapshot"]
            row["matched"] = row["snapshot"] == wanted and row["combined"] == wanted
            if a.mode == "baseline":
                row["matched"] &= row["snapshot_entries"] == len(case["entries"])
            elif not wanted:
                row["matched"] &= row["combined_error"] == "InvalidFilesystem" and row["snapshot_error"] is not None
            if not row["matched"]:
                mismatch.append(row["id"])
        r["directory_probes"] = {"cases": 49, "negative_controls": 12, "positive_controls": 37,
                                  "matched": 49 - len(mismatch), "mismatch_ids": mismatch, "rows": rows,
                                  "input_sha256": sha(raw), "probe_sha256": sha(probe.read_bytes()),
                                  "rlib_sha256": libraries, "executable_sha256": sha((out / "directories").read_bytes())}
        assert not mismatch, mismatch
        r["Rust_tests"] = previous["Rust_tests"]
        r["binary"] = previous["binary"]
        r["status"] = "BASELINE_12_EMPTY_RESERVED_DIRECTORIES_ACCEPTED" if a.mode == "baseline" else "S5_DEV04_R1_ENGINEERING_CHECKS_COMPLETE"
        if a.mode == "final":
            r["own_scope_status"] = "OWN_SCOPE_COMPLETE"
    except Exception as error:
        r["failure"] = {"class": type(error).__name__, "detail": str(error)}
    finally:
        changed = [v["path"] for v in r["source_inputs"] if root is None or not (root / v["path"]).is_file() or sha((root / v["path"]).read_bytes()) != v["sha256"]]
        r["source_files_changed"] = changed
        r["log_hashes"] = {p.name: sha(p.read_bytes()) for p in sorted(logs.iterdir())}
        expected = {path.split("/" + a.mode + "/", 1)[1] for path in allow}
        r["output_allowlist_matches"] = expected == {"RESULT.json"} | {"logs/" + p.name for p in logs.iterdir()}
        if changed or not r["output_allowlist_matches"]:
            r["status"] = "CHANGES_REQUIRED"
            r.pop("own_scope_status", None)
        (out / "RESULT.json").write_text(json.dumps(r, indent=2) + "\n")
        print(json.dumps({"status": r["status"], "steps": len(r["steps"]), "changed_source_files": len(changed)}))
    return r["status"] not in ("BASELINE_12_EMPTY_RESERVED_DIRECTORIES_ACCEPTED", "S5_DEV04_R1_ENGINEERING_CHECKS_COMPLETE")


if __name__ == "__main__":
    raise SystemExit(main())
