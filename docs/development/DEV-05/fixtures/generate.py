"""Independent synthetic Ed25519/JCS release material, never production keys.
Explicit --utc is a recorded test input; real-clock custody refresh is separate.
"""
import argparse
import base64
import hashlib
import importlib.metadata
import json
from datetime import datetime, timedelta, timezone
from pathlib import Path

import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat


def sha(b):
    return hashlib.sha256(b).hexdigest()


def b64(b):
    return base64.urlsafe_b64encode(b).rstrip(b"=").decode()


def stamp(t):
    return t.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--utc", required=True)
    a = p.parse_args()
    now = datetime.strptime(a.utc, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
    assert not a.output.exists(), "Fresh material output required"
    a.output.mkdir(parents=True)
    key = Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b"GENEZIS DEV05 S5 PUBLIC SYNTHETIC SEED NEVER PRODUCTION").digest())
    rogue_key = Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b"GENEZIS DEV05 S5 ROGUE PUBLIC SYNTHETIC SEED NEVER TRUST").digest())
    deployment = "S5-dev05-synthetic"
    channel = "preview"
    registry = {"version": 17, "issuers": [{"issuer_id": "S5-dev05-synthetic", "key_id": "S5-dev05-public-test-key", "algorithm": "Ed25519",
        "public_key": b64(key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)),
        "scopes": ["ReleaseSigner", "deployment-sha256:" + sha(deployment.encode()), "release-channel-sha256:" + sha(channel.encode())],
        "not_before": stamp(now - timedelta(days=1)), "expires_at": stamp(now + timedelta(days=1)), "revoked": False}]}

    def sign(document):
        body = rfc8785.dumps(document)
        signature = key.sign(body)
        key.public_key().verify(signature, body)
        return rfc8785.dumps({**document, "signature": b64(signature)})

    variants = {}
    for name, installed, target in [("initial", 0, 2), ("upgrade", 1, 3), ("noop", 2, 2)]:
        files = {
            "bin/genezis-core": b"#!/bin/sh\nprintf 'PAYLOAD_EXECUTED' > /tmp/dev05-payload-executed\nexit 97\n",
            "web/index.html": b"<!doctype html><title>S5 DEV05 SYNTHETIC</title>\n",
            "web/assets/main.js": b"// SYNTHETIC, NEVER EXECUTED\n", "web/assets/style.css": b"/* SYNTHETIC */\n",
            "web/vendor/telegram-web-app.js": b"// SYNTHETIC NOT TELEGRAM\n",
            "migrations/phase0.sql": b"-- SYNTHETIC: NEVER EXECUTE\nSELECT 'DEV05_PHASE0_MUST_NOT_EXECUTE';\n",
            "LICENSES/SYNTHETIC.txt": b"SYNTHETIC TEST ONLY\n", "sbom.json": b'{"synthetic":true}\n'}
        for i in range(1, target + 1):
            files[f"migrations/{i}_synthetic.sql"] = f"-- SYNTHETIC MIGRATION {i}, NEVER EXECUTE\nSELECT 'DEV05_SQL_MUST_NOT_EXECUTE';\n".encode()
        vendor = rfc8785.dumps({"source": "https://fixture.invalid/synthetic.js", "acquired_at": a.utc,
            "sha256": sha(files["web/vendor/telegram-web-app.js"]), "api_compatibility_version": "synthetic", "reviewer_id": "S5-synthetic"})
        assets = b"".join(path[4:].encode() + b"\0" + sha(body).encode() + b"\n" for path, body in sorted(files.items()) if path.startswith("web/assets/"))
        manifest = {"release_id": "S5-dev05-release", "source_commit": "40edefad9af396fe3069ccf20a531149f1bbb1f1", "source_tree": "9e329b69d7c1ddffd0ae328e0fb0e7633a3ba2bc",
            "backend_lock_sha256": sha(b"SYNTHETIC BACKEND LOCK"), "frontend_lock_sha256": sha(b"SYNTHETIC FRONTEND LOCK"),
            "assets_sha256": sha(assets), "schema_min": 1, "schema_max": max(3, target), "migration_target": target,
            "target": "x86_64-unknown-linux-gnu", "toolchain_revision": "BUILD-STACK-1", "built_at": a.utc,
            "files": [{"path": path, "sha256": sha(body), "bytes": len(body)} for path, body in sorted(files.items())],
            "vendor_lock_sha256": sha(vendor), "phase0_checksum": sha(files["migrations/phase0.sql"]), "op_auth_schema_version": 1, "recovery_schema_version": 1}
        manifest_bytes = rfc8785.dumps(manifest)
        migrations = [{"sequence": i, "path": f"migrations/{i}_synthetic.sql", "sha256": sha(files[f"migrations/{i}_synthetic.sql"]), "transactional": True} for i in range(installed + 1, target + 1)]
        plan = {"version": 1, "from_schema": installed, "migration_target": target, "migrations": migrations}
        auth = {"version": 1, "record_type": "ReleaseAuthorization", "authorization_id": "S5-dev05-" + name,
            "issuer_id": "S5-dev05-synthetic", "key_id": "S5-dev05-public-test-key", "trust_registry_version": 17,
            "deployment_id": deployment, "channel": channel, "release_id": manifest["release_id"], "source_commit": manifest["source_commit"], "source_tree": manifest["source_tree"],
            "release_manifest_sha256": sha(manifest_bytes), "migration_plan_sha256": sha(rfc8785.dumps(plan)),
            "phase0_checksum": manifest["phase0_checksum"], "migration_from": installed, "migration_target": target,
            "issued_at": stamp(now - timedelta(minutes=1)), "expires_at": stamp(now + timedelta(hours=1))}
        files.update({"vendor-lock.json": vendor, "release.json": manifest_bytes})
        context = {"release_root": "/opt/genezis/release", "release_root_dev": 0, "release_root_ino": 0,
            "registry_path": "/etc/genezis/release-trust/registry.json", "registry_sha256": sha(rfc8785.dumps(registry)), "registry_version": 17,
            "deployment_id": deployment, "release_id": manifest["release_id"], "channel": channel,
            "source_commit": manifest["source_commit"], "source_tree": manifest["source_tree"], "from_schema": installed,
            "migrations": [{"path": f"migrations/{i}_synthetic.sql", "transactional": True} for i in range(1, target + 1)],
            "authoritative_utc": a.utc, "authoritative_until_utc": stamp(now + timedelta(seconds=30))}
        variants[name] = {"files": {path: body.hex() for path, body in sorted(files.items())}, "authorization_hex": sign(auth).hex(),
            "registry_hex": rfc8785.dumps(registry).hex(), "context_template": context, "plan_hex": rfc8785.dumps(plan).hex(),
            "expired_authorization_hex": sign({**auth, "issued_at": stamp(now - timedelta(hours=2)), "expires_at": stamp(now - timedelta(hours=1))}).hex(),
            "future_authorization_hex": sign({**auth, "issued_at": stamp(now + timedelta(hours=2)), "expires_at": stamp(now + timedelta(hours=3))}).hex(),
            "rogue_authorization_hex": rfc8785.dumps({**auth, "signature": b64(rogue_key.sign(rfc8785.dumps(auth)))}).hex(),
            "rogue_registry_hex": rfc8785.dumps({**registry, "issuers": [{**registry["issuers"][0], "public_key": b64(rogue_key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw))}]}).hex()}
    data = (json.dumps({"utc": a.utc, "variants": variants}, sort_keys=True, indent=2) + "\n").encode()
    (a.output / "material.json").write_bytes(data)
    provenance = {"generator_sha256": sha(Path(__file__).read_bytes()), "material_sha256": sha(data), "utc": a.utc,
        "key_policy": "Public deterministic synthetic seed in generator, never accepted as production trust by an override",
        "signing": "Independent Python cryptography Ed25519 and rfc8785; signatures locally independently verified before serialization",
        "dependencies": {n: importlib.metadata.version(n) for n in ["cryptography", "rfc8785", "cffi", "pycparser"]},
        "context_policy": "Templates are not provisioned context. UID0 setup pins actual root dev/ino and refreshes UTC from isolated host clock for each case; stored with evidence."}
    (a.output / "provenance.json").write_text(json.dumps(provenance, indent=2) + "\n")
    print(json.dumps({"material_sha256": sha(data), "variants": list(variants)}))


if __name__ == "__main__":
    main()
