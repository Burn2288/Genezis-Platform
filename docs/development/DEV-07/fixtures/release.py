"""Generate private signed fixture from accepted skeleton and exact phase0 bytes."""
import argparse,base64,copy,hashlib,json
from pathlib import Path
import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding,PublicFormat
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--skeleton',type=Path,required=True);p.add_argument('--phase0',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();assert not a.output.exists()
base=json.loads(a.skeleton.read_bytes());key=Ed25519PrivateKey.generate();sha=lambda b:hashlib.sha256(b).hexdigest();b64=lambda b:base64.urlsafe_b64encode(b).rstrip(b'=').decode()
result={}
for case in ('normal','rollback','transaction_control','unsupported','incompatible','other_deployment','nontransactional','max_two','suffix'):
 v=copy.deepcopy(base['variants']['initial']);files={name:bytes.fromhex(raw)for name,raw in v['files'].items()};files['migrations/phase0.sql']=a.phase0.read_bytes()
 files['migrations/1_synthetic.sql']=b'CREATE TABLE public.dev07_fixture_first (id bigint PRIMARY KEY);\n'
 files['migrations/2_synthetic.sql']=b'CREATE TABLE public.dev07_fixture_second (id bigint PRIMARY KEY);\n'
 if case=='suffix':files['migrations/1_synthetic.sql']=b'SELECT 7; -- already applied trusted history; never reexecute\n'
 if case=='rollback':files['migrations/1_synthetic.sql']=b'CREATE TABLE public.dev07_fixture_first (id bigint); CREATE TABLE public.dev07_fixture_second (id bigint);\n'
 if case=='transaction_control':files['migrations/1_synthetic.sql']=b'BEGIN; CREATE TABLE public.dev07_fixture_first (id bigint); COMMIT;\n'
 if case=='unsupported':files['migrations/1_synthetic.sql']=b'CREATE FUNCTION public.dev07_fixture_bad() RETURNS int LANGUAGE SQL AS $$SELECT 1$$;\n'
 manifest=json.loads(files['release.json']);manifest.update(schema_min=2 if case=='incompatible'else 1,schema_max=1 if case=='max_one'else 2 if case=='max_two'else 3,migration_target=2,phase0_checksum=sha(files['migrations/phase0.sql']))
 manifest['files']=[{'path':name,'bytes':len(raw),'sha256':sha(raw)}for name,raw in sorted(files.items())if name not in ('release.json','vendor-lock.json')]
 files['release.json']=rfc8785.dumps(manifest)
 plan={'version':1,'from_schema':1 if case=='suffix'else 0,'migration_target':2,'migrations':[{'sequence':i,'path':f'migrations/{i}_synthetic.sql','sha256':sha(files[f'migrations/{i}_synthetic.sql']),'transactional':case!='nontransactional'}for i in ((2,)if case=='suffix'else(1,2))]}
 context=v['context_template'];deployment=context['deployment_id']+('-other'if case=='other_deployment'else'');context.update(deployment_id=deployment,from_schema=1 if case=='suffix'else 0,migrations=[{'path':f'migrations/{i}_synthetic.sql','transactional':case!='nontransactional'}for i in (1,2)])
 registry=json.loads(bytes.fromhex(v['registry_hex']));issuer=registry['issuers'][0];issuer['public_key']=b64(key.public_key().public_bytes(Encoding.Raw,PublicFormat.Raw));issuer['scopes']=[('deployment-sha256:'+sha(deployment.encode()))if scope.startswith('deployment-sha256:')else scope for scope in issuer['scopes']]
 raw=rfc8785.dumps(registry);v['registry_hex']=raw.hex();context['registry_sha256']=sha(raw)
 for field in ('authorization_hex','expired_authorization_hex','future_authorization_hex'):
  auth=json.loads(bytes.fromhex(v[field]));auth.pop('signature');auth.update(migration_from=1 if case=='suffix'else 0,deployment_id=deployment,release_manifest_sha256=sha(files['release.json']),migration_plan_sha256=sha(rfc8785.dumps(plan)),phase0_checksum=manifest['phase0_checksum'])
  auth['signature']=b64(key.sign(rfc8785.dumps(auth)));v[field]=rfc8785.dumps(auth).hex()
 v['files']={name:raw.hex()for name,raw in files.items()};v['plan_hex']=rfc8785.dumps(plan).hex();result[case]={'variants':{'initial':v}}
a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(result))
print('PRIVATE_SYNTHETIC_SIGNED_FIXTURE_CREATED_NO_KEY_EXPORT')
