"""Independent synthetic RFC8785/Ed25519 vectors. Never production trust.
Requires rfc8785==0.1.4 and Python cryptography; OpenSSL independently verifies
our pinned primary vector. No real credentials and no provisioning are involved.
"""
import argparse,base64,copy,hashlib,importlib.metadata,json,subprocess,tempfile
from pathlib import Path
import cryptography,rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding,PublicFormat

def digest(data):return hashlib.sha256(data).hexdigest()
def b64(data):return base64.urlsafe_b64encode(data).rstrip(b'=').decode()
def compact(v):return json.dumps(v,ensure_ascii=False,separators=(',',':'))
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);a=p.parse_args();out=a.output
 assert not out.exists()or not any(out.iterdir());out.mkdir(parents=True,exist_ok=True)
 seed=hashlib.sha256(b'GENEZIS DEV-02 S5 PUBLIC SYNTHETIC TEST SEED - NEVER TRUST').digest();key=Ed25519PrivateKey.from_private_bytes(seed);pub=key.public_key().public_bytes(Encoding.Raw,PublicFormat.Raw)
 signed_payloads=[]
 def sign(v):
  v=copy.deepcopy(v);v.pop('signature',None);payload=rfc8785.dumps(v);signature=key.sign(payload);key.public_key().verify(signature,payload);signed_payloads.append(digest(payload));v['signature']=b64(signature);return v
 expected={'deployment_id':'S5 synthetic Δ','channel':'canary-é','release_id':'synthetic-release-2','source_commit':'e9c410e2e59bb1272b1ad9c34f4601832aba1a1b','source_tree':'7eca6be588dde316503c471dd390278133bfb132','release_manifest_sha256':digest(b'synthetic detached manifest context only'),'migration_plan_sha256':digest(b'synthetic detached migration plan context only'),'phase0_checksum':digest(b'synthetic phase0 bytes NOT SQL'),'migration_from':2,'migration_target':3}
 scopes=['ReleaseSigner','deployment-sha256:'+digest(expected['deployment_id'].encode()),'release-channel-sha256:'+digest(expected['channel'].encode())]
 entry={'issuer_id':'S5-synthetic-issuer','key_id':'S5-synthetic-ed25519-1','algorithm':'Ed25519','public_key':b64(pub),'scopes':scopes,'not_before':'2026-11-01T00:00:00Z','expires_at':'2026-12-10T00:00:00Z','revoked':False}
 registry={'version':7,'issuers':[entry]}
 document=sign(dict(expected,version=1,record_type='ReleaseAuthorization',authorization_id='S5-synthetic-known-vector',issuer_id=entry['issuer_id'],key_id=entry['key_id'],trust_registry_version=7,issued_at='2026-11-29T11:00:00Z',expires_at='2026-11-30T11:00:00Z'))
 now='2026-11-29T12:00:00Z';cases=[]
 def add(id,group,accept,doc=None,reg=registry,ctx=expected,time=now):
  cases.append({'id':id,'group':group,'should_accept':accept,'document':compact(document if doc is None else doc)if not isinstance(doc,str)else doc,'registry':compact(reg)if reg is not None and not isinstance(reg,str)else reg,'expected':copy.deepcopy(ctx),'now':time})
 add('independent_primary','positive',True)
 add('whitespace_reordered','canonical',True,doc=json.dumps(dict(reversed(list(document.items()))),ensure_ascii=True,indent=3))
 for field in expected:
  ctx=copy.deepcopy(expected);ctx[field]=ctx[field]+1 if isinstance(ctx[field],int)else ('0'if ctx[field][0]!='0'else'1')+ctx[field][1:] if field in ['source_commit','source_tree','release_manifest_sha256','migration_plan_sha256','phase0_checksum']else ctx[field]+'-other'
  add('expected_'+field,'expected',False,ctx=ctx)
 add('missing_expected','missing',False,ctx=None);add('missing_registry','missing',False,reg=None);add('uncertain_time','missing',False,time=None)
 # Each omitted/extra field is freshly signed when meaningful; rejects cannot
 # accidentally be attributed only to a stale signature.
 for field in document:
  v=copy.deepcopy(document);v.pop(field)
  if field!='signature':v=sign(v)
  add('missing_'+field,'closed_document',False,doc=v)
 v=dict(document,extra='S5_PRIVATE_SENTINEL');add('extra_document','closed_document',False,doc=sign(v))
 for field,value in [('record_type','InstallationPermit'),('version',2),('trust_registry_version',0),('migration_from',-1),('migration_target',0),('release_manifest_sha256','A'*64),('source_commit','A'*40),('deployment_id',''),('channel','x'*129)]:
  add('shape_'+field,'closed_document',False,doc=sign(dict(document,**{field:value})))
 raw=compact(document)
 for literal in ['1.0','1e0','01','-0','true','"1"','9007199254740992']:
  add('raw_version_'+literal,'numbers',False,doc=raw.replace('"version":1,','"version":'+literal+',',1))
 for field in ['trust_registry_version','migration_from','migration_target']:
  literal=str(document[field]);add('raw_decimal_'+field,'numbers',False,doc=raw.replace('"'+field+'":'+literal,'"'+field+'":'+literal+'.0',1))
  add('raw_unsafe_'+field,'numbers',False,doc=raw.replace('"'+field+'":'+literal,'"'+field+'":9007199254740992',1))
 maxsafe=9007199254740991;ctx=dict(expected,migration_from=maxsafe,migration_target=maxsafe);doc=sign(dict(document,migration_from=maxsafe,migration_target=maxsafe,trust_registry_version=maxsafe));reg=copy.deepcopy(registry);reg['version']=maxsafe;add('all_signed_maxsafe','numbers',True,doc,reg,ctx)
 for literal in ['7.0','70e-1','1e400','1e'+('9'*512)]:
  add('registry_number_'+str(len(literal))+'_'+literal[:6],'registry_number',True,reg=compact(registry).replace('"version":7','"version":'+literal,1))
 for literal in ['0','-1','7.1','"7"','true','{"$serde_json::private::Number":"7"}']:
  add('registry_bad_number_'+literal,'registry_invalid',False,reg=compact(registry).replace('"version":7','"version":'+literal,1))
 for rev in [1,6]:
  reg=copy.deepcopy(registry);reg['version']=rev;add('registry_stale_'+str(rev),'trust',False,reg=reg)
 for field,value in [('issuer_id','other'),('key_id','other'),('algorithm','Ed448'),('revoked',True),('public_key',b64(bytes(32)))]:
  reg=copy.deepcopy(registry);reg['issuers'][0][field]=value;add('registry_'+field,'trust',False,reg=reg)
 for scope in scopes:
  reg=copy.deepcopy(registry);reg['issuers'][0]['scopes'].remove(scope);add('missing_scope_'+scope.split(':')[0],'trust',False,reg=reg)
 reg=copy.deepcopy(registry);reg['issuers'][0]['scopes']=[s.split(':')[0]+':'+s.split(':')[1].upper()if s.startswith('deployment-sha256:')else s for s in scopes];add('uppercase_scope_hash','trust',False,reg=reg)
 reg=copy.deepcopy(registry);reg['issuers'][0]['scopes'][2]='release-channel-sha256:'+digest('canary-e\u0301'.encode());add('scope_utf8_no_normalization','trust',False,reg=reg)
 for kind in ['root_unknown','issuer_unknown','duplicate_pair','duplicate_scope','empty_issuers','missing_key','invalid_interval']:
  reg=copy.deepcopy(registry)
  if kind=='root_unknown':reg['extra']='S5_PRIVATE_SENTINEL'
  if kind=='issuer_unknown':reg['issuers'][0]['extra']='S5_PRIVATE_SENTINEL'
  if kind=='duplicate_pair':reg['issuers'].append(copy.deepcopy(entry))
  if kind=='duplicate_scope':reg['issuers'][0]['scopes'].append(scopes[0])
  if kind=='empty_issuers':reg['issuers']=[]
  if kind=='missing_key':reg['issuers'][0].pop('key_id')
  if kind=='invalid_interval':reg['issuers'][0]['expires_at']=entry['not_before']
  add('registry_'+kind,'registry_invalid',False,reg=reg)
 for field in registry:
  reg=copy.deepcopy(registry);reg.pop(field);add('registry_missing_root_'+field,'registry_invalid',False,reg=reg)
 for field in entry:
  reg=copy.deepcopy(registry);reg['issuers'][0].pop(field);add('registry_missing_entry_'+field,'registry_invalid',False,reg=reg)
 for field,value in [('issuer_id',''),('key_id','x'*129),('public_key','A'*42),('public_key','A'*44),('public_key','!'*43),('scopes',[]),('scopes',['']),('scopes',['x'*129]),('revoked','false')]:
  reg=copy.deepcopy(registry);reg['issuers'][0][field]=value;add('registry_shape_'+field+'_'+str(len(cases)),'registry_invalid',False,reg=reg)
 for total in [64,65]:
  reg=copy.deepcopy(registry);reg['issuers'][0]['scopes']=scopes+['synthetic-scope-'+str(i)for i in range(total-len(scopes))];add('registry_scope_count_'+str(total),'registry_boundary',total==64,reg=reg)
 for total in [1024,1025]:
  reg=copy.deepcopy(registry)
  for i in range(total-1):
   other=copy.deepcopy(entry);other['issuer_id']='synthetic-issuer-'+str(i);other['key_id']='synthetic-key-'+str(i);reg['issuers'].append(other)
  add('registry_issuer_count_'+str(total),'registry_boundary',total==1024,reg=reg)
 alternate=Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b'GENEZIS DEV02 OTHER PUBLIC TEST KEY').digest());payload_other=rfc8785.dumps({k:v for k,v in document.items()if k!='signature'});add('signature_other_real_key','signature',False,doc=dict(document,signature=b64(alternate.sign(payload_other))))
 for field,other in [('issuer_id','key_id'),('key_id','issuer_id')]:
  reg=copy.deepcopy(registry);duplicate=copy.deepcopy(entry);duplicate[other]='S5-distinct-other-id';reg['issuers'].append(duplicate);add('registry_duplicate_'+field+'_independent','registry_invalid',False,reg=reg)
 add('registry_duplicate_root','registry_invalid',False,reg=compact(registry)[:-1]+',"version":7}')
 add('registry_duplicate_decoded','registry_invalid',False,reg=compact(registry)[:-1]+',"versi\\u006fn":7}')
 add('document_duplicate_root','json',False,doc=raw[:-1]+',"version":1}')
 add('document_duplicate_decoded','json',False,doc=raw[:-1]+',"versi\\u006fn":1}')
 for bad in ['null','[]',raw+' {}',raw.replace('"version":1,','"version":NaN,',1)]:add('invalid_json_'+str(len(cases)),'json',False,doc=bad)
 alphabet='ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_'
 def bad_tail(s):return s[:-1]+alphabet[alphabet.index(s[-1])|1]
 for id,sig in [('truncated',document['signature'][:-1]),('padded',document['signature']+'=='),('bad_alphabet','!'+document['signature'][1:]),('noncanonical_tail',bad_tail(document['signature'])),('zero',b64(bytes(64)))]:
  add('signature_'+id,'signature',False,doc=dict(document,signature=sig))
 original=base64.urlsafe_b64decode(document['signature']+'==');order=2**252+27742317777372353535851937790883648493;high_s=original[:32]+(int.from_bytes(original[32:],'little')+order).to_bytes(32,'little');add('signature_noncanonical_scalar','signature',False,doc=dict(document,signature=b64(high_s)))
 add('tampered_signed_field','signature',False,doc=dict(document,authorization_id='S5_PRIVATE_SENTINEL'))
 reg=copy.deepcopy(registry);reg['issuers'][0]['public_key']=bad_tail(entry['public_key']);add('key_noncanonical_tail','signature',False,reg=reg)
 reg=copy.deepcopy(registry);reg['issuers'][0]['public_key']=b64(bytes([1])+bytes(31));add('strict_weak_identity_forgery','signature',False,doc=dict(document,signature=b64(bytes([1])+bytes(63))),reg=reg)
 # Date variants are re-signed, isolating static chronology from signature faults.
 for id,issued,expires,when,accept in [
 ('issued_boundary','2026-11-29T12:00:00Z','2026-11-30T12:00:00Z',now,True),
 ('future_issue','2026-11-29T12:00:00.0000000001Z','2026-11-30T12:00:00Z',now,False),
 ('expired_boundary','2026-11-28T12:00:00Z',now,now,False),
 ('zero_lifetime',now,now,now,False),('reversed_lifetime','2026-11-30T12:00:00Z',now,now,False),
 ('exact_7_days','2026-11-29T12:00:00Z','2026-12-06T12:00:00Z',now,True),
 ('over_7_days_subnano','2026-11-29T12:00:00Z','2026-12-06T12:00:00.0000000001Z',now,False),
 ('subnano_inside','2026-11-29T12:00:00.0000000001Z','2026-11-29T12:00:00.0000000003Z','2026-11-29T12:00:00.0000000002Z',True),
 ('subnano_before','2026-11-29T12:00:00.0000000001Z','2026-11-29T12:00:00.0000000003Z','2026-11-29T12:00:00.00000000009Z',False),
 ('subnano_expiry','2026-11-29T12:00:00.0000000001Z','2026-11-29T12:00:00.0000000003Z','2026-11-29T12:00:00.0000000003Z',False),
 ('invalid_calendar','2026-02-30T12:00:00Z','2026-03-01T12:00:00Z',now,False),
 ('offset_not_utc','2026-11-29T12:00:00+00:00','2026-11-30T12:00:00Z',now,False)]:
  add('time_'+id,'time',accept,doc=sign(dict(document,issued_at=issued,expires_at=expires)),time=when)
 for id,field,value,accept in [('not_yet','not_before','2026-11-29T12:00:00.0000000001Z',False),('start_equal','not_before',now,True),('expiry_equal','expires_at',now,False),('subnano_valid','expires_at','2026-11-29T12:00:00.0000000001Z',True)]:
  reg=copy.deepcopy(registry);reg['issuers'][0][field]=value;add('key_time_'+id,'time',accept,reg=reg)
 for invalid in ['2026-02-30T00:00:00Z','2026-11-29T12:00:00+00:00','not-a-date']:add('now_invalid_'+invalid,'time',False,time=invalid)
 add('no_64k_document_cap','no_cap',True,doc=raw+' '*70000)
 add('no_64k_registry_cap','no_cap',True,reg=compact(registry)+' '*70000)
 payload=rfc8785.dumps({k:v for k,v in document.items()if k!='signature'});signature=base64.urlsafe_b64decode(document['signature']+'==')
 with tempfile.TemporaryDirectory(prefix='dev02-independent-')as temp:
  t=Path(temp);(t/'public.der').write_bytes(key.public_key().public_bytes(Encoding.DER,PublicFormat.SubjectPublicKeyInfo));(t/'payload').write_bytes(payload);(t/'signature').write_bytes(signature)
  argv=['openssl','pkeyutl','-verify','-pubin','-inkey',str(t/'public.der'),'-keyform','DER','-rawin','-in',str(t/'payload'),'-sigfile',str(t/'signature')];verified=subprocess.run(argv,capture_output=True);assert verified.returncode==0
  oracle={'argv':[s.replace(str(t),'$SCRATCH')for s in argv],'exit':verified.returncode,'stdout':verified.stdout.decode(),'stderr':verified.stderr.decode()}
 files={'authorization.json':json.dumps(document,ensure_ascii=False,indent=2).encode()+b'\n','registry.json':json.dumps(registry,ensure_ascii=False,indent=2).encode()+b'\n','expected.json':json.dumps(expected,ensure_ascii=False,indent=2).encode()+b'\n','canonical_payload.json':payload,'vectors.json':json.dumps(cases,ensure_ascii=False,indent=2).encode()+b'\n'}
 for name,data in files.items():(out/name).write_bytes(data)
 provenance={'purpose':'PUBLIC SYNTHETIC TEST ONLY. Seed publicly derivable, never a deployment trust root. No real release approval or provisioning.', 'seed_derivation':'SHA256(UTF8("GENEZIS DEV-02 S5 PUBLIC SYNTHETIC TEST SEED - NEVER TRUST"))','source_context':'e9c410e2e59bb1272b1ad9c34f4601832aba1a1b','canonicalizer':'Python rfc8785 '+importlib.metadata.version('rfc8785'),'signer':'Python cryptography '+cryptography.__version__+' Ed25519','openssl_version':subprocess.check_output(['openssl','version']).decode().strip(),'independent_primary_verification':oracle,'canonical_payload_sha256':digest(payload),'signature_base64url':document['signature'],'public_key_base64url':entry['public_key'],'scope_context':expected,'files':{n:digest(d)for n,d in files.items()},'case_count':len(cases),'signed_payload_count':len(signed_payloads),'generator_sha256':digest(Path(__file__).read_bytes()),'limits':'Context hashes are detached synthetic caller inputs, not proof of artifact/manifest/file/SQL verification. Noncanonical signatures/keys are deliberately malformed negative fixtures.'}
 (out/'provenance.json').write_text(json.dumps(provenance,ensure_ascii=False,indent=2)+'\n');print(json.dumps({'cases':len(cases),'payload_sha256':digest(payload),'independent_OpenSSL_exit':verified.returncode}))
if __name__=='__main__':main()
