// Wave3 external provider boundary, not a Core authority/session adapter.
// Node22.14 builtins only. Never log tokens, JWTs, request bodies or headers.
import fs from 'node:fs';
import http from 'node:http';
import https from 'node:https';
import crypto from 'node:crypto';
import {pathToFileURL} from 'node:url';
export function readPrivateBytes(path) {
 const m=fs.lstatSync(path);if(!m.isFile()||m.isSymbolicLink()||m.uid!==10001||(m.mode&0o7777)!==0o600||m.size>262144)throw Error('FIXTURE_PRIVATE_INPUT_INVALID');
 return fs.readFileSync(path);
}
export function readPrivateJson(path) {return JSON.parse(readPrivateBytes(path).toString('utf8'));
}
function privateWrite(path,value){const fd=fs.openSync(path,'wx',0o600);try{fs.writeFileSync(fd,JSON.stringify(value)+'\n');fs.fsyncSync(fd);if(process.getuid()===0)fs.fchownSync(fd,10001,10001);}finally{fs.closeSync(fd);}}
export function signProviderAssertion(config,nonce,options={}) {
 if(typeof nonce!=='string'||!/^[A-Za-z0-9_-]{43}$/.test(nonce)||(Buffer.from(nonce,'base64url').length!==32||Buffer.from(nonce,'base64url').toString('base64url')!==nonce))throw Error('FIXTURE_NONCE_INVALID');
 const key=crypto.createPrivateKey(readPrivateBytes(config.oidc.private_key));if(key.asymmetricKeyType!=='rsa'||key.asymmetricKeyDetails.modulusLength<2048)throw Error('FIXTURE_RSA_INVALID');
 const now=Math.floor(Date.now()/1000),id=Number(config.oidc.user_id);
 if(!Number.isSafeInteger(id)||id<=0)throw Error('FIXTURE_USER_ID_INVALID');
 const body={iss:'https://oauth.telegram.org',aud:options.audience??config.oidc.client_id,sub:`synthetic-oidc-${id}`,id,nonce:options.nonce??nonce,iat:now-(options.expired?600:0),exp:now+(options.expired?-1:300)};
 const encode=v=>Buffer.from(JSON.stringify(v)).toString('base64url');
 const input=encode({alg:'RS256',kid:config.oidc.key_id,typ:'JWT'})+'.'+encode(body);
 const signature=crypto.sign('RSA-SHA256',Buffer.from(input),key);if(options.bad_signature)signature[0]^=1;
 return input+'.'+signature.toString('base64url');
}
// Simulated Telegram WebApp wire proof only, never an authenticated Session.
export function signWebAppInitData(botToken,userId,options={}) {
 const id=Number(userId);if(!Number.isSafeInteger(id)||id<=0)throw Error('FIXTURE_USER_ID_INVALID');
 const fields={auth_date:String(options.auth_date??Math.floor(Date.now()/1000)),query_id:options.query_id??crypto.randomBytes(16).toString('hex'),user:JSON.stringify({id,first_name:'Synthetic'})};
 const check=Object.keys(fields).sort().map(k=>`${k}=${fields[k]}`).join('\n');
 const key=crypto.createHmac('sha256','WebAppData').update(botToken).digest();
 const hash=crypto.createHmac('sha256',key).update(check).digest('hex');
 return new URLSearchParams({...fields,hash}).toString();
}
async function body(req){let raw='';for await(const chunk of req){raw+=chunk;if(Buffer.byteLength(raw)>24576)throw Error('FIXTURE_BODY_LIMIT');}return req.headers['content-type']?.startsWith('application/json')?JSON.parse(raw||'{}'):Object.fromEntries(new URLSearchParams(raw));}
function json(res,status,value){res.writeHead(status,{'content-type':'application/json','cache-control':'no-store'});res.end(JSON.stringify(value));}
// Finite loopback HTTP client; raw credentials/results remain private memory or
// mode0600 files. No redirect, disabled TLS validation or external destination.
export async function requestJson(input) {
 const u=new URL(input.url);if(u.hostname!=='127.0.0.1'||!u.port||!['https:','http:'].includes(u.protocol)||u.username||u.password||u.hash)throw Error('FIXTURE_DESTINATION_INVALID');
 const bytes=input.body_text!==undefined?Buffer.from(input.body_text):input.body===undefined?null:Buffer.from(JSON.stringify(input.body));if(bytes&&bytes.length>65536)throw Error('FIXTURE_BODY_LIMIT');
 return new Promise((resolve,reject)=>{const q=(u.protocol==='https:'?https:http).request(u,{method:input.method??'GET',headers:input.headers??{},ca:u.protocol==='https:'?fs.readFileSync(input.ca_file):undefined,timeout:10000},r=>{let chunks=[],size=0;r.on('data',c=>{size+=c.length;if(size>2*1024*1024){r.destroy();reject(Error('FIXTURE_RESPONSE_LIMIT'));}else chunks.push(c);});r.on('error',()=>reject(Error('FIXTURE_RESPONSE_FAILED')));r.on('end',()=>{const text=Buffer.concat(chunks).toString('utf8');let body;try{body=JSON.parse(text);}catch{body=text;}resolve({status:r.statusCode,headers:r.headers,body});});});q.on('timeout',()=>q.destroy());q.on('error',()=>reject(Error('FIXTURE_REQUEST_FAILED')));if(bytes)q.write(bytes);q.end();});
}
export async function serve(config,readyPath){
 const counts={},modes=new Map();let sequence=0;
 const key=crypto.createPublicKey(readPrivateBytes(config.oidc.private_key));
 if(key.asymmetricKeyType!=='rsa'||key.asymmetricKeyDetails.modulusLength<2048)throw Error('FIXTURE_RSA_INVALID');
 const jwk=key.export({format:'jwk'});const jwks={keys:[{...jwk,kid:config.oidc.key_id,alg:'RS256',use:'sig'}]};
 const oidc=https.createServer({key:readPrivateBytes(config.tls.key),cert:fs.readFileSync(config.tls.cert)},async(req,res)=>{try{
  if(req.method==='GET'&&req.url==='/jwks'){counts.jwks=(counts.jwks??0)+1;return json(res,200,jwks);}
  // Explicit simulated SDK callback boundary. JWT exists only in private memory
  // and HTTPS response; it goes to the real backend for actual verification.
  if(req.method==='POST'&&req.url==='/__fixture/webapp'){const b=await body(req);if(![Number(config.oidc.user_id),Number(config.reviewer_user_id)].includes(Number(b.user_id)))throw Error();return json(res,200,{init_data:signWebAppInitData(config.bots[0].token,b.user_id,b.options??{})});}
  if(req.method==='POST'&&req.url==='/__fixture/oidc'){const b=await body(req);counts.oidc=(counts.oidc??0)+1;return json(res,200,{id_token:signProviderAssertion(config,b.nonce,b.options??{})});}
  if(config.core){
   if(config.core.host!=='127.0.0.1'||!Number.isInteger(config.core.port)||config.core.port<=0||config.core.port>65535||!req.url.startsWith('/'))throw Error();
   const upstream=http.request({hostname:'127.0.0.1',port:config.core.port,path:req.url,method:req.method,headers:{...req.headers,'x-forwarded-proto':'https'},timeout:10000},r=>{res.writeHead(r.statusCode,r.headers);r.pipe(res);});
   upstream.on('timeout',()=>upstream.destroy());upstream.on('error',()=>{if(!res.headersSent)json(res,502,{error:'FIXTURE_UPSTREAM_FAILED'});else res.destroy();});req.pipe(upstream);return;
  }
  return json(res,404,{error:'NOT_FOUND'});
 }catch{return json(res,400,{error:'FIXTURE_REQUEST_INVALID'});}});
 const bot=http.createServer(async(req,res)=>{try{
  if(req.method==='GET'&&req.url==='/__fixture/counts')return json(res,200,{...counts});
  if(req.method==='POST'&&req.url==='/__fixture/mode'){const b=await body(req);if(!['ok','definite_failure','ambiguous'].includes(b.mode))throw Error();modes.set(String(b.bot_id),b.mode);return json(res,200,{ok:true});}
  const match=/^\/bot([^/]+)\/([A-Za-z]+)$/.exec(req.url??'');if(!match)return json(res,404,{ok:false,error_code:404});
  const b=config.bots.find(b=>b.token===match[1]);if(!b)return json(res,401,{ok:false,error_code:401});
  const method=match[2];counts[method]=(counts[method]??0)+1;const input=await body(req);
  if(method==='getMe')return json(res,200,{ok:true,result:{id:b.id,is_bot:true,first_name:'Synthetic',username:b.username}});
  if(['getChat','getChatMember','sendMessage'].includes(method)&&String(input.chat_id??b.chat_id)!==String(b.chat_id))return json(res,400,{ok:false,error_code:400,description:'Synthetic chat not configured'});
  if(method==='getChat')return json(res,200,{ok:true,result:{id:Number(input.chat_id??b.chat_id),type:'supergroup',title:'Synthetic fixture'}});
  if(method==='getChatMember')return json(res,200,{ok:true,result:{status:b.rights===false?'member':'administrator',user:{id:b.id,is_bot:true,first_name:'Synthetic'},can_delete_messages:b.rights!==false,can_restrict_members:b.rights!==false,can_invite_users:b.rights!==false,can_post_messages:b.rights!==false,can_manage_chat:b.rights!==false,can_change_info:b.rights!==false,can_pin_messages:b.rights!==false,can_manage_topics:b.rights!==false}});
  if(method==='sendMessage'){const mode=modes.get(String(b.id))??'ok';if(mode==='ambiguous'){req.socket.destroy();return;}if(mode==='definite_failure')return json(res,403,{ok:false,error_code:403,description:'Synthetic definite refusal'});return json(res,200,{ok:true,result:{message_id:++sequence,date:Math.floor(Date.now()/1000),chat:{id:Number(input.chat_id),type:'supergroup'},text:'Synthetic fixture response'}});}
  return json(res,400,{ok:false,error_code:400,description:'Unsupported fixture method'});
 }catch{if(!res.headersSent)json(res,400,{ok:false,error_code:400});else res.destroy();}});
 const listen=s=>new Promise((resolve,reject)=>{s.once('error',reject);s.listen(0,'127.0.0.1',resolve);});
 await listen(oidc);try{await listen(bot);}catch(e){oidc.close();throw e;}
 privateWrite(readyPath,{schema:'LIVE_ACT_MOCK_READY_V1',gateway_url:`https://127.0.0.1:${oidc.address().port}`,oidc_url:`https://127.0.0.1:${oidc.address().port}`,jwks_url:`https://127.0.0.1:${oidc.address().port}/jwks`,bot_api_url:`http://127.0.0.1:${bot.address().port}`});
 return {close:()=>Promise.all([oidc,bot].map(s=>new Promise(resolve=>{s.closeAllConnections();s.close(resolve);}))),counts};
}
function sha(bytes){return crypto.createHash('sha256').update(bytes).digest('hex');}
function canonical(v){if(v===null||typeof v!=='object'){if(typeof v==='number'&&!Number.isSafeInteger(v))throw Error('FIXTURE_INEXACT_NUMBER');return JSON.stringify(v);}return Array.isArray(v)?'['+v.map(canonical).join(',')+']':'{'+Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+canonical(v[k])).join(',')+'}';}
function publicTree(root){const files=[];function visit(dir,prefix=''){for(const name of fs.readdirSync(dir).sort()){if(!/^[A-Za-z0-9._-]+$/.test(name))throw Error('FIXTURE_RELEASE_NAME_INVALID');const p=dir+'/'+name,m=fs.lstatSync(p);if(m.isSymbolicLink())throw Error('FIXTURE_RELEASE_SYMLINK');if(m.isDirectory())visit(p,prefix+name+'/');else if(m.isFile())files.push({path:prefix+name,bytes:fs.readFileSync(p)});else throw Error('FIXTURE_RELEASE_SPECIAL');}}visit(root);return files;}
// Declared synthetic release-signing trust only. Uses the actual already-built
// Core/web; it does not compile, install a principal or qualify a deployment.
export function buildSignedRelease(input){
 if(process.getuid()!==0)throw Error('FIXTURE_ROOT_NAMESPACE_PROVISIONER_REQUIRED');
 if(!/^[0-9a-f]{40}$/.test(input.source_commit)||!/^[0-9a-f]{40}$/.test(input.source_tree))throw Error('FIXTURE_SOURCE_INVALID');
 const root=input.root;if(fs.existsSync(root))throw Error('FIXTURE_RELEASE_EXISTS');fs.mkdirSync(root,{recursive:false,mode:0o755});
 const put=(name,bytes,mode=0o644)=>{fs.mkdirSync(root+'/'+name.split('/').slice(0,-1).join('/'),{recursive:true,mode:0o755});fs.writeFileSync(root+'/'+name,bytes,{flag:'wx',mode});};
 const core=fs.readFileSync(input.core);if(core.subarray(0,4).toString('hex')!=='7f454c46')throw Error('FIXTURE_REAL_CORE_REQUIRED');put('bin/genezis-core',core,0o755);
 for(const f of publicTree(input.web))put('web/'+f.path,f.bytes);
 const repo=input.repo;
 for(const [name,path] of [['phase0.sql',repo+'/migrations/phase0.sql'],['1_identity_session.sql',input.schema10],['2_mfa.sql',input.schema11],['3_identity_bootstrap.sql',repo+'/migrations/20261210_identity_bootstrap.sql']])put('migrations/'+name,fs.readFileSync(path));
 put('vendor-lock.json',fs.readFileSync(repo+'/apps/mini-app/vendor-lock.json'));
 put('sbom.json',canonical({kind:'FUNCTIONAL_TEST_PARTIAL_INVENTORY_NOT_RELEASE_SBOM_QUALIFICATION',source_commit:input.source_commit,components:[{name:'genezis-core',sha256:sha(core)}]}));
 put('LICENSES/fixture-scope.txt','Signed FUNCTIONAL_TEST inventory only; this disclosure is not license or production SBOM qualification. Original source licensing remains applicable.\n');
 const files=publicTree(root),assets=files.filter(f=>f.path.startsWith('web/assets/')).sort((a,b)=>a.path<b.path?-1:a.path>b.path?1:0);
 const manifest={release_id:input.release_id,source_commit:input.source_commit,source_tree:input.source_tree,backend_lock_sha256:sha(fs.readFileSync(repo+'/Cargo.lock')),frontend_lock_sha256:sha(fs.readFileSync(repo+'/apps/mini-app/package-lock.json')),assets_sha256:sha(Buffer.from(assets.map(f=>f.path.slice(4)+'\0'+sha(f.bytes)+'\n').join(''))),schema_min:1,schema_max:3,migration_target:3,target:'x86_64-unknown-linux-gnu',toolchain_revision:'BUILD-STACK-1',built_at:new Date(input.built_epoch*1000).toISOString(),files:files.filter(f=>f.path!=='vendor-lock.json').map(f=>({path:f.path,sha256:sha(f.bytes),bytes:f.bytes.length})),vendor_lock_sha256:sha(fs.readFileSync(root+'/vendor-lock.json')),phase0_checksum:sha(fs.readFileSync(root+'/migrations/phase0.sql')),op_auth_schema_version:1,recovery_schema_version:1};
 put('release.json',canonical(manifest));
 const plan={version:1,from_schema:2,migration_target:3,migrations:[{sequence:3,path:'migrations/3_identity_bootstrap.sql',sha256:sha(fs.readFileSync(root+'/migrations/3_identity_bootstrap.sql')),transactional:true}]};
 const pair=crypto.generateKeyPairSync('ed25519'),now=Date.now(),stamp=t=>new Date(t).toISOString();
 const registry={version:1,issuers:[{issuer_id:'liveact-release-signer',key_id:'liveact-release-k1',algorithm:'Ed25519',public_key:pair.publicKey.export({format:'jwk'}).x,scopes:['ReleaseSigner','deployment-sha256:'+sha(Buffer.from(input.deployment_id)),'release-channel-sha256:'+sha(Buffer.from(input.channel))],not_before:stamp(now-60000),expires_at:stamp(now+3600000),revoked:false}]};
 const auth={version:1,issuer_id:'liveact-release-signer',key_id:'liveact-release-k1',trust_registry_version:1,deployment_id:input.deployment_id,release_id:input.release_id,source_tree:input.source_tree,release_manifest_sha256:sha(Buffer.from(canonical(manifest))),migration_from:2,migration_target:3,migration_plan_sha256:sha(Buffer.from(canonical(plan))),phase0_checksum:manifest.phase0_checksum,issued_at:stamp(now-1000),expires_at:stamp(now+3600000),record_type:'ReleaseAuthorization',authorization_id:'liveact-signed-new-bootstrap',source_commit:input.source_commit,channel:input.channel};
 auth.signature=crypto.sign(null,Buffer.from(canonical(auth)),pair.privateKey).toString('base64url');
 // Outside release_root: registry/authorization are independently provisioned
 // initial inputs; root-owned readonly mount custody must be established by the
 // disposable parent, not inferred from these bytes or caller flags.
 privateWrite(input.authorization,auth);const registryFd=fs.openSync(input.registry,'wx',0o600);try{fs.writeFileSync(registryFd,JSON.stringify(registry));fs.fsyncSync(registryFd);}finally{fs.closeSync(registryFd);}
 return {schema:'LIVE_ACT_SIGNED_RELEASE_INPUT_V1',release_root:root,authorization:input.authorization,registry:input.registry,release_id:input.release_id,deployment_id:input.deployment_id,channel:input.channel,source_commit:input.source_commit,source_tree:input.source_tree,from_schema:2,migration_target:3,release_manifest_sha256:auth.release_manifest_sha256,migration_plan_sha256:auth.migration_plan_sha256,phase0_checksum:manifest.phase0_checksum,legacy_install_path:'UNQUALIFIED_INHERITED_BASE_INPUT'};
}
// Produce metadata from the actual mounted release root, preserving exact u64
// dev/inode JSON integers. Parent mounts this file/registry readonly at the real
// fixed verifier locations before tests. No runtime clock/custody override.
export function installedContext(input){
 if(process.getuid()!==0)throw Error('FIXTURE_ROOT_NAMESPACE_PROVISIONER_REQUIRED');
 const stat=fs.statSync(input.release_root,{bigint:true}),now=Date.now();
 const value={release_root:input.release_root,release_root_dev:'__ACTUAL_DEV__',release_root_ino:'__ACTUAL_INO__',registry_path:input.registry_path,registry_sha256:sha(fs.readFileSync(input.registry_file)),registry_version:1,deployment_id:input.deployment_id,release_id:input.release_id,channel:input.channel,source_commit:input.source_commit,source_tree:input.source_tree,from_schema:2,migrations:[1,2,3].map((n)=>({path:['','migrations/1_identity_session.sql','migrations/2_mfa.sql','migrations/3_identity_bootstrap.sql'][n],transactional:true})),authoritative_utc:new Date(now-1000).toISOString(),authoritative_until_utc:new Date(now+240000).toISOString()};
 return JSON.stringify(value).replace('"__ACTUAL_DEV__"',stat.dev.toString()).replace('"__ACTUAL_INO__"',stat.ino.toString());
}

if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href){
 const args=process.argv.slice(2);const value=name=>{const i=args.indexOf(name);if(i<0||!args[i+1])throw Error('FIXTURE_ARGUMENT_MISSING');return args[i+1];};
 try{if(args[0]==='release'){privateWrite(value('--out'),buildSignedRelease(readPrivateJson(value('--input'))));}else if(args[0]==='context'){const text=installedContext(readPrivateJson(value('--input')));const fd=fs.openSync(value('--out'),'wx',0o600);try{fs.writeFileSync(fd,text);fs.fsyncSync(fd);}finally{fs.closeSync(fd);}}else if(args[0]==='request'){privateWrite(value('--out'),await requestJson(readPrivateJson(value('--input'))));}else if(args[0]==='serve'){const service=await serve(readPrivateJson(value('--config')),value('--ready'));for(const signal of ['SIGINT','SIGTERM'])process.once(signal,()=>{service.close().then(()=>process.exit(0));});}else throw Error('FIXTURE_COMMAND_INVALID');}
 catch{process.stderr.write('LIVE_ACT_FIXTURE_FAILED\n');process.exitCode=1;}
}
