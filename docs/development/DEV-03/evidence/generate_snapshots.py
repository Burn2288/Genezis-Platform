"""Independent material synthetic snapshots; Python JCS/hashes/Ed25519.
Payload files are NOT executable releases; SQL bytes are never executed.
"""
import argparse,base64,copy,hashlib,json,re,subprocess,tempfile,importlib.metadata
from pathlib import Path
import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding,PublicFormat

def sha(b):return hashlib.sha256(b).hexdigest()
def b64(b):return base64.urlsafe_b64encode(b).rstrip(b'=').decode()
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);a=p.parse_args();out=a.output;assert not out.exists()or not any(out.iterdir());out.mkdir(parents=True,exist_ok=True);blobs={}
 def blob(b):
  h=sha(b);blobs[h]=b;return h
 key=Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b'GENEZIS DEV03 S5 PUBLIC SYNTHETIC SEED NEVER TRUST').digest())
 deployment='S5 snapshot Δ';channel='preview';now='2026-11-30T12:00:00Z'
 reg={'version':7,'issuers':[{'issuer_id':'S5-dev03-synthetic','key_id':'S5-dev03-key','algorithm':'Ed25519','public_key':b64(key.public_key().public_bytes(Encoding.Raw,PublicFormat.Raw)),'scopes':['ReleaseSigner','deployment-sha256:'+sha(deployment.encode()),'release-channel-sha256:'+sha(channel.encode())],'not_before':'2026-11-01T00:00:00Z','expires_at':'2026-12-20T00:00:00Z','revoked':False}]}
 def sign(v):
  v=copy.deepcopy(v);v.pop('signature',None);payload=rfc8785.dumps(v);signature=key.sign(payload);key.public_key().verify(signature,payload);v['signature']=b64(signature);return v,payload
 def file_entry(path,b,tx=None,kind='File'):return {'path':path,'blob':blob(b),'kind':kind,'migration_transactional':tx}
 def make(id,from_schema=0,target=2,files=None,manifest_patch=None,wire=None):
  if files is None:
   files={'bin/genezis-core':b'SYNTHETIC CORE BYTES NOT EXECUTABLE\n','web/index.html':b'<!doctype html><title>SYNTHETIC</title>\n','web/assets/main.js':b'// SYNTHETIC JS\n','web/assets/style.css':b'/* SYNTHETIC CSS */\n','web/vendor/telegram-web-app.js':b'// SYNTHETIC VENDOR BYTES NOT TELEGRAM CODE\n','migrations/phase0.sql':b'-- SYNTHETIC PHASE0 NOT EXECUTED\n','LICENSES/SYNTHETIC.txt':b'SYNTHETIC LICENSE PLACEHOLDER\n','sbom.json':b'{"synthetic":true}\n'}
   for i in range(1,target+1):files[f'migrations/{i}_synthetic.sql']=f'-- SYNTHETIC MIGRATION {i}, NOT EXECUTED\n'.encode()
  files=copy.deepcopy(files)
  vendor=rfc8785.dumps({'source':'https://fixture.invalid/synthetic-vendor.js','acquired_at':'2026-11-30T12:00:00Z','sha256':sha(files['web/vendor/telegram-web-app.js']),'api_compatibility_version':'synthetic','reviewer_id':'S5-synthetic'})
  assets=b''.join(path[4:].encode()+b'\0'+sha(files[path]).encode()+b'\n'for path in sorted((p for p in files if p.startswith('web/assets/')),key=lambda p:p.encode()))
  manifest={'release_id':'S5-synthetic-release','source_commit':'71c2a6cd592db5027d84ff147ec9cb209fd3b11c','source_tree':'275ec8e08e88280ab613f9c4545d37aaadb252e1','backend_lock_sha256':sha(b'synthetic backend lock'),'frontend_lock_sha256':sha(b'synthetic frontend lock'),'assets_sha256':sha(assets),'schema_min':1,'schema_max':max(3,target),'migration_target':target,'target':'x86_64-unknown-linux-gnu','toolchain_revision':'BUILD-STACK-1','built_at':'2026-11-30T15:00:00+03:00','files':[{'path':path,'sha256':sha(data),'bytes':len(data)}for path,data in sorted(files.items(),key=lambda x:x[0].encode())],'vendor_lock_sha256':sha(vendor),'phase0_checksum':sha(files['migrations/phase0.sql']),'op_auth_schema_version':1,'recovery_schema_version':1}
  if manifest_patch:manifest_patch(manifest)
  canonical=rfc8785.dumps(manifest);release_wire=wire(manifest,canonical)if wire else canonical
  migrations=[]
  for path,data in files.items():
   m=re.fullmatch(r'migrations/([1-9][0-9]*)_[^/]+\.sql',path)
   if m and int(m[1])>from_schema:migrations.append({'sequence':int(m[1]),'path':path,'sha256':sha(data),'transactional':True})
  migrations.sort(key=lambda m:m['sequence']);plan={'version':1,'from_schema':from_schema,'migration_target':target,'migrations':migrations}
  facts={'release_id':manifest['release_id'],'source_commit':manifest['source_commit'],'source_tree':manifest['source_tree'],'release_manifest_sha256':sha(canonical),'migration_plan_sha256':sha(rfc8785.dumps(plan)),'phase0_checksum':sha(files['migrations/phase0.sql']),'migration_target':target}
  context={k:facts[k]for k in ['release_id','source_commit','source_tree']};context.update(deployment_id=deployment,channel=channel,from_schema=from_schema)
  auth,payload=sign({'version':1,'record_type':'ReleaseAuthorization','authorization_id':id,'issuer_id':reg['issuers'][0]['issuer_id'],'key_id':reg['issuers'][0]['key_id'],'trust_registry_version':7,'deployment_id':deployment,'channel':channel,**facts,'migration_from':from_schema,'issued_at':'2026-11-30T11:00:00Z','expires_at':'2026-12-01T11:00:00Z'})
  entries=[file_entry(path,data,True if re.fullmatch(r'migrations/[1-9][0-9]*_[^/]+\.sql',path)else None)for path,data in files.items()]+[file_entry('vendor-lock.json',vendor),file_entry('release.json',release_wire)]
  return {'id':id,'from_schema':from_schema,'entries':entries,'authorization_blob':blob(rfc8785.dumps(auth)),'authorization_payload_blob':blob(payload),'expected':context,'facts':facts,'canonical_manifest_blob':blob(canonical),'canonical_plan_blob':blob(rfc8785.dumps(plan)),'asset_encoding_blob':blob(assets),'integrity_accept':True,'release_accept':True},files
 cases=[]
 def emit(id,variants,meaning):cases.append({'id':id,'meaning':meaning,'variants':variants if isinstance(variants,list)else[variants]})
 base,files=make('P01_initial');emit('P01_initial',base,'Initial schema0→2; real material bytes, independently signed computed facts')
 v,_=make('P02_upgrade',1,3);emit('P02_upgrade',v,'Installed migration1 remains listed; pending numeric plan2,3')
 v,_=make('P03_noop',2,2);emit('P03_noop',v,'No pending migrations: signed canonical empty plan')
 v,_=make('P04_wire',wire=lambda m,c:json.dumps(dict(reversed(list(m.items()))),ensure_ascii=True,indent=3).encode());emit('P04_wire',v,'Wire order/whitespace does not change canonical digest')
 unicode_files=copy.deepcopy(files);unicode_files['web/assets/\ue000.js']=b'// SYNTHETIC BMP\n';unicode_files['web/assets/\U00010000.js']=b'// SYNTHETIC NONBMP\n';v,_=make('P05_UTF8_sort',files=unicode_files);emit('P05_UTF8_sort',v,'Asset path UTF8 byte sort differs from UTF16 default sort')
 def spelling(m,c):return c.replace(b'"schema_min":1',b'"schema_min":1.0').replace(b'"schema_max":3',b'"schema_max":30e-1').replace(b'"migration_target":2',b'"migration_target":20e-1')
 v,_=make('P06_integer_spellings',wire=spelling);emit('P06_integer_spellings',v,'Manifest mathematical integer spelling preserves canonical numeric value')
 def reject(v,integrity=False):v['integrity_accept']=integrity;v['release_accept']=False;return v
 def selected(v,path):return next(e for e in v['entries']if e['path']==path)
 for i,path in enumerate(['bin/genezis-core','web/index.html','web/vendor/telegram-web-app.js','migrations/phase0.sql','sbom.json','LICENSES/SYNTHETIC.txt','vendor-lock.json','release.json'],1):
  v=copy.deepcopy(base);v['entries']=[e for e in v['entries']if e['path']!=path];emit(f'N{i:02}_missing',reject(v),'Missing mandatory '+path)
 v=copy.deepcopy(base);selected(v,'bin/genezis-core')['blob']=blob(bytes([files['bin/genezis-core'][0]^1])+files['bin/genezis-core'][1:]);emit('N09_payload_hash',reject(v),'Actual payload digest mismatch')
 def bad_bytes(m):m['files'][0]['bytes']+=1
 v,_=make('N10_payload_bytes',manifest_patch=bad_bytes);emit('N10_payload_bytes',reject(v),'Signed manifest wrong actual byte length')
 v=copy.deepcopy(base);v['entries'].append(file_entry('LICENSES/unlisted.txt',b'// unlisted'));emit('N11_extra_payload',reject(v),'Every selected payload must be declared')
 v=copy.deepcopy(base);v['entries']=[e for e in v['entries']if e['path']!='web/assets/main.js'];emit('N12_missing_listed',reject(v),'Listed optional asset missing')
 v=copy.deepcopy(base);selected(v,'vendor-lock.json')['blob']=blob(b'{"tampered":true}');emit('N13_vendor_digest',reject(v),'Vendor lock checked independently from manifest.files')
 for id,field in [('N14_asset_digest','assets_sha256'),('N15_phase0_double_binding','phase0_checksum')]:
  v,_=make(id,manifest_patch=lambda m,f=field:m.update({f:'0'*64}));emit(id,reject(v),'Incorrect independently signed '+field)
 variants=[]
 v,_=make('N16_unknown',manifest_patch=lambda m:m.update(extra='SYNTHETIC'));variants.append(reject(v))
 v,_=make('N16_duplicate',wire=lambda m,c:c[:-1]+b',"release_\\u0069d":"duplicate"}');variants.append(reject(v))
 v,_=make('N16_root_array',wire=lambda m,c:json.dumps(list(m.values()),separators=(',',':')).encode());variants.append(reject(v))
 def entry_array(m):m['files'][0]=list(m['files'][0].values())
 v,_=make('N16_entry_array',manifest_patch=entry_array);variants.append(reject(v))
 v,_=make('N16_entry_unknown',manifest_patch=lambda m:m['files'][0].update(extra=True));variants.append(reject(v))
 def entry_dup(m,c):
  token=b'"bytes":'+str(m['files'][0]['bytes']).encode()+b','
  return c.replace(token,token+b'"\\u0062ytes":'+str(m['files'][0]['bytes']).encode()+b',',1)
 v,_=make('N16_entry_duplicate',wire=entry_dup);variants.append(reject(v))
 for date in ['2026-02-30T12:00:00Z','2026-11-30T12:00:00']:
  v,_=make('N16_date',manifest_patch=lambda m,d=date:m.update(built_at=d));variants.append(reject(v))
 emit('N16_manifest_closed',variants,'Root/entry objects, unknown/decoded duplicates and RFC3339 calendar/offset requirements')
 v,_=make('N17_schema_order',manifest_patch=lambda m:m.update(schema_min=4,schema_max=3));emit('N17_schema_order',reject(v),'Invalid schema range ordering')
 variants=[]
 for invalid in ['', '.', 'web/../escape.js','/web/assets/absolute.js','web//assets/a.js','web/./assets/a.js','web/assets/back\\slash.js','web/assets/new\nline.js','web/assets/nul\0x.js']:
  f=copy.deepcopy(files);f[invalid]=f.pop('web/assets/main.js');v,_=make('N18_path',files=f);variants.append(reject(v))
 emit('N18_unsafe_paths',variants,'No empty/dot/dotdot/absolute/backslash/control or ambiguous components')
 v=copy.deepcopy(base);v['entries'].append(copy.deepcopy(v['entries'][0]));emit('N19_duplicate_snapshot_path',reject(v),'Duplicate before map, even identical bytes')
 f=copy.deepcopy(files);f['web/assets']=b'prefix collision';v,_=make('N20_prefix_collision',files=f);emit('N20_prefix_collision',reject(v),'Selected file may not prefix another file path')
 for id,kind in [('N21_symlink','Symlink'),('N22_special','Special')]:
  v=copy.deepcopy(base);selected(v,'web/assets/main.js')['kind']=kind;emit(id,reject(v),'Flattened kind '+kind+' rejected without OS traversal')
 f=copy.deepcopy(files);f.pop('migrations/1_synthetic.sql');v,_=make('N23_gap',files=f);emit('N23_gap',reject(v),'Missing pending sequence1')
 f=copy.deepcopy(files);f['migrations/1_other.sql']=b'-- SYNTHETIC duplicate sequence';variants=[]
 for installed in [0,1]:
  v,_=make('N24_duplicate_sequence',from_schema=installed,files=f);variants.append(reject(v))
 emit('N24_duplicate_sequence',variants,'Duplicate sequence globally, including installed history, despite distinct names')
 f=copy.deepcopy(files);f['migrations/3_above.sql']=b'-- SYNTHETIC above target';v,_=make('N25_above_target',files=f);emit('N25_above_target',reject(v),'No migration sequence above target')
 variants=[]
 for installed in [0,2]:
  for tx in [False,None]:
   v,_=make('N26_transactional',from_schema=installed);selected(v,'migrations/1_synthetic.sql')['migration_transactional']=tx;variants.append(reject(v))
 emit('N26_transactional_metadata',variants,'Explicit Some(true) required; false and absent deny, no SQL interpretation')
 v=copy.deepcopy(base);plan=json.loads(blobs[v['canonical_plan_blob']]);plan['migrations'].reverse();auth=json.loads(blobs[v['authorization_blob']]);auth['migration_plan_sha256']=sha(rfc8785.dumps(plan));auth,payload=sign(auth);v['authorization_blob']=blob(rfc8785.dumps(auth));v['authorization_payload_blob']=blob(payload);v['wrong_order_plan_blob']=blob(rfc8785.dumps(plan));emit('N27_signed_wrong_order_plan',reject(v,True),'Independent genuine signature covers wrong array order digest; selected numeric plan must prevail')
 v,_=make('N28_downgrade',3,2);variants=[reject(v)];v=copy.deepcopy(base);v['from_schema']=2**64-1;v['expected']['from_schema']=2**64-1;variants.append(reject(v));emit('N28_invalid_from',variants,'Downgrade and huge untrusted from must reject without iterating numeric range')
 variants=[]
 for field in ['deployment_id','channel','release_id','source_commit','source_tree','from_schema']:
  v=copy.deepcopy(base);value=v['expected'][field];v['expected'][field]=value+1 if isinstance(value,int)else value+'-mismatch';variants.append(reject(v,True))
 emit('N29_expected_snapshot',variants,'Every expected selected-snapshot field is bound independently')
 variants=[]
 for field in ['release_manifest_sha256','phase0_checksum','release_id','source_commit','source_tree','migration_target']:
  v=copy.deepcopy(base);auth=json.loads(blobs[v['authorization_blob']]);auth[field]=4 if field=='migration_target'else '0'*len(auth[field])if field.endswith('sha256')or field in ['phase0_checksum','source_commit','source_tree']else 'S5-forged-desired-release';auth,payload=sign(auth);v['authorization_blob']=blob(rfc8785.dumps(auth));v['authorization_payload_blob']=blob(payload)
  if field in ['release_id','source_commit','source_tree']:v['expected'][field]=auth[field]
  variants.append(reject(v,True))
 emit('N30_selected_first_signed_mismatch',variants,'Genuine signatures over caller-desired hashes/identity cannot replace computed selected facts')
 assert len(cases)==36 and sum(c['id'].startswith('P')for c in cases)==6
 # Supplementary manifest-only numeric shape controls, independent of snapshot size.
 numeric=[];canonical=blobs[base['canonical_manifest_blob']]
 for token,accept in [('1e20',True),('9007199254740993',False),('1e400',False),('0',False),('1.5',False),('true',False)]:
  numeric.append({'token':token,'should_parse':accept,'blob':blob(canonical.replace(b'"schema_max":3',b'"schema_max":'+token.encode()))})
 (out/'blobs').mkdir()
 for h,data in blobs.items():(out/'blobs'/(h+'.bytes')).write_bytes(data)
 lines=['// Generated material fixtures; compile-time inclusion only.','pub fn get(name: &str) -> &\'static [u8] {','    match name {']+[f'        "{h}" => include_bytes!(\n            "blobs/{h}.bytes"\n        ),'for h in sorted(blobs)]+['        _ => panic!("unknown pinned synthetic blob"),','    }','}']
 (out/'payloads.rs').write_text('\n'.join(lines)+'\n');(out/'cases.json').write_text(json.dumps(cases,ensure_ascii=False,indent=2)+'\n');(out/'manifest_numbers.json').write_text(json.dumps(numeric,indent=2)+'\n');(out/'registry.json').write_bytes(rfc8785.dumps(reg));(out/'time.txt').write_text(now)
 primary=cases[0]['variants'][0];auth=json.loads(blobs[primary['authorization_blob']]);signature=base64.urlsafe_b64decode(auth['signature']+'==');payload=blobs[primary['authorization_payload_blob']]
 with tempfile.TemporaryDirectory(prefix='dev03-independent-')as tmp:
  t=Path(tmp);(t/'pub.der').write_bytes(key.public_key().public_bytes(Encoding.DER,PublicFormat.SubjectPublicKeyInfo));(t/'signature').write_bytes(signature);(t/'payload').write_bytes(payload);args=['openssl','pkeyutl','-verify','-pubin','-inkey',str(t/'pub.der'),'-keyform','DER','-rawin','-in',str(t/'payload'),'-sigfile',str(t/'signature')];r=subprocess.run(args,capture_output=True);assert r.returncode==0
  proof={'argv':[x.replace(str(t),'$SCRATCH')for x in args],'exit':r.returncode,'stdout':r.stdout.decode(),'stderr':r.stderr.decode()}
 provenance={'kind':'PUBLIC SYNTHETIC MATERIAL SNAPSHOT ONLY; no actual release, vendor acquisition, SQL execution or provisioning','source_context':'71c2a6cd592db5027d84ff147ec9cb209fd3b11c','public_seed_label':'GENEZIS DEV03 S5 PUBLIC SYNTHETIC SEED NEVER TRUST','canonicalizer':'Python rfc8785 '+importlib.metadata.version('rfc8785'),'signer':'Python cryptography '+importlib.metadata.version('cryptography'),'openssl_version':subprocess.check_output(['openssl','version']).decode().strip(),'independent_primary_signature':proof,'positive_cases':6,'negative_cases':30,'actual_snapshot_variants':sum(len(c['variants'])for c in cases),'primary_computed_facts':primary['facts'],'primary_signature_payload_sha256':sha(payload),'blobs':{h+'.bytes':h for h in blobs},'generator_sha256':sha(Path(__file__).read_bytes())}
 (out/'provenance.json').write_text(json.dumps(provenance,indent=2)+'\n');print(json.dumps({'positives':6,'negatives':30,'variants':provenance['actual_snapshot_variants'],'material_blobs':len(blobs),'openssl_exit':0}))
if __name__=='__main__':main()
