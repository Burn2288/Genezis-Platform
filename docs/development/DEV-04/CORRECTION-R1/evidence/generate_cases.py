"""Reuse exact independently signed P01 bytes; no new signing or product oracle."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]
OLD = ROOT / "docs/development/DEV-03/fixtures"
OUT = Path(__file__).resolve().parent.parent / "fixtures"


def sha(data):
    return hashlib.sha256(data).hexdigest()


cases_bytes = (OLD / "cases.json").read_bytes()
variant = json.loads(cases_bytes)[0]["variants"][0]
assert variant["id"] == "P01_initial" and variant["release_accept"]
inputs = {"docs/development/DEV-03/fixtures/cases.json": sha(cases_bytes)}


def get(relative):
    data = (OLD / relative).read_bytes()
    inputs["docs/development/DEV-03/fixtures/" + relative] = sha(data)
    return data


entries = []
for e in variant["entries"]:
    assert e["kind"] == "File"
    body = get("blobs/" + e["blob"] + ".bytes")
    assert sha(body) == e["blob"]
    entries.append({"path": e["path"], "bytes_hex": body.hex(),
                    "migration_transactional": e["migration_transactional"]})
base = {"entries": entries, "authorization": get("blobs/" + variant["authorization_blob"] + ".bytes").decode(),
        "registry": get("registry.json").decode(), "now": get("time.txt").decode(),
        "expected": variant["expected"]}
rows = [{**base, "id": "P01_UNCHANGED", "directories": [], "expected_snapshot": True, "expected_combined": True}]
reserved = [".env", "node_modules", "fixtures", "credentials"]
near = [".env.example", "node_modules-guide", "fixtures-guide", "credentials-policy",
        ".ENV", "Node_Modules", "Fixtures", "Credentials", "．env", "nοde_modules", "fixturеs", "credеntials"]
for accept, names, prefix in [(False, reserved, "N"), (True, near, "P")]:
    for number, name in enumerate(names):
        for layout, path in [("root", name), ("nested", "web/" + name), ("deep", "web/ordinary/" + name + "/empty/leaf")]:
            rows.append({**base, "id": f"{prefix}_{number:02}_{layout}", "directories": [path],
                         "expected_snapshot": accept, "expected_combined": accept})
assert len(rows) == 49 and sum(not c["expected_snapshot"] for c in rows) == 12
OUT.mkdir(parents=True, exist_ok=True)
raw = b"".join((json.dumps(c, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n").encode() for c in rows)
(OUT / "cases.jsonl").write_bytes(raw)
provenance = {"origin": "Unchanged independent signed DEV03 P01_initial; directories carry no file bytes or new signature",
              "source_sha": "b59637172fe87cd5d60de4ed0901c64b9a19a09f",
              "inputs": inputs, "generator_sha256": sha(Path(__file__).read_bytes()),
              "cases_sha256": sha(raw), "cases": 49, "reserved_directory_negatives": 12,
              "unchanged_and_near_name_positives": 37,
              "literal_components": reserved, "near_names": near}
(OUT / "provenance.json").write_text(json.dumps(provenance, ensure_ascii=False, indent=2) + "\n")
print(json.dumps({"cases": 49, "sha256": sha(raw)}))
