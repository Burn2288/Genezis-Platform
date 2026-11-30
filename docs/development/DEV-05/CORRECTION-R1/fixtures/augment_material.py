"""Independent signatures for valid long fractional UTC and invalid large JSON."""
import argparse
import base64
import hashlib
import json
from pathlib import Path

import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat


def sha(b):
    return hashlib.sha256(b).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--material", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    a = p.parse_args()
    assert not a.output.exists()
    original = a.material.read_bytes()
    material = json.loads(original)
    key = Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b"GENEZIS DEV05 S5 PUBLIC SYNTHETIC SEED NEVER PRODUCTION").digest())
    for v in material["variants"].values():
        registry = json.loads(bytes.fromhex(v["registry_hex"]))
        public = base64.urlsafe_b64decode(registry["issuers"][0]["public_key"] + "=")
        assert public == key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
        auth = json.loads(bytes.fromhex(v["authorization_hex"]))
        auth.pop("signature")
        auth["issued_at"] = auth["issued_at"][:-1] + "." + "0" * 70000 + "Z"
        payload = rfc8785.dumps(auth)
        sig = key.sign(payload)
        key.public_key().verify(sig, payload)
        wire = rfc8785.dumps({**auth, "signature": base64.urlsafe_b64encode(sig).rstrip(b"=").decode()})
        assert len(wire) > 65536
        v["r1_long_fraction_authorization_hex"] = wire.hex()
    a.output.mkdir(parents=True)
    data = (json.dumps(material, sort_keys=True, indent=2) + "\n").encode()
    (a.output / "material.json").write_bytes(data)
    (a.output / "provenance.json").write_text(json.dumps({"base_material_sha256": sha(original), "augmented_material_sha256": sha(data),
        "augmenter_sha256": sha(Path(__file__).read_bytes()), "method": "Original material fields unchanged; independently signed70000zero fractional UTC appended as a new fixture field only",
        "production_override": False}, indent=2) + "\n")
    print(json.dumps({"sha256": sha(data), "variants": 3}))


if __name__ == "__main__":
    main()
