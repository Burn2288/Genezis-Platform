"""Real Docker custody boundary and absolute installed CLI; never a Rust harness.
Preparation capability mode explicitly does not execute the verifier.
"""
import argparse
import base64
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import uuid

IMAGE = "genezis-dev05-s5-tools:bookworm"
MOUNTS = {"release": "/opt/genezis/release", "context": "/etc/genezis/release-verifier",
          "registry": "/etc/genezis/release-trust", "trusted": "/opt/genezis/trusted", "input": "/inputs", "evidence": "/evidence"}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--material", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--image", default=IMAGE)
    p.add_argument("--capability-only", action="store_true")
    a = p.parse_args()
    out = a.output.resolve()
    assert not out.exists()
    out.mkdir(parents=True)
    tools = out / "tools"
    tools.mkdir(mode=0o755)
    tools.chmod(0o755)
    shutil.copyfile(a.binary, tools / "genezis-core")
    (tools / "genezis-core").chmod(0o755)
    shutil.copyfile(a.material, tools / "material.json")
    script = Path(__file__).with_name("custody.py")
    shutil.copyfile(script, tools / "custody.py")
    for filename in ("material.json", "custody.py"):
        (tools / filename).chmod(0o644)
    cases = json.loads(script.parent.parent.joinpath("fixtures/cli_cases.json").read_bytes())
    if a.capability_only:
        cases = [{"id": "CUSTODY_CAPABILITY_ONLY", "exit": 0, "mutation": "none"}]
    steps = []

    def resource(argv, timeout=60, required=False):
        process = subprocess.run(argv, capture_output=True, timeout=timeout)
        steps.append({"id": "resource_" + str(len(steps)), "argv": argv, "actual_exit": process.returncode,
                      "expected_exit": 0 if required else None, "kind": "resource setup/cleanup, not a CLI semantic result",
                      "stdout_base64": base64.b64encode(process.stdout).decode(), "stderr_base64": base64.b64encode(process.stderr).decode(),
                      "stdout_sha256": sha(process.stdout), "stderr_sha256": sha(process.stderr)})
        if required:
            assert process.returncode == 0, process.stderr
        return process

    def run(name, argv, directory=out, expected=0):
        r = subprocess.run(argv, capture_output=True, timeout=120)
        (directory / (name + ".stdout.txt")).write_bytes(r.stdout)
        (directory / (name + ".stderr.txt")).write_bytes(r.stderr)
        steps.append({"id": name, "argv": argv, "actual_exit": r.returncode, "expected_exit": expected,
                      "stdout_sha256": sha(r.stdout), "stderr_sha256": sha(r.stderr)})
        assert r.returncode == expected, (name, r.returncode, r.stderr.decode(errors="replace"))
        return r.stdout

    result = {"status": "CHANGES_REQUIRED", "capability_only": a.capability_only, "steps": steps,
              "binary_sha256": sha(a.binary.read_bytes()), "material_sha256": sha(a.material.read_bytes()), "cases": []}
    try:
        image = json.loads(run("image", ["docker", "image", "inspect", a.image]))[0]
        result["image_id"] = image["Id"]
        result["container_privilege"] = "UID0 provisioning and authorized operator; no setuid, no production override. Host launcher remains unprivileged. CLI UID10001 negative is separate."
        for case in cases:
            name = "genezis-dev05-s5-" + uuid.uuid4().hex
            volumes = {key: name + "-" + key for key in MOUNTS}
            case_dir = out / "cases" / case["id"]
            case_dir.mkdir(parents=True)
            (tools / "case.json").write_text(json.dumps(case) + "\n")
            (tools / "case.json").chmod(0o644)
            created = []
            try:
                for volume in volumes.values():
                    created.append(volume)
                    resource(["docker", "volume", "create", volume], timeout=30, required=True)

                def command(readonly):
                    argv = ["docker", "run", "--network", "none"]
                    if readonly:
                        argv += ["--read-only", "--cap-drop", "ALL", "--tmpfs", "/tmp:rw,nosuid,nodev,size=8m,mode=1777", "--name", name]
                        if case.get("mutation") == "unprivileged":
                            argv += ["--user", "10001:10001"]
                    else:
                        argv += ["--rm", "--user", "0:0"]
                    argv += ["--mount", "type=bind,src=" + str(tools) + ",dst=/tools,readonly"]
                    for key, target in MOUNTS.items():
                        suffix = ",readonly" if readonly and key != "evidence" and not (key == "registry" and case.get("registry_rw")) else ""
                        argv += ["--mount", "type=volume,src=" + volumes[key] + ",dst=" + target + suffix]
                    return argv + [image["Id"], "python3", "/tools/custody.py"]

                setup = run("provision", command(False) + ["provision"], case_dir)
                provisioned = json.loads(setup)
                assert provisioned["uid"] == 0
                mode = "capability" if a.capability_only else "execute"
                observed = json.loads(run("execute", command(True) + [mode], case_dir))
                if a.capability_only:
                    assert observed["verifier_executed"] is False
                else:
                    assert observed["actual_exit"] == case["exit"]
                    if case["exit"] == 0:
                        assert observed["registry_uid"] == 0 and observed["registry_mode"] == "0o100600" and observed["registry_readonly_fd_mount"]
                    resource(["docker", "cp", name + ":/evidence/.", str(case_dir)], required=True)
                    for filename in ("stdout.txt", "stderr.txt", "syscalls.txt"):
                        assert (case_dir / filename).is_file()
                mounts = run("mounts", ["docker", "inspect", "--format", "{{json .Mounts}}", name], case_dir)
                observed["mounts"] = json.loads(mounts)
                result["cases"].append(observed)
                print(json.dumps({"completed": case["id"], "cases_done": len(result["cases"]), "total": len(cases)}), flush=True)
            finally:
                # Preserve raw tracee evidence even when a semantic assertion failed.
                resource(["docker", "cp", name + ":/evidence/.", str(case_dir)])
                resource(["docker", "rm", "-f", name], timeout=30)
                if created:
                    resource(["docker", "volume", "rm", *created])
        assert sha(a.binary.read_bytes()) == result["binary_sha256"]
        assert len(result["cases"]) == len(cases)
        result["status"] = "CUSTODY_CAPABILITY_CONFIRMED_NOT_CLI_QUALIFICATION" if a.capability_only else "REAL_INSTALLED_CLI_CASES_COMPLETE"
    except Exception as error:
        result["failure"] = {"class": type(error).__name__, "detail": str(error)}
    finally:
        result["evidence_hashes"] = {str(path.relative_to(out)): sha(path.read_bytes()) for path in sorted(out.rglob("*")) if path.is_file()}
        (out / "RESULT.json").write_text(json.dumps(result, indent=2) + "\n")
    return result["status"] == "CHANGES_REQUIRED"


if __name__ == "__main__":
    raise SystemExit(main())
