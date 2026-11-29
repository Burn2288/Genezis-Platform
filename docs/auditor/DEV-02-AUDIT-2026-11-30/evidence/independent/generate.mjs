// Public synthetic audit fixtures. No production key or authority is present.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const out = process.argv[2];
const sourceFixtures = process.argv[3];
const hash = b => crypto.createHash('sha256').update(b).digest('hex');
const seedLabel = 'GENEZIS DEV02 AUDITOR PUBLIC SYNTHETIC SEED 2026-11-30 NEVER TRUST';
const seed = crypto.createHash('sha256').update(seedLabel).digest();
const privateKey = crypto.createPrivateKey({key:Buffer.concat([Buffer.from('302e020100300506032b657004220420','hex'),seed]),format:'der',type:'pkcs8'});
const publicKey = crypto.createPublicKey(privateKey);
const publicBytes = publicKey.export({format:'der',type:'spki'}).subarray(-32);
const cp = v => JSON.parse(JSON.stringify(v));
// This authorization schema is a flat object of strings and safe integers.
// ECMAScript primitive serialization plus UTF-16 property sorting implements JCS here.
function canonical(v) {
  for (const x of Object.values(v)) {
    if (typeof x !== 'string' && !(typeof x === 'number' && Number.isSafeInteger(x))) throw new Error('outside flat authorization canonicalization domain');
  }
  return Buffer.from('{'+Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+JSON.stringify(v[k])).join(',')+'}');
}
let signed = 0;
function sign(v) {
  const d=cp(v); delete d.signature;
  const bytes=canonical(d), signature=crypto.sign(null,bytes,privateKey);
  if(!crypto.verify(null,bytes,publicKey,signature)) throw new Error('independent signature failed');
  signed++;
  return {...d,signature:signature.toString('base64url')};
}
const expected={deployment_id:'audit Δ e\u0301',channel:'canary-😀',release_id:'audit-release',source_commit:'26e8928fe4932e0106ac1d029ed48d13c5ab0e4e',source_tree:'718c80eb70c343ee029965d7a4042670ef0d5782',release_manifest_sha256:hash(Buffer.from('AUDITOR SYNTHETIC MANIFEST CONTEXT')),migration_plan_sha256:hash(Buffer.from('AUDITOR SYNTHETIC PLAN CONTEXT')),phase0_checksum:hash(Buffer.from('AUDITOR SYNTHETIC PHASE0 BYTES NOT SQL')),migration_from:0,migration_target:1};
const entry={issuer_id:'auditor-synthetic-issuer',key_id:'auditor-synthetic-key',algorithm:'Ed25519',public_key:publicBytes.toString('base64url'),scopes:['ReleaseSigner','deployment-sha256:'+hash(Buffer.from(expected.deployment_id)),'release-channel-sha256:'+hash(Buffer.from(expected.channel))],not_before:'2026-11-01T00:00:00Z',expires_at:'2027-01-01T00:00:00Z',revoked:false};
const registry={version:7,issuers:[entry]};
const document=sign({...expected,version:1,issuer_id:entry.issuer_id,key_id:entry.key_id,trust_registry_version:7,issued_at:'2026-11-29T11:00:00Z',expires_at:'2026-11-30T11:00:00Z',record_type:'ReleaseAuthorization',authorization_id:'audit-public-authorization'});
const now='2026-11-29T12:00:00Z', cases=[];
function add(id,group,expect,opts={}) {
 const d=opts.document===undefined?document:opts.document,r=opts.registry===undefined?registry:opts.registry;
 cases.push({id,group,expect,document:typeof d==='string'?d:JSON.stringify(d),registry:r===null?null:typeof r==='string'?r:JSON.stringify(r),expected:opts.expected===undefined?expected:opts.expected,now:opts.now===undefined?now:opts.now});
}
add('independent_node_signature','positive','ACCEPT');
add('wire_order_and_whitespace','canonical','ACCEPT',{document:JSON.stringify(Object.fromEntries(Object.entries(document).reverse()),null,4)});
const controls=sign({...document,authorization_id:'\u0000\b\t\n\f\r"\\/\u001f é 😀 \u2028\u2029'});
add('jcs_all_control_escapes_and_unicode','canonical','ACCEPT',{document:controls});
add('escaped_strings_same_signature','canonical','ACCEPT',{document:JSON.stringify(controls).replaceAll('é','\\u00E9').replaceAll('😀','\\uD83D\\uDE00').replaceAll('/','\\/').replace('\\u001f','\\u001F')});
for(const [field,v] of Object.entries(expected)) {
 const e=cp(expected);e[field]=typeof v==='number'?v+1:field.includes('sha256')||field==='phase0_checksum'?'f'.repeat(64):field.startsWith('source_')?'f'.repeat(40):v+'x';
 add('expected_'+field,'binding','ContextMismatch',{expected:e});
}
for(const field of ['authorization_id','issued_at','expires_at','trust_registry_version']) {
 const d=cp(document);d[field]=field==='authorization_id'?'AUDITOR_PRIVATE_SENTINEL':field==='issued_at'?'2026-11-29T10:59:59Z':field==='expires_at'?'2026-11-30T10:59:59Z':6;
 add('tamper_'+field,'signature','InvalidSignature',{document:d});
}
add('missing_registry','trust','MissingRegistry',{registry:null});
add('missing_expected','trust','MissingExpected',{expected:null});
add('uncertain_time','time','UncertainTime',{now:null});
for(const token of ['7','7.000','70e-1','0.007e3','18446744073709551615','18446744073709551616','184467440737095516160e-1','1e'+ '9'.repeat(800)]) add('registry_exact_'+token.slice(0,30),'revision','ACCEPT',{registry:JSON.stringify(registry).replace('"version":7','"version":'+token)});
add('registry_six_below_seven','revision','RegistryVersionTooOld',{registry:{...registry,version:6}});
for(const token of ['6.9999999999999999999999','0','-0','"7"','{"$serde_json::private::Number":"7"}']) add('registry_invalid_'+token,'revision','InvalidRegistry',{registry:JSON.stringify(registry).replace('"version":7','"version":'+token)});
for(const field of ['version','trust_registry_version','migration_from','migration_target']) {
 for(const token of ['9007199254740992',String(document[field])+'.0',String(document[field])+'e0','"'+document[field]+'"']) {
  add('signed_token_'+field+'_'+token,'numbers','InvalidDocument',{document:JSON.stringify(document).replace('"'+field+'":'+document[field],'"'+field+'":'+token)});
 }
}
const max=Number.MAX_SAFE_INTEGER, maxe={...expected,migration_from:max,migration_target:max};
add('safe_integer_maximum','numbers','ACCEPT',{document:sign({...document,...maxe,trust_registry_version:max}),registry:{...registry,version:max},expected:maxe});
for(const [field,token] of [['issuer_id','issuer_\\u0069d'],['key_id','key_\\u0069d'],['version','versi\\u006fn'],['signature','signa\\u0074ure']]) {
 add('duplicate_decoded_'+field,'closed_json','InvalidDocument',{document:JSON.stringify(document).slice(0,-1)+',"'+token+'":'+JSON.stringify(document[field])+'}'});
}
for(const field of ['issuer_id','key_id']) {
 const r=cp(registry),other=cp(entry);other[field==='issuer_id'?'key_id':'issuer_id']='other-distinct-id';r.issuers.push(other);
 add('registry_duplicate_'+field,'identity','InvalidRegistry',{registry:r});
}
const two=cp(registry);two.issuers.push({...entry,issuer_id:'second-issuer',key_id:'second-key'});
add('two_unique_pairs','identity','ACCEPT',{registry:two});
add('crossed_issuer_key_pair','identity','UnknownIssuer',{registry:two,document:sign({...document,issuer_id:'second-issuer'})});
add('refreshed_registry_accepts','revocation','ACCEPT',{registry:{...registry,version:8}});
const revoked=cp(registry);revoked.version=9;revoked.issuers[0].revoked=true;
add('refreshed_registry_revoked_same_document','revocation','KeyNotCurrent',{registry:revoked});
for(const scope of entry.scopes) {const r=cp(registry);r.issuers[0].scopes=r.issuers[0].scopes.filter(x=>x!==scope);add('missing_scope_'+scope.split(':')[0],'scope','ScopeMismatch',{registry:r});}
const normalized=cp(registry);normalized.issuers[0].scopes[1]='deployment-sha256:'+hash(Buffer.from(expected.deployment_id.normalize('NFC')));
add('normalization_is_not_authority','scope','ScopeMismatch',{registry:normalized});
add('embedded_trust_cannot_self_approve','trust','InvalidDocument',{document:sign({...document,public_key:entry.public_key})});
for(const field of ['issued_at','expires_at']) {
 const value=field==='issued_at'?'2026-11-29T11:00:60Z':'2026-11-30T11:00:60Z';
 add('invalid_leap_'+field,'invalid_leap','InvalidDocument',{document:sign({...document,[field]:value})});
}
add('invalid_leap_known_utc','invalid_leap','InvalidTime',{now:'2026-11-29T12:00:60Z'});
for(const field of ['not_before','expires_at']) {
 const r=cp(registry);r.issuers[0][field]=field==='not_before'?'2026-11-01T00:00:60Z':'2026-12-31T12:00:60Z';
 add('invalid_leap_key_'+field,'invalid_leap','InvalidRegistry',{registry:r});
}
const nano='000000000000000000000000000001';
add('issued_exact_boundary','time','ACCEPT',{document:sign({...document,issued_at:now})});
add('expiry_exact_boundary','time','AuthorizationNotCurrent',{document:sign({...document,expires_at:now})});
add('future_subnano','time','AuthorizationNotCurrent',{document:sign({...document,issued_at:'2026-11-29T12:00:00.'+nano+'Z'})});
add('seven_day_exact','time','ACCEPT',{document:sign({...document,issued_at:now,expires_at:'2026-12-06T12:00:00Z'})});
add('seven_day_plus_subnano','time','InvalidDocument',{document:sign({...document,issued_at:now,expires_at:'2026-12-06T12:00:00.'+nano+'Z'})});
add('fraction_trailing_zero_equality','time','ACCEPT',{document:sign({...document,issued_at:'2026-11-29T12:00:00.100000Z'}),now:'2026-11-29T12:00:00.1Z'});
add('invalid_calendar_date','time','InvalidDocument',{document:sign({...document,issued_at:'2026-11-31T11:00:00Z'})});
add('invalid_utc_offset','time','InvalidTime',{now:'2026-11-29T12:00:00+00:00'});
add('lowercase_t_valid','time','ACCEPT',{document:sign({...document,issued_at:'2026-11-29t11:00:00Z'})});
add('lowercase_z_invalid_by_schema','time','InvalidDocument',{document:sign({...document,issued_at:'2026-11-29T11:00:00z'})});
const sr=cp(registry);sr.issuers[0].not_before='1990-01-01T00:00:00Z';sr.issuers[0].expires_at='1991-12-31T00:00:00Z';
add('rfc3339_known_1990_leap_second','time','ACCEPT',{registry:sr,document:sign({...document,issued_at:'1990-12-31T23:59:60Z',expires_at:'1991-01-01T00:00:01Z'}),now:'1991-01-01T00:00:00Z'});
// A real leap second is elapsed time: 23:59:59 -> 00:00:00 spans two seconds.
// 1990-12-25T00:00:00Z -> 1991-01-01T00:00:00Z spans 604801 SI seconds.
add('known_leap_interval_exceeds_7_days','leap_lifetime','InvalidDocument',{registry:sr,document:sign({...document,issued_at:'1990-12-25T00:00:00Z',expires_at:'1991-01-01T00:00:00Z'}),now:'1990-12-25T00:00:01Z'});
add('known_leap_lifetime_exact_604800','leap_lifetime','ACCEPT',{registry:sr,document:sign({...document,issued_at:'1990-12-25T00:00:00Z',expires_at:'1990-12-31T23:59:60Z'}),now:'1990-12-25T00:00:01Z'});
add('known_leap_lifetime_over_by_subnano','leap_lifetime','InvalidDocument',{registry:sr,document:sign({...document,issued_at:'1990-12-25T00:00:00Z',expires_at:'1990-12-31T23:59:60.0000000001Z'}),now:'1990-12-25T00:00:01Z'});

const golden=JSON.parse(fs.readFileSync(path.join(sourceFixtures,'authorization.json'),'utf8'));delete golden.signature;
const goldenMatch=canonical(golden).equals(fs.readFileSync(path.join(sourceFixtures,'canonical_payload.json')));
if(!goldenMatch)throw new Error('engineer canonical golden differs from independent ECMAScript serialization');
fs.mkdirSync(out,{recursive:true});
fs.writeFileSync(path.join(out,'cases.jsonl'),cases.map(x=>JSON.stringify(x)).join('\n')+'\n');
const payload=cp(document);delete payload.signature;
fs.writeFileSync(path.join(out,'canonical_payload.json'),canonical(payload));
fs.writeFileSync(path.join(out,'public.der'),publicKey.export({format:'der',type:'spki'}));
fs.writeFileSync(path.join(out,'signature.bin'),Buffer.from(document.signature,'base64url'));
fs.writeFileSync(path.join(out,'provenance.json'),JSON.stringify({purpose:'PUBLIC SYNTHETIC AUDITOR TESTS ONLY',seed_derivation:'SHA256(UTF8('+JSON.stringify(seedLabel)+'))',node:process.version,openssl:process.versions.openssl,canonicalizer:'independent ECMAScript flat string/safe-integer object JCS',existing_golden_payload_equal:goldenMatch,cases:cases.length,signed_payloads:signed,public_key_base64url:entry.public_key,canonical_payload_sha256:hash(canonical(payload)),cases_sha256:hash(fs.readFileSync(path.join(out,'cases.jsonl'))),generator_sha256:hash(fs.readFileSync(new URL(import.meta.url)))},null,2)+'\n');
console.log(JSON.stringify({cases:cases.length,signed_payloads:signed,existing_golden_payload_equal:goldenMatch}));
