"""Independent frozen-D2 config and filesystem vectors. Never print secret values."""
import copy,hashlib,json
from pathlib import Path
ROOT=Path(__file__).resolve().parents[4]
OUT=Path(__file__).resolve().parent
sha=lambda b:hashlib.sha256(b).hexdigest()
raw_schema=(ROOT/'docs/d2/v2/schemas/deployment-config.schema.json').read_bytes()
schema=json.loads(raw_schema)
raw_base=(ROOT/'crates/runtime/src/config/fixtures/synthetic.json').read_bytes()
base=json.loads(raw_base)
base['secrets_root']='/run/genezis-s5/secrets'
for k,v in base.items():
 if k.endswith('_ref'):base[k]='file:///'+k.removesuffix('_ref')+'?version=1'
base['assets_dir']='/opt/genezis-s5/assets';base['migration_dir']='/opt/genezis-s5/migrations'
wire=lambda v:json.dumps(v,ensure_ascii=False,sort_keys=True,separators=(',',':'))
rows=[]
def case(id,group,accept,doc=None,raw=None,meaning=''):
 b=raw if raw is not None else wire(doc if doc is not None else base).encode()
 rows.append({'id':id,'group':group,'expected_static_accept':accept,'input_hex':b.hex(),'meaning':meaning})
case('A_synthetic','A',True)
for mode in ['ingress','worker','all']:
 d=copy.deepcopy(base);d['process_mode']=mode;case('A_mode_'+mode,'A',True,d)
explicit=copy.deepcopy(base)
for k,v in schema['properties'].items():
 if 'default'in v:explicit[k]=v['default']
case('B_explicit_defaults','B',True,explicit)
for k in schema['required']:
 d=copy.deepcopy(base);d.pop(k);case('C_missing_'+k,'C',False,d)
for k,v in [('unknown',1),('database_password','DEV06_S5_PRIVATE_STATIC_SENTINEL'),('process_mode','invalid'),('config_version','1'),('audit_required',False),('queue_per_tenant',0),('health_bind','0.0.0.0:8081')]:
 d=copy.deepcopy(base);d[k]=v;case('C_bad_'+k,'C',False,d)
for id,b in [('invalid_utf8',b'\xff'),('root_array',b'[]'),('root_null',b'null'),('root_boolean',b'true'),('comments',b'/*synthetic*/{}'),('trailing',wire(base).encode()+b'{}')]:case('C_'+id,'C',False,raw=b)
s=wire(base)
for name,encoded in [('duplicate_plain','deployment_id'),('duplicate_decoded','deployment_'+chr(92)+'u0069d')]:
 b=(s[:-1]+',"'+encoded+'":"synthetic-deployment"}').encode();case('C_'+name,'C',False,raw=b)
for size,accept in [(65535,True),(65536,True),(65537,False)]:
 b=wire(base).encode();case('D_size_'+str(size),'D',accept,raw=b+b' '*(size-len(b)))
for field in ['config_version','op_session_hash_key_version','session_credential_hash_key_version']:
 for label,tok,ok in [('u64_max','18446744073709551615',True),('u64_over','18446744073709551616',True),('exact_decimal','184467440737095516160.0e-1',True),('huge_exponent','1e1000000',True),('zero','0',False),('negative','-1',False),('fraction','1.00000000000000000001',False),('quoted','"1"',False)]:
  needle='"'+field+'":1';assert s.count(needle)==1;case('D_'+field+'_'+label,'D',ok,raw=s.replace(needle,'"'+field+'":'+tok,1).encode())
for field in ['ingress_bind','op_bind']:
 for v in ['invalid:99999','/tmp/not-listener']:
  d=copy.deepcopy(base);d[field]=v;case('E_bad_'+field+'_'+str(len(rows)),'E',False,d)
pilot=copy.deepcopy(base);pilot.update(environment='pilot',provider_id='S5-synthetic-provider',operator_id='S5-synthetic-operator',public_origin='https://app.example.invalid',allowed_browser_origins=['https://app.example.invalid'],webauthn_rp_id='app.example.invalid',tls_certificate_ref='file:///tls_certificate?version=1',tls_key_ref='file:///tls_key?version=1')
case('F_pilot_shape_only','F',True,pilot,meaning='Static shape only. Never production authority, pilot launch or READY.')
for field in ['provider_id','operator_id','tls_certificate_ref','tls_key_ref']:
 d=copy.deepcopy(pilot);d.pop(field);case('F_missing_'+field,'F',False,d)
d=copy.deepcopy(base);d['external_effects_enabled']=True;case('F_synthetic_effects','F',False,d)
d=copy.deepcopy(pilot);d['public_origin']='http://app.example.invalid';case('F_pilot_http','F',False,d)
for ref in ['file:///key?version=1','file:///KEY_0-9?version=18446744073709551616']:
 d=copy.deepcopy(base);d['database_ref']=ref;case('G_static_ref_'+str(len(rows)),'G',True,d)
for ref in ['file:///a/b?version=1','file:///x?version=0','file:///x?version=01','file:///x?version=1e2','file://host/x?version=1','file:///x%2Fy?version=1','file:///x?version=1&version=2','file:///x?version=1#fragment','file:///../x?version=1','file:///x?version=1&latest=true']:
 d=copy.deepcopy(base);d['database_ref']=ref;case('H_static_bad_ref_'+str(len(rows)),'H',False,d)
d=copy.deepcopy(base);d['recovery_profile_ref']='file:///recovery/profile?version=1';d['recovery_policy_ref']='file:///recovery/policy?version=1';case('G_recovery_hierarchy','G',True,d)
(OUT/'synthetic.json').write_text(json.dumps(base,indent=2)+'\n')
(OUT/'pilot-shape.json').write_text(json.dumps(pilot,indent=2)+'\n')
(OUT/'config_cases.json').write_text(json.dumps(rows,indent=2)+'\n')
hot={'queue_per_tenant','worker_concurrency','ingress_max_bytes','log_level'};fixed={'audit_required','operations_profile'}
classification={k:('HOT'if k in hot else'FIXED'if k in fixed else'CAS'if k=='config_version'else'STATIC')for k in schema['properties']};assert len(classification)==52
(OUT/'classification.json').write_text(json.dumps(classification,indent=2)+'\n')
fs=[]
def secret(id,accept,**kwargs):fs.append({'id':id,'expected_resolve':accept,**kwargs})
secret('G_regular_0600',True,kind='file',uid=10001,mode='0600',body_utf8='DEV06_S5_PRIVATE_VALUE_ALPHA')
secret('G_one_lf',True,kind='file',uid=10001,mode='0600',body_utf8='DEV06_S5_PRIVATE_VALUE_ALPHA\n',normalization='remove_one_terminal_lf')
secret('G_double_lf',True,kind='file',uid=10001,mode='0600',body_utf8='DEV06_S5_PRIVATE_VALUE_ALPHA\n\n',normalization='remove_one_terminal_lf_only')
secret('G_preserve_spaces',True,kind='file',uid=10001,mode='0600',body_utf8=' DEV06_S5_PRIVATE_VALUE_ALPHA ',normalization='preserve_spaces')
secret('G_empty_utf8',True,kind='file',uid=10001,mode='0600',body_utf8='',meaning='No unapproved minimum; downstream consumers may reject an empty credential.')
for size,accept in [(8191,True),(8192,True),(8193,False)]:secret('H_size_'+str(size),accept,kind='file',uid=10001,mode='0600',repeat_byte=120,bytes=size)
for mode in ['0640','0604','0666','0400','0700']:secret('H_mode_'+mode,False,kind='file',uid=10001,mode=mode,body_utf8='DEV06_S5_PRIVATE_VALUE_ALPHA')
secret('H_owner_root',False,kind='file',uid=0,mode='0600',body_utf8='DEV06_S5_PRIVATE_VALUE_ALPHA')
for kind in ['directory','fifo','socket','final_symlink','intermediate_symlink','outside_symlink','mount_crossing','missing']:
 secret('H_'+kind,False,kind=kind,uid=10001,mode='0600',body_utf8='DEV06_S5_PRIVATE_VALUE_ALPHA')
secret('H_invalid_utf8',False,kind='file',uid=10001,mode='0600',body_hex='fffe')
(OUT/'secret_cases.json').write_text(json.dumps(fs,indent=2)+'\n')
provenance={'base':'9faa5a302d0565a30c634a0612ebbe4a145cdcdd','schema_sha256':sha(raw_schema),'accepted_static_fixture_sha256':sha(raw_base),'generator_sha256':sha(Path(__file__).read_bytes()),'config_cases':len(rows),'secret_cases':len(fs),'secret_policy':'Original synthetic fixture contents are public test inputs. Resolved values, copies or hashes are never output as evidence.','expectations':'Frozen BUILD_RUN_CONFIG4/9 and deployment-config schema, independent of product verdicts.'}
(OUT/'provenance.json').write_text(json.dumps(provenance,indent=2)+'\n')
print(json.dumps({'config_cases':len(rows),'secret_cases':len(fs),'classification_fields':len(classification)}))
