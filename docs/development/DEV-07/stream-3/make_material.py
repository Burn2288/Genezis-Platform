"""Synthetic signed fixture material only; preserves the accepted verifier flow."""
import argparse,base64,hashlib,json,subprocess,sys
from pathlib import Path
from datetime import datetime,timezone
import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
p=argparse.ArgumentParser();p.add_argument('--repo',required=True);p.add_argument('--phase0',required=True);p.add_argument('--output',required=True);a=p.parse_args();out=Path(a.output);out.mkdir()
repo=Path(a.repo);now=datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
r=subprocess.run([sys.executable,str(repo/'docs/development/DEV-05/fixtures/generate.py'),'--utc',now,'--output',str(out/'base')],capture_output=True);assert r.returncode==0,'base fixture generator failure'
m=json.loads((out/'base/material.json').read_bytes());v=m['variants']['initial'];files={k:bytes.fromhex(b)for k,b in v['files'].items()};files['migrations/phase0.sql']=Path(a.phase0).read_bytes();files['migrations/1_synthetic.sql']=b'CREATE TABLE dev07_fixture_committed (id BIGINT PRIMARY KEY);\n';files['migrations/2_synthetic.sql']=b'CREATE TABLE dev07_fixture_will_rollback (id BIGINT); CREATE TABLE dev07_fixture_will_rollback (id BIGINT);\n'
sha=lambda b:hashlib.sha256(b).hexdigest();manifest=json.loads(files['release.json']);manifest['files']=[{'path':k,'sha256':sha(b),'bytes':len(b)}for k,b in sorted(files.items())if k not in ('release.json','vendor-lock.json')];manifest['phase0_checksum']=sha(files['migrations/phase0.sql']);files['release.json']=rfc8785.dumps(manifest)
plan=json.loads(bytes.fromhex(v['plan_hex']));
for step in plan['migrations']:step['sha256']=sha(files[step['path']])
auth=json.loads(bytes.fromhex(v['authorization_hex']));auth.pop('signature');auth.update(release_manifest_sha256=sha(files['release.json']),migration_plan_sha256=sha(rfc8785.dumps(plan)),phase0_checksum=manifest['phase0_checksum'])
key=Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b'GENEZIS DEV05 S5 PUBLIC SYNTHETIC SEED NEVER PRODUCTION').digest());auth['signature']=base64.urlsafe_b64encode(key.sign(rfc8785.dumps(auth))).rstrip(b'=').decode()
v.update(files={k:b.hex()for k,b in files.items()},authorization_hex=rfc8785.dumps(auth).hex(),plan_hex=rfc8785.dumps(plan).hex());range_variant=json.loads(json.dumps(v));range_files={k:bytes.fromhex(b)for k,b in range_variant['files'].items()};range_manifest=json.loads(range_files['release.json']);range_manifest['schema_min']=2;range_files['release.json']=rfc8785.dumps(range_manifest);range_auth=json.loads(bytes.fromhex(range_variant['authorization_hex']));range_auth.pop('signature');range_auth['release_manifest_sha256']=sha(range_files['release.json']);range_auth['signature']=base64.urlsafe_b64encode(key.sign(rfc8785.dumps(range_auth))).rstrip(b'=').decode();range_variant.update(files={k:b.hex()for k,b in range_files.items()},authorization_hex=rfc8785.dumps(range_auth).hex());m['variants']['range_min']=range_variant
blocked=json.loads(json.dumps(v));blocked_files={k:bytes.fromhex(b)for k,b in blocked['files'].items()};blocked_files['migrations/1_synthetic.sql']=b'COMMIT;\n';blocked_manifest=json.loads(blocked_files['release.json']);
for entry in blocked_manifest['files']:
 if entry['path']=='migrations/1_synthetic.sql':entry.update(sha256=sha(blocked_files[entry['path']]),bytes=len(blocked_files[entry['path']]))
blocked_files['release.json']=rfc8785.dumps(blocked_manifest);blocked_plan=json.loads(bytes.fromhex(blocked['plan_hex']));blocked_plan['migrations'][0]['sha256']=sha(blocked_files['migrations/1_synthetic.sql']);blocked_auth=json.loads(bytes.fromhex(blocked['authorization_hex']));blocked_auth.pop('signature');blocked_auth.update(release_manifest_sha256=sha(blocked_files['release.json']),migration_plan_sha256=sha(rfc8785.dumps(blocked_plan)));blocked_auth['signature']=base64.urlsafe_b64encode(key.sign(rfc8785.dumps(blocked_auth))).rstrip(b'=').decode();blocked.update(files={k:b.hex()for k,b in blocked_files.items()},plan_hex=rfc8785.dumps(blocked_plan).hex(),authorization_hex=rfc8785.dumps(blocked_auth).hex());m['variants']['blocked']=blocked
(out/'material.json').write_text(json.dumps(m)+'\n')
print(json.dumps({'status':'SYNTHETIC_SIGNED_FIXTURE_MATERIAL','phase0_sha256':manifest['phase0_checksum'],'SQL_scripts':2,'production_authority':False}))
