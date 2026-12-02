// Finite independent re-audit probes. Public synthetic key, never deployment trust.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
const [out, fixtures, source] = process.argv.slice(2);
const sha = b => crypto.createHash('sha256').update(b).digest('hex');
const clone = v => JSON.parse(JSON.stringify(v));
const data = JSON.parse(fs.readFileSync(path.join(out,'leap_sources.json'),'utf8'));
const origin1900 = Date.UTC(1900,0,1), origin1970 = Date.UTC(1970,0,1);
const shift = (origin1970-origin1900)/1000;
const transitions = data.rows.slice(1).map((r,i)=>{
  if(r.tai_minus_utc!==11+i)throw new Error('non-unit source transition');
  return r.ntp_seconds-shift;
});
const timeCode=fs.readFileSync(path.join(source,'crates/runtime/src/release_authorization/time.rs'),'utf8');
const array=timeCode.match(/const LEAP_TRANSITIONS[^=]*=\s*&\[([\s\S]*?)\];/)[1];
const actual=[...array.matchAll(/^\s*(\d+),/gm)].map(m=>Number(m[1]));
if(JSON.stringify(actual)!==JSON.stringify(transitions))throw new Error('Rust history differs from NIST');
const master=JSON.parse(fs.readFileSync(path.join(fixtures,'cases.jsonl'),'utf8').split('\n')[0]);
const document=JSON.parse(master.document),registry=JSON.parse(master.registry),expected=master.expected;
const label='GENEZIS DEV02 R1 AUDITOR PUBLIC SYNTHETIC SEED 2026-11-30 NEVER TRUST';
const seed=crypto.createHash('sha256').update(label).digest();
const key=crypto.createPrivateKey({key:Buffer.concat([Buffer.from('302e020100300506032b657004220420','hex'),seed]),format:'der',type:'pkcs8'});
const pub=crypto.createPublicKey(key);
registry.issuers[0].public_key=pub.export({format:'der',type:'spki'}).subarray(-32).toString('base64url');
registry.issuers[0].not_before='1970-01-01T00:00:00Z';
registry.issuers[0].expires_at='2031-01-01T00:00:00Z';
function canonical(v){return Buffer.from('{'+Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+JSON.stringify(v[k])).join(',')+'}');}
let signatures=0;
function signed(v){
 const d=clone(v);delete d.signature;
 const b=canonical(d),s=crypto.sign(null,b,key);
 if(!crypto.verify(null,b,pub,s))throw new Error('independent signature oracle');
 signatures++;return {...d,signature:s.toString('base64url')};
}
const utc=t=>new Date(t*1000).toISOString().replace('.000Z','Z');
const fraction=(s,f)=>s.slice(0,-1)+'.'+f+'Z';
const tiny='0'.repeat(127)+'1';
const cases=[];
function add(id,group,expect,issued,expires,now,r=registry){
 cases.push({id,group,expect,document:JSON.stringify(signed({...document,issued_at:issued,expires_at:expires})),registry:JSON.stringify(r),expected,now});
}
for(const t of transitions){
 const date=utc(t-1).slice(0,10), leap=date+'T23:59:60Z';
 add('valid_'+date,'all_known_insertions','ACCEPT',utc(t-1),utc(t+1),leap);
 add('exact_limit_'+date,'all_known_limits','ACCEPT',utc(t-604800),leap,utc(t-604799));
 add('fraction_over_limit_'+date,'all_known_limits','InvalidDocument',utc(t-604800),fraction(leap,tiny),utc(t-604799));
}
for(const t of [transitions[0],transitions[15],transitions.at(-1)]){
 const date=utc(t-1).slice(0,10),leap=date+'T23:59:60Z';
 add('future_at_preceding_second_'+date,'half_open','AuthorizationNotCurrent',leap,utc(t+1),fraction(utc(t-1),'9'.repeat(128)));
 const start=clone(registry);start.issuers[0].not_before=leap;
 add('key_start_equal_leap_'+date,'half_open','ACCEPT',utc(t-1),utc(t+1),leap,start);
 const end=clone(registry);end.issuers[0].expires_at=leap;
 add('key_end_equal_leap_'+date,'half_open','KeyNotCurrent',utc(t-1),utc(t+1),leap,end);
 add('inside_leap_fraction_'+date,'half_open','ACCEPT',leap,utc(t),fraction(leap,'9'.repeat(128)));
 add('lifetime_starting_in_leap_exact_'+date,'leap_start','ACCEPT',leap,utc(t+604799),leap);
 add('lifetime_starting_in_leap_over_'+date,'leap_start','InvalidDocument',leap,fraction(utc(t+604799),tiny),leap);
}
for(const invalid of ['2017-12-31T23:59:60Z','1991-06-30T23:59:60Z','2016-12-31T22:59:60Z','2016-12-31T23:58:60Z','2016-12-30T23:59:60Z','2026-12-31T23:59:60Z']){
 const next=Date.parse(invalid.replace(':60Z',':59Z'))/1000+1;
 add('invalid_'+invalid,'unknown_or_misplaced','InvalidDocument',invalid,utc(next+1),utc(next));
}
add('leap_fraction_equal_with_padding','fraction_exact','ACCEPT','2016-12-31T23:59:60.1Z','2017-01-01T00:00:00Z','2016-12-31T23:59:60.1000000000000000000000000000Z');
if(cases.length!==106)throw new Error('missing finite cases');
const bytes=cases.map(c=>JSON.stringify(c)).join('\n')+'\n';
fs.writeFileSync(path.join(out,'cases.jsonl'),bytes);
const first=JSON.parse(cases[0].document),sig=first.signature;delete first.signature;
fs.writeFileSync(path.join(out,'canonical_payload.json'),canonical(first));
fs.writeFileSync(path.join(out,'signature.bin'),Buffer.from(sig,'base64url'));
fs.writeFileSync(path.join(out,'public.der'),pub.export({format:'der',type:'spki'}));
const provenance={purpose:'PUBLIC SYNTHETIC REAUDIT DATA ONLY',seed_derivation:'SHA256(UTF8('+JSON.stringify(label)+'))',node:process.version,openssl:process.versions.openssl,cases:cases.length,signed_documents:signatures,source_dataset_sha256:sha(fs.readFileSync(path.join(out,'leap_sources.json'))),rust_table_matches_nist:true,transitions:transitions.length,master_fixture_sha256:sha(fs.readFileSync(path.join(fixtures,'cases.jsonl'))),generator_sha256:sha(fs.readFileSync(new URL(import.meta.url))),cases_sha256:sha(Buffer.from(bytes)),canonical_payload_sha256:sha(canonical(first)),public_key_base64url:registry.issuers[0].public_key,fraction_test_digits:128,limits:'Finite known positive leap table only; no runtime UTC provider/provisioning/artifact approval; test truth from NIST dates and elapsed second definitions, not the candidate parser.'};
fs.writeFileSync(path.join(out,'provenance.json'),JSON.stringify(provenance,null,2)+'\n');
console.log(JSON.stringify({cases:cases.length,table_entries:transitions.length,table_matches_nist:true}));
