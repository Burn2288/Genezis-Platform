"""Recreate exact two signed audit snapshots; all contents/keys SYNTHETIC."""
import argparse,base64,copy,hashlib,json
from pathlib import Path
import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

def sha(b):return hashlib.sha256(b).hexdigest()
def main():
 p=argparse.ArgumentParser();p.add_argument('--root',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();f=a.root/'docs/development/DEV-03/fixtures';out=a.output;assert not out.exists()or not any(out.iterdir());out.mkdir(parents=True,exist_ok=True)
 base=json.loads((f/'cases.json').read_bytes())[0]['variants'][0]
 def read(h):return(f/'blobs'/(h+'.bytes')).read_bytes()
 key=Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b'GENEZIS DEV03 S5 PUBLIC SYNTHETIC SEED NEVER TRUST').digest())
 gold=[('AUDIT_R1_ENV','web/.env','U1lOVEhFVElDX09OTFk9MQo=','e778af59e93cb85fa3d27d864f5b2d3f91887d04f3c37a597df41b0905c7836f','4fefde6baea3cb42541b53aed540ed4a43c1676c0fe574a09b4ad7ff73b0801c','cd0fd22f8742a5479af8bf9f55e2d925387ab8de71b74228ce8e57d7daae7200'),('AUDIT_R1_NODE_MODULES','web/node_modules/example.js','Ly8gU1lOVEhFVElDIE9OTFkK','d31db96f1462867581bfb94d45337e8b17421909300211e2a725fee53f2f3ccb','71d72a95625c6181a2ad2fae9a9be21d279bea7787f22029cd7f9e6a408c950b','deaaeb2287dc4f876277ba3ced35566b31e16686b732cd308b9cda6ae731c430')]
 blobs={};cases=[]
 for id,path,encoded,file_hash,manifest_hash,auth_hash in gold:
  data=base64.b64decode(encoded);assert sha(data)==file_hash
  manifest=json.loads(read(base['canonical_manifest_blob']));manifest['files'].append({'path':path,'sha256':sha(data),'bytes':len(data)});manifest['files'].sort(key=lambda r:r['path'].encode());canonical=rfc8785.dumps(manifest);assert sha(canonical)==manifest_hash
  auth=json.loads(read(base['authorization_blob']));auth.update(authorization_id=id,release_manifest_sha256=sha(canonical));auth.pop('signature');payload=rfc8785.dumps(auth);signature=key.sign(payload);key.public_key().verify(signature,payload);auth['signature']=base64.urlsafe_b64encode(signature).rstrip(b'=').decode();auth_bytes=rfc8785.dumps(auth);assert sha(auth_bytes)==auth_hash
  entries=[]
  for e in base['entries']:
   body=canonical if e['path']=='release.json'else read(e['blob']);blobs[sha(body)]=body;entries.append({'path':e['path'],'bytes_hex':body.hex(),'kind':e['kind'],'migration_transactional':e['migration_transactional']})
  blobs[sha(data)]=data;blobs[sha(auth_bytes)]=auth_bytes;blobs[sha(payload)]=payload;entries.append({'path':path,'bytes_hex':data.hex(),'kind':'File','migration_transactional':None})
  cases.append({'id':id,'entries':entries,'authorization':auth_bytes.decode(),'registry':(f/'registry.json').read_text(),'expected':base['expected'],'from_schema':base['from_schema'],'now':(f/'time.txt').read_text(),'expected_integrity':False,'expected_combined':False,'proof':{'added_path':path,'added_bytes':len(data),'file_sha256':file_hash,'manifest_sha256':manifest_hash,'authorization_sha256':auth_hash,'all_report_digests_equal':True}})
 (out/'blobs').mkdir()
 for h,b in blobs.items():(out/'blobs'/(h+'.bytes')).write_bytes(b)
 (out/'audit_cases.jsonl').write_text(''.join(json.dumps(c,ensure_ascii=False,separators=(',',':'))+'\n'for c in cases));(out/'provenance.json').write_text(json.dumps({'source_audit':'4b8c13de3044baa147929369494bab153ffd1a10','original_cases':2,'all_report_digests_recreated':True,'real_Ed25519_signatures_verified':True,'seed':'PUBLIC SYNTHETIC known DEV03 seed; never production trust','blobs':{h+'.bytes':h for h in blobs},'generator_sha256':sha(Path(__file__).read_bytes())},indent=2)+'\n');print(json.dumps({'audit_cases':2,'report_digests':'EXACT','signatures':'VERIFIED'}))
if __name__=='__main__':main()
