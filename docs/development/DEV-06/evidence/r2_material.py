"""Derive independently signed synthetic identity controls; scratch output only."""
import argparse,base64,copy,hashlib,json
from pathlib import Path
import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--material',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
assert not a.output.exists()
original=json.loads(a.material.read_bytes());result={}
key=Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b'GENEZIS DEV05 S5 PUBLIC SYNTHETIC SEED NEVER PRODUCTION').digest())
def sha(b):return hashlib.sha256(b).hexdigest()
for label,deployment in [('normal','S5-dev05-synthetic'),('whitespace',' S5-dev05-synthetic '),('unicode','S5-dev05-synth\u00e9tic')]:
 material=copy.deepcopy(original)
 for v in material['variants'].values():
  registry=json.loads(bytes.fromhex(v['registry_hex']))
  for issuer in registry['issuers']:
   issuer['scopes']=[('deployment-sha256:'+sha(deployment.encode()))if scope.startswith('deployment-sha256:')else scope for scope in issuer['scopes']]
  raw=rfc8785.dumps(registry);v['registry_hex']=raw.hex()
  v['context_template'].update(deployment_id=deployment,registry_sha256=sha(raw))
  for field in ('authorization_hex','expired_authorization_hex','future_authorization_hex'):
   auth=json.loads(bytes.fromhex(v[field]));auth.pop('signature');auth['deployment_id']=deployment
   auth['signature']=base64.urlsafe_b64encode(key.sign(rfc8785.dumps(auth))).rstrip(b'=').decode()
   v[field]=rfc8785.dumps(auth).hex()
 result[label]=material
a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(result))
print('SYNTHETIC_R2_MATERIAL_PREPARED_NO_KEY_EXPORT')
