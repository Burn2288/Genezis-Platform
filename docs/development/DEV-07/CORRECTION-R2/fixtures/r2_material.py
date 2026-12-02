"""Private genuine signed fixtures; exact source-defined SQL, no private key export."""
import argparse,base64,copy,hashlib,json,sys
from pathlib import Path
import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey,Ed25519PublicKey
from cryptography.hazmat.primitives.serialization import Encoding,PublicFormat
if '--rollback-map'in sys.argv:
 p=argparse.ArgumentParser(description='Fresh signed old/new fixture mapping, not a historical product replay')
 p.add_argument('--rollback-map',action='store_true')
 for n in ('before','after','runtime','output'):p.add_argument('--'+n,type=Path,required=True)
 a=p.parse_args();sha=lambda raw:hashlib.sha256(raw).hexdigest();decode=lambda text:base64.urlsafe_b64decode(text+'='*((-len(text))%4));report={'role':'fresh signed fixture mapping; old side cryptographically verified, not old product execution','old_product_replayed':False}
 for label,path in [('before',a.before),('after',a.after)]:
  v=json.loads(path.read_bytes())['rollback']['variants']['initial'];auth=json.loads(bytes.fromhex(v['authorization_hex']));registry=json.loads(bytes.fromhex(v['registry_hex']));signature=decode(auth.pop('signature'));Ed25519PublicKey.from_public_bytes(decode(registry['issuers'][0]['public_key'])).verify(signature,rfc8785.dumps(auth))
  sql=bytes.fromhex(v['files']['migrations/1_synthetic.sql']);manifest=bytes.fromhex(v['files']['release.json']);plan=bytes.fromhex(v['plan_hex']);assert auth['release_manifest_sha256']==sha(manifest)and auth['migration_plan_sha256']==sha(plan)
  report[label]={'sql':sql.decode(),'sql_sha256':sha(sql),'manifest_sha256':sha(manifest),'plan_sha256':sha(plan),'authorization_sha256':sha(bytes.fromhex(v['authorization_hex'])),'signature_cryptographically_verified':True}
 report['actual_postgresql_runtime_after_bindings']=json.loads(a.runtime.read_bytes());assert report['after']['sql_sha256']==report['actual_postgresql_runtime_after_bindings']['step1_sha256']
 a.output.write_text(json.dumps(report,indent=2)+'\n');print('R2_SIGNED_ROLLBACK_BEFORE_AFTER_MAPPING_VERIFIED');raise SystemExit(0)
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
