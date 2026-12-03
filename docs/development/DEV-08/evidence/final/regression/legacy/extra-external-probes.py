"""Auditor external synthetic probes; no candidate source change."""
import json, pathlib, shutil, subprocess, sys
p=pathlib.Path(sys.argv[1])
root=pathlib.Path(sys.argv[2])
binary=pathlib.Path(sys.argv[3])
material=pathlib.Path(sys.argv[4])
root.mkdir()
(root/"evidence").mkdir()
(root/"fixtures").mkdir()
for n in ("custody.py","custody_suite.py"):
    shutil.copyfile(p/"evidence"/n,root/"evidence"/n)
cp=root/"evidence/custody.py"
s=cp.read_text()
needle='    put(CONTEXT, wire(context), 0o600)\n'
assert s.count(needle)==1
# Test-only provisioning mutations of independently generated synthetic data.
extra='''    audit = case.get("audit")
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
'''
extra += '    # S5 additional controls: test-only copy of auditor\'s synthetic harness.\n    if audit == "auth_padding":\n        original=AUTH.read_bytes()\n        length=case["length"]\n        assert length>=len(original)\n        padded=original+b" "*(length-len(original))\n        assert json.loads(padded)==json.loads(original)\n        put(AUTH,padded)\n    elif audit == "auth_long_fraction":\n        put(AUTH,bytes.fromhex(value["r1_long_fraction_authorization_hex"]))\n    elif audit == "bad_large_signature":\n        document=json.loads(AUTH.read_bytes())\n        document["signature"]="A"*86\n        body=wire(document)\n        assert len(body)<case["length"]\n        put(AUTH,body+b" "*(case["length"]-len(body)))\n    elif audit == "revision_raw":\n        raw=wire(json.loads(REGISTRY.read_bytes()))\n        assert raw.count(b\'"version":17\')==1\n        raw=raw.replace(b\'"version":17\',b\'"version":\'+case["registry_token"].encode(),1)\n        put(REGISTRY,raw,0o600)\n        context["registry_sha256"]=sha(raw)\n        body=wire(context)\n        assert body.count(b\'"registry_version":17\')==1\n        body=body.replace(b\'"registry_version":17\',b\'"registry_version":\'+case["context_token"].encode(),1)\n        put(CONTEXT,body,0o600)\n    elif audit == "root_duplicate_decoded":\n        body=CONTEXT.read_bytes()\n        assert body.count(b\'"release_id":\')==1\n        escaped=b\'release_\'+bytes([92])+b\'u0069d\'\n        body=body.replace(b\'"release_id":\',b\'"release_id":"S5-dev05-release","\'+escaped+b\'":\',1)\n        put(CONTEXT,body,0o600)\n    elif audit == "migration_duplicate_decoded":\n        body=CONTEXT.read_bytes()\n        assert b\'"path":\' in body\n        escaped=b\'p\'+bytes([92])+b\'u0061th\'\n        body=body.replace(b\'"path":\',b\'"path":"migrations/1_synthetic.sql","\'+escaped+b\'":\',1)\n        put(CONTEXT,body,0o600)\n    elif audit == "root_unknown":\n        other=dict(context);other["unexpected"]=True\n        put(CONTEXT,wire(other),0o600)\n    elif audit == "migration_unknown":\n        other=dict(context);other["migrations"]=[dict(m,unexpected=True) for m in context["migrations"]]\n        put(CONTEXT,wire(other),0o600)\n    elif audit == "root_missing":\n        other=dict(context);other.pop("release_id")\n        put(CONTEXT,wire(other),0o600)\n    elif audit == "migration_missing":\n        other=dict(context);other["migrations"]=[{"path":m["path"]} for m in context["migrations"]]\n        put(CONTEXT,wire(other),0o600)\n    elif audit in ("key_stays_current","key_already_expired","key_at_provision_boundary","key_crosses_fractional_expiry"):\n        reg=json.loads(REGISTRY.read_bytes())\n        seconds={"key_stays_current":60,"key_already_expired":-1,"key_at_provision_boundary":0,"key_crosses_fractional_expiry":8}[audit]\n        expiry=stamp(now+timedelta(seconds=seconds))\n        if audit=="key_crosses_fractional_expiry":expiry=expiry[:-1]+".123456789012345678901Z"\n        reg["issuers"][0]["expires_at"]=expiry\n        put(REGISTRY,wire(reg),0o600)\n        context["registry_sha256"]=sha(REGISTRY.read_bytes())\n        put(CONTEXT,wire(context),0o600)\n'
s=s.replace(needle,needle+extra)
needle2='    result = subprocess.run(argv, capture_output=True, timeout=30)\n'
assert s.count(needle2)==1
s=s.replace(needle2,'''    if case.get("audit") in ("key_crosses_expiry","key_stays_current","key_crosses_fractional_expiry"):
        # Delay entry of first snapshot openat2 after verifier samples UTC.
        argv[1:1]=["-e","inject=openat2:delay_enter=12s:when=24"]
    audit_before=datetime.now(timezone.utc).isoformat()
'''+needle2+'''    audit_after=datetime.now(timezone.utc).isoformat()
    print_audit_clock={"before":audit_before,"after":audit_after}
''')
needle3='return {"id": case["id"], "argv": [str(BINARY), *args], "actual_exit": result.returncode, "expected_exit": case["exit"],'
assert s.count(needle3)==1
s=s.replace(needle3,'return {"audit_clock":print_audit_clock,"id": case["id"], "argv": [str(BINARY), *args], "actual_exit": result.returncode, "expected_exit": case["exit"],')
# Do not enforce the engineer's expected exit on independent probes; record actual.
needle4='    assert result.returncode == case["exit"], (result.returncode, case["exit"])\n'
assert s.count(needle4)==1
s=s.replace(needle4,'')
s=s.replace('return {"uid": os.getuid(), "context": context,', 'return {"r1_context_wire_hex":CONTEXT.read_bytes().hex(),"r1_registry_wire_hex":REGISTRY.read_bytes().hex(),"r1_authorization_sha256":sha(AUTH.read_bytes()),"uid": os.getuid(), "context": context,')
cp.write_text(s)
sp=root/"evidence/custody_suite.py"
s=sp.read_text()
s=s.replace('                    assert observed["actual_exit"] == case["exit"]\n','')
s=s.replace('                    if case["exit"] == 0:\n','                    if observed["actual_exit"] == 0:\n')
sp.write_text(s)
cases=[]

(root/"fixtures/cli_cases.json").write_bytes(pathlib.Path('/tmp/dev08-private-full-fqo5h8ea/regression-working/legacy/program/fixtures/extra_cases.json').read_bytes())
cases=json.loads((root/"fixtures/cli_cases.json").read_bytes())
out=root/"out"
subprocess.run([sys.executable,str(sp),"--binary",str(binary),"--material",str(material),"--output",str(out),"--image","genezis-dev05-s5-tools:bookworm"],check=True)
q=json.loads((out/"RESULT.json").read_bytes())
assert q["status"]=="REAL_INSTALLED_CLI_CASES_COMPLETE"
for row in q["cases"]:
    case=out/"cases"/row["id"]
    setup=json.loads((case/"provision.stdout.txt").read_bytes())
    context=setup["context"]
    print("AUDIT_PROBE",json.dumps({"id":row["id"],"expected":row["expected_exit"],"actual":row["actual_exit"],"clock":row["audit_clock"],"provisioned_utc":setup["utc_clock"],"registry_sha":context["registry_sha256"],"version":context["registry_version"],"stdout":(case/"stdout.txt").read_text(),"stderr":(case/"stderr.txt").read_text(),"trace_hash":row["trace_sha256"]},sort_keys=True),flush=True)
    if row["id"]=="key_crosses_expiry":
        trace=(case/"syscalls.txt").read_text()
        print("AUDIT_EXPIRY_TRACE", "\n".join(l for l in trace.splitlines() if "openat2(" in l)[:20000],flush=True)
assert len(q["cases"])==len(cases)
print("AUDIT_EXTRA_DONE",json.dumps({"cases":len(cases),"mismatches":[r["id"] for r in q["cases"] if r["actual_exit"]!=r["expected_exit"]]}),flush=True)
