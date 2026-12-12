// Wave3 external provider boundary, not a Core authority/session adapter.
// Node22.14 builtins only. Never log tokens, JWTs, request bodies or headers.
import fs from 'node:fs';
import http from 'node:http';
import https from 'node:https';
import crypto from 'node:crypto';
import {execFileSync} from 'node:child_process';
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
 const headers={...(input.headers??{})};if(bytes&&!Object.keys(headers).some(k=>k.toLowerCase()==='content-length'))headers['content-length']=String(bytes.length);
 return new Promise((resolve,reject)=>{const q=(u.protocol==='https:'?https:http).request(u,{method:input.method??'GET',headers,ca:u.protocol==='https:'?fs.readFileSync(input.ca_file):undefined,timeout:10000},r=>{let chunks=[],size=0;r.on('data',c=>{size+=c.length;if(size>2*1024*1024){r.destroy();reject(Error('FIXTURE_RESPONSE_LIMIT'));}else chunks.push(c);});r.on('error',()=>reject(Error('FIXTURE_RESPONSE_FAILED')));r.on('end',()=>{const text=Buffer.concat(chunks).toString('utf8');let body;try{body=JSON.parse(text);}catch{body=text;}resolve({status:r.statusCode,headers:r.headers,body});});});q.on('timeout',()=>q.destroy());q.on('error',()=>reject(Error('FIXTURE_REQUEST_FAILED')));if(bytes)q.write(bytes);q.end();});
}
// Ordinary external Telegram envelope only; no Inbox/effect/authority objects.
function membershipEnvelope(bot,scenario){
 const positive=n=>Number.isSafeInteger(n)&&n>0;
 if(!positive(bot.id)||!Number.isSafeInteger(bot.chat_id)||bot.chat_id>=0||!positive(scenario.update_id)||!positive(scenario.date)||!positive(scenario.user_id)||!['creator','administrator','member','left','kicked','restricted'].includes(scenario.status))throw Error('FIXTURE_MEMBERSHIP_INPUT_INVALID');
 if(scenario.status==='restricted'&&typeof scenario.is_member!=='boolean')throw Error('FIXTURE_MEMBERSHIP_INPUT_INVALID');
 const user={id:scenario.user_id,is_bot:false,first_name:'Synthetic'};
 const member={user,status:scenario.status,...(scenario.status==='restricted'?{is_member:scenario.is_member}:{})};
 const rows=[{update_id:scenario.update_id,chat_member:{chat:{id:bot.chat_id,type:'supergroup',title:'Synthetic fixture'},from:{id:bot.id,is_bot:true,first_name:'Synthetic'},date:scenario.date,old_chat_member:{user,status:'left'},new_chat_member:member}}];
 if(Buffer.byteLength(JSON.stringify(rows))>4096)throw Error('FIXTURE_MEMBERSHIP_INPUT_INVALID');
 return rows;
}
export async function serve(config,readyPath){
 const counts={},modes=new Map(),rights=new Map(),membership=new Map();let sequence=0,lastStart=null;
 // A declared private mock scenario may provide one retained update per BYOB.
 // No implicit event and no ACK/offset advance: repeated polls exercise dedup.
 for(const b of config.bots)if(b.membership!==undefined){if(b===config.bots[0])throw Error('FIXTURE_BYOB_REQUIRED');membership.set(String(b.id),membershipEnvelope(b,b.membership));}
 const key=crypto.createPublicKey(readPrivateBytes(config.oidc.private_key));
 if(key.asymmetricKeyType!=='rsa'||key.asymmetricKeyDetails.modulusLength<2048)throw Error('FIXTURE_RSA_INVALID');
 const jwk=key.export({format:'jwk'});const jwks={keys:[{...jwk,kid:config.oidc.key_id,alg:'RS256',use:'sig'}]};
 const oidc=https.createServer({key:readPrivateBytes(config.tls.key),cert:fs.readFileSync(config.tls.cert)},async(req,res)=>{try{
  if(req.method==='GET'&&(req.url==='/jwks'||req.url==='/.well-known/jwks.json')){counts.jwks=(counts.jwks??0)+1;return json(res,200,jwks);}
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
  if(req.method==='GET'&&req.url==='/__fixture/start')return json(res,lastStart?200:404,lastStart?{url:lastStart}:{error:'START_NOT_OBSERVED'});
  if(req.method==='GET'&&req.url==='/__fixture/counts')return json(res,200,{...counts});
  if(req.method==='POST'&&req.url==='/__fixture/mode'){const b=await body(req);if(!['ok','definite_failure','ambiguous'].includes(b.mode))throw Error();modes.set(String(b.bot_id),b.mode);return json(res,200,{ok:true});}
  // Private loopback scenario control. Bot/chat identity comes from the current
  // declared BYOB config; callers supply only external provider observations.
  if(req.method==='POST'&&(req.url==='/__fixture/membership'||req.url==='/__fixture/rights')){
   const input=await body(req),b=config.bots.find(b=>String(b.id)===String(input.bot_id));
   if(!b||b===config.bots[0])throw Error('FIXTURE_BYOB_REQUIRED');
   if(req.url==='/__fixture/rights'){if(typeof input.rights!=='boolean')throw Error();rights.set(String(b.id),input.rights);}
   else if(input.membership===null)membership.delete(String(b.id));
   else membership.set(String(b.id),membershipEnvelope(b,input.membership));
   return json(res,200,{ok:true});
  }
  const match=/^\/bot([^/]+)\/([A-Za-z]+)$/.exec(req.url??'');if(!match)return json(res,404,{ok:false,error_code:404});
  const method=match[2];counts[method]=(counts[method]??0)+1;
  const b=config.bots.find(b=>b.token===match[1]);if(!b)return json(res,401,{ok:false,error_code:401});
  const input=await body(req);
  if(method==='getUpdates'){
   let allowed=input.allowed_updates;if(typeof allowed==='string')allowed=JSON.parse(allowed);
   if(b===config.bots[0]||Number(input.limit)!==1||Number(input.timeout)!==0||!Array.isArray(allowed)||allowed.length!==1||allowed[0]!=='chat_member'||input.offset!==undefined)return json(res,400,{ok:false,error_code:400,description:'Unsupported fixture poll'});
   return json(res,200,{ok:true,result:membership.get(String(b.id))??[]});
  }
  const hasRights=rights.get(String(b.id))??(b.rights!==false);
  if(method==='getMe')return json(res,200,{ok:true,result:{id:b.id,is_bot:true,first_name:'Synthetic',username:b.username}});
  if(['getChat','getChatMember','sendMessage','approveChatJoinRequest','declineChatJoinRequest','restrictChatMember','deleteMessage'].includes(method)&&!(b.allowed_chat_ids??[b.chat_id]).map(String).includes(String(input.chat_id??b.chat_id)))return json(res,400,{ok:false,error_code:400,description:'Synthetic chat not configured'});
  if(method==='getChat')return json(res,200,{ok:true,result:{id:Number(input.chat_id??b.chat_id),type:'supergroup',title:'Synthetic fixture'}});
  if(method==='getChatMember'){
   const userId=Number(input.user_id);if(!Number.isSafeInteger(userId)||userId<=0)throw Error('FIXTURE_USER_ID_INVALID');
   const self=userId===Number(b.id);
   // Only the declared owner/reviewer humans have fixture chat control. Unknown
   // humans are ordinary members; BYOB rights toggle controls the bot itself.
   const admin=self?hasRights:[Number(config.oidc.user_id),Number(config.reviewer_user_id)].includes(userId);
   return json(res,200,{ok:true,result:{status:admin?'administrator':'member',user:{id:userId,is_bot:self,first_name:'Synthetic'},can_delete_messages:admin,can_restrict_members:admin,can_invite_users:admin,can_post_messages:admin,can_manage_chat:admin,can_change_info:admin,can_pin_messages:admin,can_manage_topics:admin}});
  }
  if(method==='sendMessage'){let markup=input.reply_markup;if(typeof markup==='string')markup=JSON.parse(markup);for(const row of markup?.inline_keyboard??[])for(const button of row)if(button.web_app?.url)lastStart=button.web_app.url;const mode=modes.get(String(b.id))??'ok';if(mode==='ambiguous'){req.socket.destroy();return;}if(mode==='definite_failure')return json(res,403,{ok:false,error_code:403,description:'Synthetic definite refusal'});return json(res,200,{ok:true,result:{message_id:++sequence,date:Math.floor(Date.now()/1000),chat:{id:Number(input.chat_id),type:'supergroup'},text:'Synthetic fixture response'}});}
  if(['approveChatJoinRequest','declineChatJoinRequest','restrictChatMember','deleteMessage'].includes(method)){const mode=modes.get(String(b.id))??'ok';if(mode==='ambiguous'){req.socket.destroy();return;}if(mode==='definite_failure')return json(res,403,{ok:false,error_code:403,description:'Synthetic definite refusal'});return json(res,200,{ok:true,result:true});}
  return json(res,400,{ok:false,error_code:400,description:'Unsupported fixture method'});
 }catch{if(!res.headersSent)json(res,400,{ok:false,error_code:400});else res.destroy();}});
 const listen=s=>new Promise((resolve,reject)=>{s.once('error',reject);s.listen(0,'127.0.0.1',resolve);});
 await listen(oidc);try{await listen(bot);}catch(e){oidc.close();throw e;}
 privateWrite(readyPath,{schema:'LIVE_ACT_MOCK_READY_V1',gateway_url:`https://127.0.0.1:${oidc.address().port}`,oidc_url:`https://127.0.0.1:${oidc.address().port}`,jwks_url:`https://127.0.0.1:${oidc.address().port}/.well-known/jwks.json`,bot_api_url:`http://127.0.0.1:${bot.address().port}`});
 return {close:()=>Promise.all([oidc,bot].map(s=>new Promise(resolve=>{s.closeAllConnections();s.close(resolve);}))),counts};
}
function sha(bytes){return crypto.createHash('sha256').update(bytes).digest('hex');}
function canonical(v){if(v===null||typeof v!=='object'){if(typeof v==='number'&&!Number.isSafeInteger(v))throw Error('FIXTURE_INEXACT_NUMBER');return JSON.stringify(v);}return Array.isArray(v)?'['+v.map(canonical).join(',')+']':'{'+Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+canonical(v[k])).join(',')+'}';}
function publicTree(root){const files=[];function visit(dir,prefix=''){for(const name of fs.readdirSync(dir).sort()){if(!/^[A-Za-z0-9._-]+$/.test(name))throw Error('FIXTURE_RELEASE_NAME_INVALID');const p=dir+'/'+name,m=fs.lstatSync(p);if(m.isSymbolicLink())throw Error('FIXTURE_RELEASE_SYMLINK');if(m.isDirectory())visit(p,prefix+name+'/');else if(m.isFile())files.push({path:prefix+name,bytes:fs.readFileSync(p)});else throw Error('FIXTURE_RELEASE_SPECIAL');}}visit(root);return files;}
function publicPermissions(root){for(const name of fs.readdirSync(root)){const p=root+'/'+name,m=fs.lstatSync(p);if(m.isDirectory())publicPermissions(p);else fs.chmodSync(p,name==='genezis-core'?0o755:0o644);}fs.chmodSync(root,0o755);}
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
 const staticFiles=publicTree(input.web).map(f=>({path:'static/app/'+f.path,sha256:sha(f.bytes),bytes:f.bytes.length}));put('sbom.json',canonical({format:'genezis-dev23-sbom-v1',release_id:input.release_id,deployment_id:input.deployment_id,channel:input.channel,schema_version:3,compat_min_schema:1,compat_max_schema:3,compatible_rollback_from:[],static_files:staticFiles}));
 put('LICENSES/fixture-scope.txt','Signed FUNCTIONAL_TEST inventory only; this disclosure is not license or production SBOM qualification. Original source licensing remains applicable.\n');
 const files=publicTree(root),assets=files.filter(f=>f.path.startsWith('web/assets/')).sort((a,b)=>a.path<b.path?-1:a.path>b.path?1:0);
 const manifest={release_id:input.release_id,source_commit:input.source_commit,source_tree:input.source_tree,backend_lock_sha256:sha(fs.readFileSync(repo+'/Cargo.lock')),frontend_lock_sha256:sha(fs.readFileSync(repo+'/apps/mini-app/package-lock.json')),assets_sha256:sha(Buffer.from(assets.map(f=>f.path.slice(4)+'\0'+sha(f.bytes)+'\n').join(''))),schema_min:1,schema_max:3,migration_target:3,target:'x86_64-unknown-linux-gnu',toolchain_revision:'BUILD-STACK-1',built_at:new Date(input.built_epoch*1000).toISOString(),files:files.filter(f=>f.path!=='vendor-lock.json').map(f=>({path:f.path,sha256:sha(f.bytes),bytes:f.bytes.length})),vendor_lock_sha256:sha(fs.readFileSync(root+'/vendor-lock.json')),phase0_checksum:sha(fs.readFileSync(root+'/migrations/phase0.sql')),op_auth_schema_version:1,recovery_schema_version:1};
 put('release.json',canonical(manifest));
 const coreRoot=input.core_root??root+'-core';if(fs.existsSync(coreRoot))throw Error('FIXTURE_CORE_VIEW_EXISTS');fs.cpSync(root,coreRoot,{recursive:true,errorOnExist:true});for(const f of publicTree(input.web)){const p=coreRoot+'/static/app/'+f.path;fs.mkdirSync(p.slice(0,p.lastIndexOf('/')),{recursive:true,mode:0o755});fs.writeFileSync(p,f.bytes,{mode:0o644,flag:'wx'});}
 const plan={version:1,from_schema:2,migration_target:3,migrations:[{sequence:3,path:'migrations/3_identity_bootstrap.sql',sha256:sha(fs.readFileSync(root+'/migrations/3_identity_bootstrap.sql')),transactional:true}]};
 const pair=crypto.generateKeyPairSync('ed25519'),now=Date.now(),stamp=t=>new Date(t).toISOString();
 const registry={version:1,issuers:[{issuer_id:'liveact-release-signer',key_id:'liveact-release-k1',algorithm:'Ed25519',public_key:pair.publicKey.export({format:'jwk'}).x,scopes:['ReleaseSigner','deployment-sha256:'+sha(Buffer.from(input.deployment_id)),'release-channel-sha256:'+sha(Buffer.from(input.channel))],not_before:stamp(now-60000),expires_at:stamp(now+3600000),revoked:false}]};
 const auth={version:1,issuer_id:'liveact-release-signer',key_id:'liveact-release-k1',trust_registry_version:1,deployment_id:input.deployment_id,release_id:input.release_id,source_tree:input.source_tree,release_manifest_sha256:sha(Buffer.from(canonical(manifest))),migration_from:2,migration_target:3,migration_plan_sha256:sha(Buffer.from(canonical(plan))),phase0_checksum:manifest.phase0_checksum,issued_at:stamp(now-1000),expires_at:stamp(now+3600000),record_type:'ReleaseAuthorization',authorization_id:'liveact-signed-new-bootstrap',source_commit:input.source_commit,channel:input.channel};
 publicPermissions(root);publicPermissions(coreRoot);
 auth.signature=crypto.sign(null,Buffer.from(canonical(auth)),pair.privateKey).toString('base64url');
 // Outside release_root: registry/authorization are independently provisioned
 // initial inputs; root-owned readonly mount custody must be established by the
 // disposable parent, not inferred from these bytes or caller flags.
 privateWrite(input.authorization,auth);const registryFd=fs.openSync(input.registry,'wx',0o600);try{fs.writeFileSync(registryFd,JSON.stringify(registry));fs.fsyncSync(registryFd);}finally{fs.closeSync(registryFd);}
 return {schema:'LIVE_ACT_SIGNED_RELEASE_INPUT_V1',release_root:root,core_release_root:coreRoot,authorization:input.authorization,registry:input.registry,release_id:input.release_id,deployment_id:input.deployment_id,channel:input.channel,source_commit:input.source_commit,source_tree:input.source_tree,from_schema:2,migration_target:3,release_manifest_sha256:auth.release_manifest_sha256,migration_plan_sha256:auth.migration_plan_sha256,phase0_checksum:manifest.phase0_checksum,legacy_install_path:'UNQUALIFIED_INHERITED_BASE_INPUT'};
}
// Produce metadata from the actual mounted release root, preserving exact u64
// dev/inode JSON integers. Parent mounts this file/registry readonly at the real
// fixed verifier locations before tests. No runtime clock/custody override.
export function installedContext(input){
 if(process.getuid()!==0)throw Error('FIXTURE_ROOT_NAMESPACE_PROVISIONER_REQUIRED');
 const stat=fs.statSync(input.release_root,{bigint:true}),now=Date.now();
 const value={release_root:input.release_root,release_root_dev:'__ACTUAL_DEV__',release_root_ino:'__ACTUAL_INO__',registry_path:input.registry_path,registry_sha256:sha(fs.readFileSync(input.registry_file)),registry_version:1,deployment_id:input.deployment_id,release_id:input.release_id,channel:input.channel,source_commit:input.source_commit,source_tree:input.source_tree,from_schema:2,migrations:[1,2,3].map((n)=>({path:['','migrations/1_identity_session.sql','migrations/2_mfa.sql','migrations/3_identity_bootstrap.sql'][n],transactional:true})),authoritative_utc:new Date(now-1000).toISOString(),authoritative_until_utc:new Date(now+299000).toISOString()};
 return JSON.stringify(value).replace('"__ACTUAL_DEV__"',stat.dev.toString()).replace('"__ACTUAL_INO__"',stat.ino.toString());
}

// Root provisioning runs ONLY inside the disposable mount namespace. No host
// installer, deployment or ready product authority is created by these inputs.
export function prepareExternalInputs(i){
 if(process.getuid()!==0||!i.work.startsWith('/run/liveact-'))throw Error('FIXTURE_TRUSTED_NAMESPACE_REQUIRED');
 const w=i.work;const write=(name,bytes)=>{const dir=w+'/secrets/'+name;fs.mkdirSync(dir,{recursive:true,mode:0o700});fs.chownSync(w+'/secrets',10001,10001);fs.chownSync(dir,10001,10001);const p=dir+'/1';const fd=fs.openSync(p,'wx',0o600);try{fs.writeFileSync(fd,bytes);fs.fchownSync(fd,10001,10001);fs.fsyncSync(fd);}finally{fs.closeSync(fd);}return bytes;};
 const cert=w+'/tls';fs.mkdirSync(cert,{mode:0o755});fs.chmodSync(cert,0o755);
 const run=args=>{execFileSync('openssl',args,{stdio:'pipe'});};
 run(['req','-x509','-newkey','rsa:2048','-nodes','-days','1','-subj','/CN=LIVEACT fixture CA','-keyout',cert+'/ca.key','-out',cert+'/ca.crt']);
 run(['req','-newkey','rsa:2048','-nodes','-subj','/CN=127.0.0.1','-keyout',cert+'/server.key','-out',cert+'/server.csr']);
 fs.writeFileSync(cert+'/extensions','subjectAltName=IP:127.0.0.1,DNS:localhost\nextendedKeyUsage=serverAuth\n',{mode:0o600});
 run(['x509','-req','-in',cert+'/server.csr','-CA',cert+'/ca.crt','-CAkey',cert+'/ca.key','-CAcreateserial','-out',cert+'/server.crt','-days','1','-extfile',cert+'/extensions']);
 for(const leaf of ['ca.crt','server.crt'])fs.chmodSync(cert+'/'+leaf,0o644);
 for(const leaf of ['ca.key','server.key']){fs.chmodSync(cert+'/'+leaf,0o600);fs.chownSync(cert+'/'+leaf,10001,10001);}
 const owner=Number(i.owner_id),reviewer=owner+1,platformId=Number(i.platform_token.split(':')[0]);if(!Number.isSafeInteger(owner)||!Number.isSafeInteger(reviewer)||!Number.isSafeInteger(platformId))throw Error('FIXTURE_ID_INVALID');
 const byobId=platformId===222222222?333333333:222222222,byobToken=byobId+':AA'+crypto.randomBytes(24).toString('base64url'),ownerCredential=crypto.randomBytes(24).toString('base64url');
 const rsa=crypto.generateKeyPairSync('rsa',{modulusLength:2048});fs.writeFileSync(w+'/oidc.key',rsa.privateKey.export({type:'pkcs8',format:'pem'}),{mode:0o600});fs.chownSync(w+'/oidc.key',10001,10001);
 write('database',i.database_dsn);write('platform_bot_token',i.platform_token);write('platform_webhook_secret',i.webhook_secret);write('owner_telegram_user_id',String(owner));write('bootstrap_reviewer_telegram_user_id',String(reviewer));write('bootstrap_reviewer_factor_id','liveact-preinstalled-R1');
 write('session_mac',crypto.randomBytes(32).toString('base64url'));write('bootstrap_mac',crypto.randomBytes(32).toString('base64url'));
 const mock={tls:{key:cert+'/server.key',cert:cert+'/server.crt'},core:{host:'127.0.0.1',port:i.core_port},oidc:{client_id:String(platformId),key_id:'liveact-oidc-rsa',private_key:w+'/oidc.key',user_id:owner},reviewer_user_id:reviewer,bots:[{token:i.platform_token,id:platformId,username:'GenezisPlatformBot',chat_id:owner,allowed_chat_ids:[owner,reviewer],rights:true},{token:byobToken,id:byobId,username:'LiveactByobBot',chat_id:-10012345,rights:true}]};
 privateWrite(w+'/mock.json',mock);
 return {schema:'LIVE_ACT_EXTERNAL_INPUTS_V1',chromium_spki:crypto.createHash('sha256').update(new crypto.X509Certificate(fs.readFileSync(cert+'/server.crt')).publicKey.export({format:'der',type:'spki'})).digest('base64'),mock_config:w+'/mock.json',ca_file:cert+'/ca.crt',owner_id:owner,reviewer_id:reviewer,platform_id:platformId,byob_id:byobId,byob_token:byobToken,byob_chat_id:-10012345,owner_credential:ownerCredential,reviewer_factor_id:'liveact-preinstalled-R1',secrets_root:w+'/secrets'};
}
export function preparePilotInputs(i){
 if(process.getuid()!==0||!i.work.startsWith('/run/liveact-'))throw Error('FIXTURE_TRUSTED_NAMESPACE_REQUIRED');
 const external=readPrivateJson(i.work+'/external.json'),ready=readPrivateJson(i.work+'/mock-ready.json'),root=external.secrets_root;
 const put=(name,bytes)=>{const dir=root+'/'+name;fs.mkdirSync(dir,{recursive:true,mode:0o700});fs.chownSync(dir,10001,10001);const fd=fs.openSync(dir+'/1','wx',0o600);try{fs.writeFileSync(fd,bytes);fs.fchownSync(fd,10001,10001);}finally{fs.closeSync(fd);}};
 const now=Date.now(),before=new Date(now-60000).toISOString(),until=new Date(now+3600000).toISOString();
 const audience=String(external.platform_id),dep=i.deployment_id,scope=['deployment-sha256:'+sha(Buffer.from(dep)),'audience-sha256:'+sha(Buffer.from(audience))];
 const verifier=crypto.generateKeyPairSync('ed25519'),nomination=crypto.generateKeyPairSync('ed25519');
 put('bootstrap_verifier_ed25519',verifier.privateKey.export({format:'jwk'}).d);put('bootstrap_nomination_ed25519',nomination.privateKey.export({format:'jwk'}).d);
 const issuers={version:1,issuers:[{issuer_id:'liveact-installed-verifier',key_id:'liveact-verifier-k1',algorithm:'Ed25519',public_key:verifier.publicKey.export({format:'jwk'}).x,scopes:['BootstrapAssertionVerifier',...scope],not_before:before,expires_at:until,revoked:false},{issuer_id:'liveact-installed-nomination',key_id:'liveact-nomination-k1',algorithm:'Ed25519',public_key:nomination.publicKey.export({format:'jwk'}).x,scopes:['BootstrapNominationIssuer',...scope],not_before:before,expires_at:until,revoked:false}]};
 const reviewers={version:1,reviewers:[{reviewer_id:'liveact-R1',identity_ref:'subj-tg-'+external.reviewer_id,scopes:['BootstrapControlReviewer',...scope],roles:['Approver'],not_before:before,expires_at:until,revoked:false}]};
 const policy=JSON.parse(fs.readFileSync(i.repo+'/docs/development/LIVE-ACTIVATION-01/bootstrap_policy.example.json','utf8'));
 Object.assign(policy,{deployment_id:dep,bootstrap_audience:audience,origin:ready.gateway_url,client_id:String(external.platform_id),identity_bot_id:String(external.platform_id),signing_issuer_id:'liveact-installed-verifier',signing_key_id:'liveact-verifier-k1',nomination_signing_issuer_id:'liveact-installed-nomination',nomination_signing_key_id:'liveact-nomination-k1',not_before:before,expires_at:until});
 const issuerBytes=canonical(issuers),reviewerBytes=canonical(reviewers),policyBytes=canonical(policy);put('bootstrap_trusted_issuers',issuerBytes);put('bootstrap_trusted_reviewers',reviewerBytes);put('bootstrap_policy',policyBytes);
 // Pilot requires actual provider/operator selectors and resolvable TLS refs.
 // Reuse the already generated leaf/key; mount private copies with existing put.
 put('tls_certificate',fs.readFileSync(i.work+'/tls/server.crt'));
 put('tls_key',readPrivateBytes(i.work+'/tls/server.key'));
 const config=JSON.parse(fs.readFileSync(i.repo+'/crates/runtime/src/config/fixtures/synthetic.json','utf8'));
 Object.assign(config,{deployment_id:dep,environment:'pilot',external_effects_enabled:true,provider_id:'liveact-provider',operator_id:'liveact-operator',tls_certificate_ref:'file:///tls_certificate?version=1',tls_key_ref:'file:///tls_key?version=1',ingress_bind:'127.0.0.1:'+i.core_port,database_ref:'file:///database?version=1',secrets_root:root,public_origin:ready.gateway_url,allowed_browser_origins:[ready.gateway_url],assets_dir:i.release_root+'/web',migration_dir:i.release_root+'/migrations',session_credential_hash_key_ref:'file:///session_mac?version=1',bootstrap_telegram_policy_ref:'file:///bootstrap_policy?version=1',bootstrap_telegram_policy_sha256:sha(Buffer.from(policyBytes)),trusted_issuer_registry_ref:'file:///bootstrap_trusted_issuers?version=1',trusted_reviewer_registry_ref:'file:///bootstrap_trusted_reviewers?version=1',trusted_reviewer_registry_sha256:sha(Buffer.from(reviewerBytes))});
 privateWrite(i.work+'/pilot.json',config);
 return {schema:'LIVE_ACT_PILOT_INPUTS_V1',config:i.work+'/pilot.json',bootstrap_audience:audience,origin:ready.gateway_url,core_http_url:'http://127.0.0.1:'+i.core_port,reviewer_identity:'subj-tg-'+external.reviewer_id,reviewer_audience:String(external.platform_id)};
}

if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href){
 const args=process.argv.slice(2);const value=name=>{const i=args.indexOf(name);if(i<0||!args[i+1])throw Error('FIXTURE_ARGUMENT_MISSING');return args[i+1];};
 try{if(args[0]==='external'){privateWrite(value('--out'),prepareExternalInputs(readPrivateJson(value('--input'))));}else if(args[0]==='pilot'){privateWrite(value('--out'),preparePilotInputs(readPrivateJson(value('--input'))));}else if(args[0]==='release'){privateWrite(value('--out'),buildSignedRelease(readPrivateJson(value('--input'))));}else if(args[0]==='context'){const text=installedContext(readPrivateJson(value('--input')));const fd=fs.openSync(value('--out'),'wx',0o600);try{fs.writeFileSync(fd,text);fs.fsyncSync(fd);}finally{fs.closeSync(fd);}}else if(args[0]==='request'){privateWrite(value('--out'),await requestJson(readPrivateJson(value('--input'))));}else if(args[0]==='serve'){const service=await serve(readPrivateJson(value('--config')),value('--ready'));for(const signal of ['SIGINT','SIGTERM'])process.once(signal,()=>{service.close().then(()=>process.exit(0));});}else throw Error('FIXTURE_COMMAND_INVALID');}
 catch{process.stderr.write('LIVE_ACT_FIXTURE_FAILED\n');process.exitCode=1;}
}
