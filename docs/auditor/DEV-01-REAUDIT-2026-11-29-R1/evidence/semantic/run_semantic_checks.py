"""Independent bounded R1 checks; no product edits or new Cargo members.

Uses Python Decimal for mathematical acceptance/value checks and Node URL for
browser origin comparison. Extremely large exponent equality has an explicitly
constructed decimal carry expectation; it is not converted to float or expanded.
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import time
from collections import Counter
from decimal import Decimal, localcontext
from pathlib import Path

FIELDS = ["config_version", "op_session_hash_key_version", "session_credential_hash_key_version"]
NUMBER = re.compile(r"-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?\Z", re.ASCII)
SHA = lambda b: hashlib.sha256(b).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for k in ["source", "target", "toolchain", "output"]:
        p.add_argument("--" + k, type=Path, required=True)
    a = p.parse_args()
    out = a.output.resolve()
    assert not out.exists(), "Use a fresh output directory"
    out.mkdir(parents=True)
    source, target, tc = a.source.resolve(), a.target.resolve(), a.toolchain.resolve()
    fixture = json.loads((source / "crates/runtime/src/config/fixtures/synthetic.json").read_text())
    cases = []

    def encoded(v):
        return json.dumps(v, ensure_ascii=True, separators=(",", ":"))

    def add(cid, group, document, accept, values=None, code=None, exact=None, bounded=None):
        cases.append(dict(id=cid, group=group, input=document, expected_accept=accept,
                          expected_values=values, expected_code=code,
                          expected_exact=exact, expected_bounded=bounded))

    def numeric_doc(field, token):
        v = dict(fixture)
        v[field] = "AUDIT_RAW_NUMBER_TOKEN"
        text = encoded(v)
        assert text.count('"AUDIT_RAW_NUMBER_TOKEN"') == 1
        return text.replace('"AUDIT_RAW_NUMBER_TOKEN"', token)

    numeric_tokens = [
        "1", "18446744073709551615", "18446744073709551616",
        "18446744073709551617", "184467440737095516160.0e-1",
        "1.8446744073709551616e19", "9007199254740993.0",
        "0.000001e6", "1e400", "1000.00e-3", "1200e-2",
        "0", "-0", "-1", "1.00000000000000000000000001",
        "18446744073709551616.0000000000001", "0.99999999999999999999",
        "1e-400", "1" + "0" * 400 + "e-400",
        "0." + "0" * 399 + "1e400",
    ]
    with localcontext() as ctx:
        ctx.prec = 2000
        for field in FIELDS:
            for i, token in enumerate(numeric_tokens):
                assert NUMBER.fullmatch(token)
                value = Decimal(token)
                valid = value > 0 and value == value.to_integral_value()
                values = ["1", "1", "1"]
                values[FIELDS.index(field)] = token
                add(f"decimal_{field}_{i:02}", "R1-01 Decimal oracle", numeric_doc(field, token),
                    valid, values if valid else None)

    for field in FIELDS:
        for i, token in enumerate(['"1"', 'true', 'null',
                                   '{"$serde_json::private::Number":"1e400"}',
                                   '{"$serde_json::private::RawValue":"1e400"}',
                                   "01", "1.", "+1", "1e+-1", "1e--1", "1-2"]):
            add(f"invalid_{field}_{i:02}", "R1-01 syntax/type isolation",
                numeric_doc(field, token), False)

    # Prove that input token order cannot exchange the three typed versions.
    v = dict(reversed(list(fixture.items())))
    vals = ["9007199254740993", "18446744073709551617", "123456789012345678901"]
    for field, value in zip(FIELDS, vals):
        v[field] = int(value)
    v["deployment_id"] = 'synthetic \\" 1e400 and 18446744073709551616'
    add("mixed_versions_and_escaped_string", "R1-01 token ordering", encoded(v), True, vals)

    # Near-budget raw exponent through the actual loader, not just its type.
    for field in FIELDS:
        exp = "9" * 60000
        text = numeric_doc(field, "10e" + exp)
        assert len(text.encode()) < 65536
        expected = ["1e0", "1e0", "1e0"]
        expected[FIELDS.index(field)] = "1e1" + "0" * 60000
        add("huge_exponent_" + field, "R1-01 compact exponent", text, True, exact=expected)
    text = numeric_doc("config_version", "1e" + "9" * 60000)
    exact = ["1e" + "9" * 60000, "1e0", "1e0"]
    at_limit = text + " " * (65536 - len(text.encode()))
    add("number_document_65536_bytes", "input byte limit", at_limit, True, exact=exact)
    add("number_document_65537_bytes", "input byte limit", at_limit + " ", False, code="TooLarge")

    for field, low, high in [("queue_per_tenant", 1, 100000), ("worker_concurrency", 1, 16),
                             ("ingress_max_bytes", 1024, 65536), ("max_attempts", 1, 10)]:
        for suffix, token, accept in [("min", str(low) + ".0", True),
                                      ("max", str(high) + "0e-1", True),
                                      ("below", str(low - 1), False),
                                      ("above", str(high + 1), False)]:
            bounded = [1000, 4, 65536, 5]
            bounded[["queue_per_tenant", "worker_concurrency", "ingress_max_bytes", "max_attempts"].index(field)] = int(Decimal(token))
            add(field + "_" + suffix, "finite bounds regression", numeric_doc(field, token), accept,
                ["1"] * 3 if accept else None, bounded=bounded if accept else None)

    pilot = dict(fixture)
    pilot.update(environment="pilot", public_origin="https://127.0.0.1",
                 allowed_browser_origins=["https://127.0.0.1"],
                 provider_id="synthetic-audit", operator_id="synthetic-audit",
                 tls_certificate_ref="file:///synthetic_tls?version=1",
                 tls_key_ref="file:///synthetic_tls?version=1")
    pairs = [("https://127.0.0.1", s) for s in [
        "https://127.0.0.1", "https://127.1", "https://2130706433", "https://0x7f000001",
        "https://0177.0.0.1", "https://0x7f.1", "https://0X7F000001", "https://127.0.1",
        "https://127.000.000.001", "https://127.1.", "https://127.1:443",
        "https://127.1:444", "https://127.0.0.2", "https://other.example.invalid"]]
    pairs += [("https://%31%32%37.0.0.1", "https://127.1"),
              ("https://Tenant.example.invalid:0443", "https://TENANT.example.invalid:443"),
              ("https://%74enant.example.invalid", "https://tenant.example.invalid"),
              ("https://[0:0:0:0:0:0:0:1]", "https://127.0.0.1")]
    node_script = "const fs=require('fs');const p=JSON.parse(fs.readFileSync(0,'utf8'));console.log(JSON.stringify(p.map(([a,b])=>({a:new URL(a).origin,b:new URL(b).origin,equal:new URL(a).origin===new URL(b).origin}))));"
    oracle = subprocess.run(["node", "-e", node_script], input=json.dumps(pairs), text=True,
                            capture_output=True, check=True)
    origins = json.loads(oracle.stdout)
    (out / "origin_oracle.json").write_text(json.dumps(dict(pairs=pairs, results=origins,
        node_version=subprocess.check_output(["node", "--version"], text=True).strip(),
        source=node_script), indent=2) + "\n")
    for i, ((public, op), expected) in enumerate(zip(pairs, origins)):
        v = dict(pilot, public_origin=public, op_public_origin=op, allowed_browser_origins=[public])
        add(f"browser_origin_{i:02}", "R1-02 Node URL oracle", encoded(v), not expected["equal"],
            ["1"] * 3 if not expected["equal"] else None,
            code="StaticConstraint" if expected["equal"] else None)

    for field in ["public_origin", "op_public_origin", "allowed_browser_origins"]:
        for i, raw in enumerate(["https://host.example.invalid/", "https://host.example.invalid/..",
                                 "https://host.example.invalid?", "https://host.example.invalid#",
                                 "https://user@host.example.invalid", "https://host.example.invalid\\x",
                                 "https://host.example.invalid\n", "https://host.example.invalid:65536"]):
            v = dict(pilot)
            v[field] = [raw] if field == "allowed_browser_origins" else raw
            add(f"raw_origin_{field}_{i}", "R1-02 raw constraints", encoded(v), False)
    for i, raw in enumerate(["https://[::1]", "https://other.example.invalid:0443",
                             "https://other.example.invalid:0", "https://%6fp.example.invalid",
                             "http://other.example.invalid", "HTTPS://other.example.invalid"]):
        add(f"op_pattern_{i}", "R1-02 OP pattern", encoded(dict(pilot, op_public_origin=raw)), False)
    add("allowed_public_ipv6", "R1-02 IPv6 regression",
        encoded(dict(pilot, public_origin="https://[::1]:443", allowed_browser_origins=["https://[::1]"])),
        True, ["1"] * 3)
    for field in ["public_origin", "allowed_browser_origins"]:
        v = dict(pilot)
        v[field] = ["http://example.invalid"] if field == "allowed_browser_origins" else "http://example.invalid"
        add("pilot_https_" + field, "R1-02 HTTPS regression", encoded(v), False)

    raw = encoded(fixture)
    for cid, document, code in [
        ("decoded_duplicate", raw[:-1] + ',"config_\\u0076ersion":1}', "DuplicateKey"),
        ("nested_duplicate", '{"extra":{"n":1e400,"n":2}}', "DuplicateKey"),
        ("trailing_document", raw + " {}", "InvalidJson"),
        ("unknown_secret_key", raw[:-1] + ',"PRIVATE_SENTINEL":"secret"}', "UnknownField"),
    ]:
        add(cid, "parser boundary regression", document, False, code=code)

    (out / "cases.json").write_text(json.dumps(cases, indent=2) + "\n")
    env = os.environ.copy()
    env.update(CARGO_HOME=str(tc / "cargo"), RUSTUP_HOME=str(tc / "rustup"))
    libs = list((target / "release/deps").glob("libgenezis_runtime-*.rlib"))
    assert len(libs) == 1
    harness = Path(__file__).with_name("probe.rs").resolve()
    command = [str(tc / "cargo/bin/rustc"), "+1.85.0", "--edition=2024", str(harness),
               "--extern", "genezis_runtime=" + str(libs[0]), "-L",
               "dependency=" + str(target / "release/deps"), "-o", str(out / "probe")]
    compiled = subprocess.run(command, env=env, capture_output=True)
    (out / "compile.stdout.txt").write_bytes(compiled.stdout)
    (out / "compile.stderr.txt").write_bytes(compiled.stderr)
    assert compiled.returncode == 0, compiled.stderr.decode()
    started = time.monotonic()
    ran = subprocess.run([str(out / "probe")], input=("\n".join(c["input"] for c in cases) + "\n").encode(),
                         capture_output=True, timeout=60)
    elapsed = time.monotonic() - started
    (out / "probe.stdout.txt").write_bytes(ran.stdout)
    (out / "probe.stderr.txt").write_bytes(ran.stderr)
    lines = ran.stdout.decode().splitlines()
    assert ran.returncode == 0 and len(lines) == len(cases), (ran.returncode, len(lines), len(cases))
    results = []
    with localcontext() as ctx:
        ctx.prec = 2000
        for case, line in zip(cases, lines):
            fields = line.split("\t")
            ok = (fields[0] == "ACCEPT") == case["expected_accept"]
            if ok and case["expected_accept"]:
                assert len(fields) == 8
                if case["expected_values"] is not None:
                    ok = all(Decimal(got) == Decimal(want) for got, want in zip(fields[1:4], case["expected_values"]))
                if case["expected_exact"] is not None:
                    ok = ok and fields[1:4] == case["expected_exact"]
                if case["expected_bounded"] is not None:
                    ok = ok and list(map(int, fields[4:])) == case["expected_bounded"]
            if case["expected_code"] is not None:
                ok = ok and ("CONFIG_INVALID:" + case["expected_code"]) in line
            ok = ok and "PRIVATE_SENTINEL" not in line
            results.append(dict(id=case["id"], group=case["group"], input_bytes=len(case["input"].encode()),
                input_sha256=SHA(case["input"].encode()), expected_accept=case["expected_accept"],
                actual_decision=fields[0], actual_sha256=SHA(line.encode()),
                actual_preview=line if len(line) < 220 else line[:120] + " [full synthetic output in probe.stdout.txt]",
                matched=ok))
    report = dict(status="PASS" if all(r["matched"] for r in results) else "CHANGES_REQUIRED",
                  total=len(results), matched=sum(r["matched"] for r in results),
                  groups=dict(Counter(r["group"] for r in results)), seconds=round(elapsed, 4),
                  commands=dict(compile=command, execute=[str(out / "probe")]),
                  compile_exit=compiled.returncode, execute_exit=ran.returncode,
                  runtime_rlib_sha256=SHA(libs[0].read_bytes()), harness_sha256=SHA(harness.read_bytes()),
                  runner_sha256=SHA(Path(__file__).read_bytes()), cases=results,
                  limits="Synthetic local static loader; no new product source/member, no network resolution or listeners")
    (out / "RESULT.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({k:v for k,v in report.items() if k not in ["cases", "commands"]}, indent=2))
    for row in results:
        if not row["matched"]:
            print("MISMATCH", json.dumps(row))
    return int(report["status"] != "PASS")


if __name__ == "__main__":
    raise SystemExit(main())
