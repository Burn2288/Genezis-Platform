"""Independently signed exact-component negatives and similar-name positives.
No filename-extension/content classification of credentials or database dumps.
"""
import argparse,base64,copy,hashlib,json
from pathlib import Path
import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

def sha(b):return hashlib.sha256(b).hexdigest()
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();f=a.root/'docs/development/DEV-03/fixtures';out=a.output;assert not out.exists();out.mkdir(parents=True);(out/'blobs').mkdir();base=json.loads((f/'cases.json').read_bytes())[0]['variants'][0]
 def read(h):return(f/'blobs'/(h+'.bytes')).read_bytes()
 key=Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b'GENEZIS DEV03 S5 PUBLIC SYNTHETIC SEED NEVER TRUST').digest());cases=[];blobs={};bodies={e['path']:read(e['blob'])for e in base['entries']}
 def make(id,path,accept,selection='both'):
  payload=b'SYNTHETIC PUBLIC TEST CONTENT ONLY\n';manifest=json.loads(read(base['canonical_manifest_blob']));entries=[{'path':e['path'],'bytes_hex':read(e['blob']).hex(),'kind':e['kind'],'migration_transactional':e['migration_transactional']}for e in base['entries']]
  if selection in ['both','manifest']:
   manifest['files'].append({'path':path,'sha256':sha(payload),'bytes':len(payload)});manifest['files'].sort(key=lambda e:e['path'].encode())
  if selection in ['both','snapshot']:entries.append({'path':path,'bytes_hex':payload.hex(),'kind':'File','migration_transactional':None})
  actual={e['path']:bytes.fromhex(e['bytes_hex'])for e in entries};assets=b''.join(p[4:].encode()+b'\0'+sha(actual[p]).encode()+b'\n'for p in sorted((p for p in actual if p.startswith('web/assets/')),key=lambda s:s.encode()));manifest['assets_sha256']=sha(assets);canonical=rfc8785.dumps(manifest)
  next(e for e in entries if e['path']=='release.json')['bytes_hex']=canonical.hex();auth=json.loads(read(base['authorization_blob']));auth.update(authorization_id=id,release_manifest_sha256=sha(canonical));auth.pop('signature');message=rfc8785.dumps(auth);signature=key.sign(message);key.public_key().verify(signature,message);auth['signature']=base64.urlsafe_b64encode(signature).rstrip(b'=').decode();document=rfc8785.dumps(auth)
  for data in [payload,canonical,message,document]:blobs[sha(data)]=data
  cases.append({'id':id,'path':path,'selection':selection,'entries':entries,'authorization':document.decode(),'registry':(f/'registry.json').read_text(),'expected':base['expected'],'from_schema':base['from_schema'],'now':(f/'time.txt').read_text(),'expected_integrity':accept,'expected_combined':accept,'expected_integrity_error':None if accept else'ExcludedPath','expected_combined_error':None if accept else'InvalidIntegrity','proof':{'manifest_sha256':sha(canonical),'authorization_sha256':sha(document),'real_signature_verified':True}})
 reserved=['.env','node_modules','fixtures','credentials']
 for i,component in enumerate(reserved):
  for depth,path in enumerate(['web/'+component,'web/a/'+component+'/entry.txt','web/assets/pkg/'+component+'/x.js']):make(f'RESERVED_{i}_{depth}',path,False)
  make(f'MANIFEST_ONLY_{i}','web/'+component+'/manifest.txt',False,'manifest');make(f'SNAPSHOT_ONLY_{i}','web/'+component+'/snapshot.txt',False,'snapshot')
 for i,path in enumerate(['web/.env.example','web/node_modules-guide.js','web/fixtures-guide.txt','web/credentials-policy.md','web/.ENV','web/Node_modules/x.txt','web/Fixtures/x.txt','web/Credentials/x.txt','web/ｆixtures/x.txt','web/credéntials/x.txt','web/data.dump','web/notes.sql','web/credential.json']):make(f'NEAR_NAME_POSITIVE_{i}',path,True)
 assert len(cases)==33 and sum(c['expected_integrity']for c in cases)==13
 for h,b in blobs.items():(out/'blobs'/(h+'.bytes')).write_bytes(b)
 (out/'cases.jsonl').write_text(''.join(json.dumps(c,ensure_ascii=False,separators=(',',':'))+'\n'for c in cases));(out/'provenance.json').write_text(json.dumps({'synthetic_only':True,'generator_sha256':sha(Path(__file__).read_bytes()),'cases':33,'negative':20,'positive':13,'reserved_literal_components':reserved,'all33real_signatures_verified':True,'scope':'Exact case-sensitive Linux components only. No substring/glob/casefold/Unicode normalization, no dump/credential content inference. Generic extensions are not prohibited.','blobs':{h+'.bytes':h for h in blobs}},indent=2)+'\n');print('33signed controls generated:20negative/13positive')
if __name__=='__main__':main()
