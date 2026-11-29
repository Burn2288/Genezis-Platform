"""Check exact Git source/delivery, archived inputs, evidence hashes and MSRV.

The frozen D2 subtree below was independently read through GitHub's tree API at
the accepted D2 commit; its content-addressed identity is compared locally.
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import tomllib
from pathlib import Path

X = "628af18056dfcfc08846f548ce890a5feec5dead"
D = "8df0d9d62f708e18dd28e694ce4bded86b760d28"
BASE = "a71eb3e0cbef12a4dc711a72eda8827dfb6470c7"
X_TREE = "e72fe556c601249e9b7776d79383e8e9935d44d6"
D_TREE = "76a11e9cdb36629193ddbdb2e11a095a9b5b8865"
D2_COMMIT = "5d1c3262e936c5a2bb3f8cdb1743cee099103842"
D2_SUBTREE = "edc8f929ceea476e7a3a269e6417b69d10247f5f"
PREFIX = "docs/development/DEV-01/CORRECTION-R1/"
SHA = lambda b: hashlib.sha256(b).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ["repo", "replay", "toolchain", "output"]:
        parser.add_argument("--" + name, required=True, type=Path)
    a = parser.parse_args()
    repo, replay, tc = a.repo.resolve(), a.replay.resolve(), a.toolchain.resolve()
    def git(*args):
        return subprocess.check_output(["git", "-C", str(repo), *args])
    def read(ref, path):
        return git("show", ref + ":" + path)
    def tree(ref):
        result = {}
        for raw in git("ls-tree", "-r", "-z", ref).split(b"\0"):
            if not raw:
                continue
            left, path = raw.split(b"\t", 1)
            mode, kind, oid = left.decode().split()
            result[path.decode()] = dict(mode=mode, type=kind, blob=oid)
        return result
    def ancestor(parent, child):
        return subprocess.run(["git", "-C", str(repo), "merge-base", "--is-ancestor", parent, child]).returncode == 0
    assert git("rev-parse", X + "^{tree}").decode().strip() == X_TREE
    assert git("rev-parse", D + "^{tree}").decode().strip() == D_TREE
    assert ancestor(BASE, X) and ancestor(X, D)
    x, d, base = tree(X), tree(D), tree(BASE)
    assert len(x) == 1958 and len(d) == 1990
    changed = [p for p in x if d.get(p) != x[p]]
    added = sorted(set(d) - set(x))
    paths = json.loads(read(X, PREFIX + "evidence/artifact_paths.json"))
    allowed = set(paths["final_paths"]) | {PREFIX + "HANDOFF.md"}
    assert not changed and set(added) == allowed and len(added) == 32
    d2 = {ref: git("rev-parse", ref + ":docs/d2/v2").decode().strip() for ref in [BASE, X, D]}
    assert set(d2.values()) == {D2_SUBTREE}
    protected = [p for p in base if p.startswith("docs/auditor/") or
                 p.startswith("docs/development/DEV-01/evidence/final/")]
    assert all(x.get(p) == base[p] for p in protected)
    own = json.loads((replay / "RESULT.json").read_text())
    engineer = json.loads(read(D, PREFIX + "evidence/final/RESULT.json"))
    assert own["status"] == engineer["status"] == "S5_R1_ENGINEERING_CHECKS_COMPLETE"
    assert own["source_sha"] == engineer["source_sha"] == X
    assert own["source_tree"] == engineer["source_tree"] == X_TREE
    assert own["source_inputs"] == engineer["source_inputs"]
    assert own["input_manifest_sha256"] == engineer["input_manifest_sha256"]
    assert len(own["source_inputs"]) == len(x)
    source_errors = []
    for entry in own["source_inputs"]:
        p = entry["path"]
        file = replay / "source" / p
        raw = file.read_bytes()
        blob = hashlib.sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest()
        mode = "100755" if file.stat().st_mode & 0o111 else "100644"
        if SHA(raw) != entry["sha256"] or len(raw) != entry["bytes"] or x[p] != dict(mode=mode, type="blob", blob=blob):
            source_errors.append(p)
    assert not source_errors
    log_checks = []
    for label, report, location in [("engineer_final", engineer, PREFIX + "evidence/final/"),
                                    ("engineer_baseline", json.loads(read(X, PREFIX + "evidence/baseline/RESULT.json")), PREFIX + "evidence/baseline/")]:
        for step in report["steps"]:
            for stream in ["stdout", "stderr"]:
                path = location + "logs/" + step["id"] + "." + stream + ".txt"
                actual = SHA(read(D, path))
                expected = step[stream + "_sha256"]
                assert actual == expected, path
                log_checks.append(dict(report=label, path=path, sha256=actual, matched=True))
    for step in own["steps"]:
        assert step["matched"] and step["actual_exit"] == step["expected_exit"]
        for stream in ["stdout", "stderr"]:
            raw = (replay / "logs" / (step["id"] + "." + stream + ".txt")).read_bytes()
            assert SHA(raw) == step[stream + "_sha256"]
    audit_cases = read(BASE, "docs/auditor/DEV-01-AUDIT-2026-11-29/evidence/probes/probe_cases.json")
    assert read(X, PREFIX + "evidence/probe_cases.json") == audit_cases
    assert own["finding_probes"]["case_file_sha256"] == SHA(audit_cases)
    assert own["finding_probes"]["matched"] == engineer["finding_probes"]["matched"] == 12
    assert own["binary"] == engineer["binary"]
    assert not own["source_files_changed"] and not engineer["source_files_changed"]
    extract = lambda raw: set(re.findall(r"#\[test\]\s*fn (\w+)", raw.decode()))
    previous_tests = extract(read(BASE, "crates/runtime/src/config/tests.rs"))
    current_tests = extract(read(X, "crates/runtime/src/config/tests.rs"))
    removed = sorted(previous_tests - current_tests)
    assert removed == ["json_schema_integer_semantics_do_not_round_through_f64"]
    env = os.environ.copy()
    env.update(CARGO_HOME=str(tc / "cargo"), RUSTUP_HOME=str(tc / "rustup"))
    command = [str(tc / "cargo/bin/cargo"), "+1.85.0", "metadata", "--offline", "--locked", "--format-version", "1"]
    run = subprocess.run(command, cwd=replay / "source", env=env, capture_output=True, check=True)
    metadata = json.loads(run.stdout)
    dependencies = []
    for package in metadata["packages"]:
        version = package.get("rust_version")
        normalized = tuple(map(int, version.split("."))) if version else None
        if normalized:
            normalized = (normalized + (0, 0, 0))[:3]
            assert normalized <= (1, 85, 0), (package["name"], version)
        dependencies.append(dict(name=package["name"], version=package["version"], rust_version=version))
    # Cargo already checked archives; independently hash the exact local downloads.
    lock = tomllib.loads(read(X, "Cargo.lock").decode())
    archives = []
    for package in lock["package"]:
        if not package.get("source", "").startswith("registry+"):
            continue
        filename = package["name"] + "-" + package["version"] + ".crate"
        files = list((tc / "cargo/registry/cache").glob("*/" + filename))
        assert len(files) == 1, filename
        actual = SHA(files[0].read_bytes())
        assert actual == package["checksum"], filename
        archives.append(dict(file=filename, sha256=actual))
    result = dict(status="PASS", source_sha=X, source_tree=X_TREE, delivery_sha=D, delivery_tree=D_TREE,
        base_sha=BASE, baseline_is_ancestor=True, source_is_ancestor=True,
        source_files=len(x), delivery_files=len(d), changed_or_missing_source_files=changed,
        allowed_added_paths=added, predeclared_final_paths=len(paths["final_paths"]),
        frozen_d2=dict(accepted_commit=D2_COMMIT, subtree=D2_SUBTREE, observed=d2, unchanged=True,
                       method="Accepted commit subtree read through GitHub tree API; compared to local exact Git objects"),
        historical_protected_paths=len(protected), historical_protected_unchanged=True,
        input_hashes_verified=len(own["source_inputs"]), source_blob_mode_errors=source_errors,
        input_manifest_sha256=own["input_manifest_sha256"], engineer_log_checks=log_checks,
        own_runner_steps=len(own["steps"]), own_runner_logs_verified=2 * len(own["steps"]),
        binary=own["binary"], binary_equals_engineer=True, cargo_lock_sha256=SHA(read(X, "Cargo.lock")),
        unchanged_auditor_case_file_sha256=SHA(audit_cases), replaced_test_names=removed,
        replacement_reason="Old assertion rejected schema-valid >u64 versions; now exact version/type/grammar and origin tests cover the corrected contract",
        new_loader_test_names=sorted(current_tests - previous_tests),
        dependencies=dependencies, dependency_archive_checksums=archives,
        no_new_build_from_report_only_delivery_required=True)
    a.output.parent.mkdir(parents=True, exist_ok=True)
    a.output.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps({k:result[k] for k in ["status", "source_files", "delivery_files", "input_hashes_verified", "own_runner_steps", "own_runner_logs_verified", "binary"]}, indent=2))
    print("Engineer log digests checked:", len(log_checks), "; pinned crate archives:", len(archives))


if __name__ == "__main__":
    main()
