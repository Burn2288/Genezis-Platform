"""Private genuine signed fixtures; exact source-defined SQL, no private key export."""
import argparse,base64,copy,hashlib,json
from pathlib import Path
import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding,PublicFormat
p=argparse.ArgumentParser(description=__doc__)
for n in ('material','cases','output'):p.add_argument('--'+n,type=Path,required=True)
a=p.parse_args();assert not a.output.exists();base=json.loads(a.material.read_bytes())['normal']['variants']['initial'];cases=json.loads(a.cases.read_bytes());key=Ed25519PrivateKey.generate();sha=lambda b:hashlib.sha256(b).hexdigest();b64=lambda b:base64.urlsafe_b64encode(b).rstrip(b'=').decode();result={}
for case in cases:
 v=copy.deepcopy(base);files={name:bytes.fromhex(raw)for name,raw in v['files'].items()};files['migrations/1_synthetic.sql']=case['sql'].encode();manifest=json.loads(files['release.json']);manifest['files']=[dict(path=name,bytes=len(raw),sha256=sha(raw))for name,raw in sorted(files.items())if name not in ('release.json','vendor-lock.json')];files['release.json']=rfc8785.dumps(manifest)
 plan=json.loads(bytes.fromhex(v['plan_hex']))
 for row in plan['migrations']:row['sha256']=sha(files[row['path']])
 planraw=rfc8785.dumps(plan);registry=json.loads(bytes.fromhex(v['registry_hex']));registry['issuers'][0]['public_key']=b64(key.public_key().public_bytes(Encoding.Raw,PublicFormat.Raw));registryraw=rfc8785.dumps(registry);v['registry_hex']=registryraw.hex();v['context_template']['registry_sha256']=sha(registryraw)
 for field in ('authorization_hex','expired_authorization_hex','future_authorization_hex'):
  auth=json.loads(bytes.fromhex(v[field]));auth.pop('signature');auth.update(release_manifest_sha256=sha(files['release.json']),migration_plan_sha256=sha(planraw));auth['signature']=b64(key.sign(rfc8785.dumps(auth)));v[field]=rfc8785.dumps(auth).hex()
 v['files']={name:raw.hex()for name,raw in files.items()};v['plan_hex']=planraw.hex();result[case['id']]={'variants':{'initial':v}}
a.output.write_text(json.dumps(result));print('R2_PRIVATE_SIGNED_FIXTURES_CREATED_NO_KEY_EXPORT')
