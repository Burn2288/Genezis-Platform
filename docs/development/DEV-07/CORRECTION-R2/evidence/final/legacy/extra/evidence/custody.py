"""Runs only inside isolated test containers. Never imported by production CLI."""
import argparse
import hashlib
import json
import os
from datetime import datetime, timedelta, timezone
from pathlib import Path
import re
import stat
import subprocess

ROOT = Path("/opt/genezis/release")
CONTEXT = Path("/etc/genezis/release-verifier/context.json")
REGISTRY = Path("/etc/genezis/release-trust/registry.json")
BINARY = Path("/opt/genezis/trusted/genezis-core")
AUTH = Path("/inputs/authorization.json")


def wire(value):
    # All mutated objects here have ASCII keys and small exact integers, no floats.
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def put(path, data, mode=0o644):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    os.chown(path, 0, 0)
    path.chmod(mode)


def stamp(t):
    return t.strftime("%Y-%m-%dT%H:%M:%SZ")


def provision(material, case, binary):
    assert os.getuid() == os.geteuid() == 0
    value = material["variants"][case.get("variant", "initial")]
    for p in [ROOT, CONTEXT.parent, REGISTRY.parent, BINARY.parent, AUTH.parent]:
        p.mkdir(parents=True, exist_ok=True)
        os.chown(p, 0, 0)
        p.chmod(0o755)
    Path("/evidence").mkdir(exist_ok=True)
    Path("/evidence").chmod(0o777)
    for name, body in value["files"].items():
        assert not name.startswith("/") and all(c not in ("", ".", "..") for c in name.split("/"))
        put(ROOT / name, bytes.fromhex(body), 0o755 if name == "bin/genezis-core" else 0o644)
    put(REGISTRY, bytes.fromhex(value["registry_hex"]), 0o600)
    put(AUTH, bytes.fromhex(value["authorization_hex"]))
    put(BINARY, Path(binary).read_bytes(), 0o755)
    context = dict(value["context_template"])
    meta = ROOT.stat()
    context.update(release_root_dev=meta.st_dev, release_root_ino=meta.st_ino)
    now = datetime.now(timezone.utc).replace(microsecond=0)
    context.update(authoritative_utc=stamp(now), authoritative_until_utc=stamp(now + timedelta(seconds=30)))
    mutation = case.get("mutation", "none")
    if mutation == "root_identity":
        context["release_root_ino"] += 1
    elif mutation == "root_substitute":
        other = ROOT.parent / "other"
        other.mkdir()
        context["release_root"] = str(other)
    elif mutation == "manifest":
        put(ROOT / "release.json", b"{}")
    elif mutation == "registry_inside":
        inside = ROOT / "registry.json"
        put(inside, REGISTRY.read_bytes(), 0o600)
        context["registry_path"] = str(inside)
    elif mutation == "registry_owner":
        os.chown(REGISTRY, 10001, 10001)
    elif mutation.startswith("registry_mode_"):
        REGISTRY.chmod(int(mutation.removeprefix("registry_mode_"), 8))
    elif mutation == "registry_fifo":
        REGISTRY.unlink()
        os.mkfifo(REGISTRY, 0o600)
    elif mutation == "registry_directory":
        REGISTRY.unlink()
        REGISTRY.mkdir(mode=0o600)
    elif mutation == "registry_symlink":
        target = REGISTRY.with_name("real.json")
        REGISTRY.rename(target)
        REGISTRY.symlink_to(target.name)
    elif mutation == "registry_changed_pin":
        put(REGISTRY, REGISTRY.read_bytes() + b"\n", 0o600)
    elif mutation in ("registry_old", "registry_revoked", "key_expired"):
        reg = json.loads(REGISTRY.read_bytes())
        if mutation == "registry_old":
            reg["version"] -= 1
        elif mutation == "registry_revoked":
            reg["issuers"][0]["revoked"] = True
        else:
            reg["issuers"][0]["expires_at"] = stamp(now - timedelta(seconds=60))
        put(REGISTRY, wire(reg), 0o600)
        context["registry_sha256"] = sha(REGISTRY.read_bytes())
    elif mutation == "context_version":
        context["registry_version"] += 1
    elif mutation in ("auth_expired", "auth_future"):
        key = "expired_authorization_hex" if mutation == "auth_expired" else "future_authorization_hex"
        put(AUTH, bytes.fromhex(value[key]))
    elif mutation == "auth_signature":
        auth = json.loads(AUTH.read_bytes())
        auth["signature"] = "A" * 86
        put(AUTH, wire(auth))
    elif mutation == "rogue_authorization":
        put(AUTH, bytes.fromhex(value["rogue_authorization_hex"]))
        put(ROOT / "rogue-registry.json", bytes.fromhex(value["rogue_registry_hex"]), 0o600)
    elif mutation == "auth_symlink":
        target = AUTH.with_name("real.json")
        AUTH.rename(target)
        AUTH.symlink_to(target.name)
    elif mutation == "auth_large":
        put(AUTH, b" " * (2 * 1024 * 1024))
    elif mutation == "time_missing":
        context.pop("authoritative_utc")
    elif mutation == "time_stale":
        context.update(authoritative_utc=stamp(now - timedelta(minutes=2)), authoritative_until_utc=stamp(now - timedelta(minutes=1)))
    elif mutation == "time_future":
        context.update(authoritative_utc=stamp(now + timedelta(minutes=1)), authoritative_until_utc=stamp(now + timedelta(minutes=2)))
    elif mutation in ("context_deployment_id", "context_channel", "context_release_id", "context_source_commit", "context_source_tree"):
        field = mutation.removeprefix("context_")
        context[field] = "f" * 40 if field.startswith("source_") else "S5-wrong-independent-value"
    elif mutation.startswith("payload:"):
        put(ROOT / mutation.split(":", 1)[1], b"SYNTHETIC TAMPER\n")
    elif mutation == "migration_false":
        context["migrations"][0]["transactional"] = False
    elif mutation == "migration_missing":
        context["migrations"] = []
    elif mutation == "migration_from":
        context["from_schema"] = 2
    elif mutation == "recomputed_hashes":
        put(ROOT / "bin/genezis-core", b"SYNTHETIC CHANGED PAYLOAD\n", 0o755)
        manifest = json.loads((ROOT / "release.json").read_bytes())
        for entry in manifest["files"]:
            body = (ROOT / entry["path"]).read_bytes()
            entry.update(bytes=len(body), sha256=sha(body))
        put(ROOT / "release.json", wire(manifest))
    elif mutation.startswith("directory:"):
        (ROOT / mutation.split(":", 1)[1]).mkdir(parents=True)
    elif mutation in ("none", "unprivileged"):
        pass
    elif mutation not in ("context_missing", "context_symlink", "context_mode", "context_owner", "context_parent_mode", "context_parent_owner", "registry_parent_mode", "registry_parent_owner"):
        raise AssertionError("Unknown mutation: " + mutation)
    put(CONTEXT, wire(context), 0o600)
    audit = case.get("audit")
    if audit in ("auth_65536","auth_65537","auth_131072"):
        length = int(audit.split("_")[1])
        original = AUTH.read_bytes()
        assert len(original) < length
        padded = original + b" " * (length-len(original))
        assert json.loads(padded)==json.loads(original)
        put(AUTH,padded)
    elif audit in ("registry_max","registry_over"):
        version = 18446744073709551615 + (audit=="registry_over")
        reg = json.loads(REGISTRY.read_bytes())
        reg["version"]=version
        put(REGISTRY,wire(reg),0o600)
        context["registry_version"]=version
        context["registry_sha256"]=sha(REGISTRY.read_bytes())
        put(CONTEXT,wire(context),0o600)
    elif audit == "root_array":
        keys = ["release_root","release_root_dev","release_root_ino","registry_path","registry_sha256","registry_version","deployment_id","release_id","channel","source_commit","source_tree","from_schema","migrations","authoritative_utc","authoritative_until_utc"]
        put(CONTEXT,wire([context[k] for k in keys]),0o600)
    elif audit == "migration_array":
        other=dict(context)
        other["migrations"]=[[m["path"],m["transactional"]] for m in context["migrations"]]
        put(CONTEXT,wire(other),0o600)
    elif audit == "key_crosses_expiry":
        reg=json.loads(REGISTRY.read_bytes())
        reg["issuers"][0]["expires_at"]=stamp(now+timedelta(seconds=8))
        put(REGISTRY,wire(reg),0o600)
        context["registry_sha256"]=sha(REGISTRY.read_bytes())
        put(CONTEXT,wire(context),0o600)
    # S5 additional controls: test-only copy of auditor's synthetic harness.
    if audit == "auth_padding":
        original=AUTH.read_bytes()
        length=case["length"]
        assert length>=len(original)
        padded=original+b" "*(length-len(original))
        assert json.loads(padded)==json.loads(original)
        put(AUTH,padded)
    elif audit == "auth_long_fraction":
        put(AUTH,bytes.fromhex(value["r1_long_fraction_authorization_hex"]))
    elif audit == "bad_large_signature":
        document=json.loads(AUTH.read_bytes())
        document["signature"]="A"*86
        body=wire(document)
        assert len(body)<case["length"]
        put(AUTH,body+b" "*(case["length"]-len(body)))
    elif audit == "revision_raw":
        raw=wire(json.loads(REGISTRY.read_bytes()))
        assert raw.count(b'"version":17')==1
        raw=raw.replace(b'"version":17',b'"version":'+case["registry_token"].encode(),1)
        put(REGISTRY,raw,0o600)
        context["registry_sha256"]=sha(raw)
        body=wire(context)
        assert body.count(b'"registry_version":17')==1
        body=body.replace(b'"registry_version":17',b'"registry_version":'+case["context_token"].encode(),1)
        put(CONTEXT,body,0o600)
    elif audit == "root_duplicate_decoded":
        body=CONTEXT.read_bytes()
        assert body.count(b'"release_id":')==1
        escaped=b'release_'+bytes([92])+b'u0069d'
        body=body.replace(b'"release_id":',b'"release_id":"S5-dev05-release","'+escaped+b'":',1)
        put(CONTEXT,body,0o600)
    elif audit == "migration_duplicate_decoded":
        body=CONTEXT.read_bytes()
        assert b'"path":' in body
        escaped=b'p'+bytes([92])+b'u0061th'
        body=body.replace(b'"path":',b'"path":"migrations/1_synthetic.sql","'+escaped+b'":',1)
        put(CONTEXT,body,0o600)
    elif audit == "root_unknown":
        other=dict(context);other["unexpected"]=True
        put(CONTEXT,wire(other),0o600)
    elif audit == "migration_unknown":
        other=dict(context);other["migrations"]=[dict(m,unexpected=True) for m in context["migrations"]]
        put(CONTEXT,wire(other),0o600)
    elif audit == "root_missing":
        other=dict(context);other.pop("release_id")
        put(CONTEXT,wire(other),0o600)
    elif audit == "migration_missing":
        other=dict(context);other["migrations"]=[{"path":m["path"]} for m in context["migrations"]]
        put(CONTEXT,wire(other),0o600)
    elif audit in ("key_stays_current","key_already_expired","key_at_provision_boundary","key_crosses_fractional_expiry"):
        reg=json.loads(REGISTRY.read_bytes())
        seconds={"key_stays_current":60,"key_already_expired":-1,"key_at_provision_boundary":0,"key_crosses_fractional_expiry":8}[audit]
        expiry=stamp(now+timedelta(seconds=seconds))
        if audit=="key_crosses_fractional_expiry":expiry=expiry[:-1]+".123456789012345678901Z"
        reg["issuers"][0]["expires_at"]=expiry
        put(REGISTRY,wire(reg),0o600)
        context["registry_sha256"]=sha(REGISTRY.read_bytes())
        put(CONTEXT,wire(context),0o600)
    if mutation == "context_missing":
        CONTEXT.unlink()
    elif mutation == "context_symlink":
        target = CONTEXT.with_name("real.json")
        CONTEXT.rename(target)
        CONTEXT.symlink_to(target.name)
    elif mutation == "context_mode":
        CONTEXT.chmod(0o640)
    elif mutation == "context_owner":
        os.chown(CONTEXT, 10001, 10001)
    elif mutation in ("context_parent_mode", "registry_parent_mode"):
        (CONTEXT.parent if mutation.startswith("context_") else REGISTRY.parent).chmod(0o777)
    elif mutation in ("context_parent_owner", "registry_parent_owner"):
        os.chown(CONTEXT.parent if mutation.startswith("context_") else REGISTRY.parent, 10001, 10001)
    records = {}
    for path in sorted([p for directory in (ROOT, CONTEXT.parent, REGISTRY.parent, BINARY.parent, AUTH.parent) for p in directory.rglob("*")]):
        st = path.lstat()
        records[str(path)] = {"uid": st.st_uid, "gid": st.st_gid, "mode": oct(st.st_mode), "dev": st.st_dev, "ino": st.st_ino,
            "sha256": sha(path.read_bytes()) if path.is_file() and not path.is_symlink() else None}
    return {"r1_context_wire_hex":CONTEXT.read_bytes().hex(),"r1_registry_wire_hex":REGISTRY.read_bytes().hex(),"r1_authorization_sha256":sha(AUTH.read_bytes()),"uid": os.getuid(), "context": context, "provisioned_entries": records, "utc_clock": stamp(now)}


def execute(case):
    out = Path("/evidence")
    path = out / "syscalls.txt"
    args = case.get("argv", ["artifact", "verify", "--manifest", "release.json", "--authorization", str(AUTH), "--release-trust", str(REGISTRY)])
    # The trusted installation binary is the sole tracee. No candidate execution.
    argv = ["strace", "-f", "-qq", "-s", "256", "-o", str(path), "-e", "trace=process,network,file", str(BINARY), *args]
    if case.get("audit") in ("key_crosses_expiry","key_stays_current","key_crosses_fractional_expiry"):
        # Delay entry of first snapshot openat2 after verifier samples UTC.
        argv[1:1]=["-e","inject=openat2:delay_enter=12s:when=24"]
    audit_before=datetime.now(timezone.utc).isoformat()
    result = subprocess.run(argv, capture_output=True, timeout=30)
    audit_after=datetime.now(timezone.utc).isoformat()
    print_audit_clock={"before":audit_before,"after":audit_after}
    (out / "stdout.txt").write_bytes(result.stdout)
    (out / "stderr.txt").write_bytes(result.stderr)
    trace = path.read_text(errors="replace")
    calls = re.findall(r"^(?:\d+\s+)?(execveat|execve|socket|socketpair|connect|bind|listen|accept4?|sendto|sendmsg|recvfrom|recvmsg)\(.*$", trace, re.M)
    executions = [line for line in trace.splitlines() if re.search(r"\bexecve(?:at)?\(", line)]
    assert len(executions) == 1 and 'execve("' + str(BINARY) + '"' in executions[0], executions
    assert calls == ["execve"], calls
    assert not Path("/tmp/dev05-payload-executed").exists()
    # stdout/stderr must never echo inputs, signatures, registry or sensitive argv.
    for sensitive in [str(AUTH).encode(), str(REGISTRY).encode(), str(CONTEXT).encode(), str(ROOT).encode(), b"S5-dev05-public-test-key", b"BEGIN PRIVATE", b"SYNTHETIC TAMPER"]:
        assert sensitive not in result.stdout + result.stderr
    original = json.loads(Path("/tools/material.json").read_bytes())["variants"][case.get("variant", "initial")]
    auth = json.loads(bytes.fromhex(original["authorization_hex"]))
    reg = json.loads(bytes.fromhex(original["registry_hex"]))
    for sensitive in [auth["signature"].encode(), reg["issuers"][0]["public_key"].encode()]:
        assert sensitive not in result.stdout + result.stderr
    st = REGISTRY.lstat()
    readonly = None
    if stat.S_ISREG(st.st_mode):
        fd = os.open(REGISTRY, os.O_PATH | os.O_NOFOLLOW | os.O_CLOEXEC)
        try:
            readonly = bool(os.fstatvfs(fd).f_flag & os.ST_RDONLY)
        finally:
            os.close(fd)
    return {"audit_clock":print_audit_clock,"id": case["id"], "argv": [str(BINARY), *args], "actual_exit": result.returncode, "expected_exit": case["exit"],
        "uid": os.getuid(), "euid": os.geteuid(), "registry_uid": st.st_uid, "registry_mode": oct(st.st_mode),
        "registry_readonly_fd_mount": readonly,
        "observed_exec_calls": len(executions), "observed_network_syscalls": 0, "payload_marker_absent": True,
        "trace_sha256": sha(path.read_bytes()), "stdout_sha256": sha(result.stdout), "stderr_sha256": sha(result.stderr)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("mode", choices=["provision", "execute", "capability"])
    p.add_argument("--material", default="/tools/material.json")
    p.add_argument("--case", default="/tools/case.json")
    p.add_argument("--binary", default="/tools/genezis-core")
    a = p.parse_args()
    if a.mode == "capability":
        meta = REGISTRY.stat()
        with REGISTRY.open("rb") as stream:
            readonly = bool(os.fstatvfs(stream.fileno()).f_flag & os.ST_RDONLY)
            data = stream.read()
        assert os.getuid() == 0 and meta.st_uid == 0 and (meta.st_mode & 0o7777) == 0o600 and readonly
        context = json.loads(CONTEXT.read_bytes())
        root_stat = ROOT.stat()
        assert (root_stat.st_dev, root_stat.st_ino) == (context["release_root_dev"], context["release_root_ino"])
        context_stat = CONTEXT.lstat()
        assert stat.S_ISREG(context_stat.st_mode) and context_stat.st_uid == 0 and context_stat.st_mode & 0o7777 == 0o600
        for directory in set(CONTEXT.parents) | set(REGISTRY.parents):
            entry = directory.lstat()
            assert stat.S_ISDIR(entry.st_mode) and entry.st_uid == 0 and not entry.st_mode & 0o022
        trace = Path("/evidence/trace-capability.txt")
        observed = subprocess.run(["strace", "-f", "-qq", "-o", str(trace), "-e", "trace=process,network,file", "/usr/bin/true"], capture_output=True, timeout=10)
        assert observed.returncode == 0 and not observed.stdout and not observed.stderr
        assert 'execve("/usr/bin/true"' in trace.read_text()
        print(json.dumps({"uid": 0, "registry_uid": 0, "registry_mode": "0600", "registry_readonly_fd_mount": readonly,
            "registry_sha256": sha(data), "context_uid": 0, "context_mode": "0600", "root_identity_matches": True,
            "custody_chains_uid0_immutable_no_symlink": True, "strace_harmless_command_exit": 0,
            "trace_capability_sha256": sha(trace.read_bytes()), "verifier_executed": False, "scope": "Custody and observation capability only"}))
    elif a.mode == "provision":
        print(json.dumps(provision(json.loads(Path(a.material).read_bytes()), json.loads(Path(a.case).read_bytes()), a.binary), sort_keys=True))
    else:
        print(json.dumps(execute(json.loads(Path(a.case).read_bytes())), sort_keys=True))
