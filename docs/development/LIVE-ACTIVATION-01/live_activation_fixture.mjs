// Wave3 external provider boundary, not a Core authority/session adapter.
// Node22.14 builtins only. Never log tokens, JWTs, request bodies or headers.
import fs from 'node:fs';
import http from 'node:http';
import https from 'node:https';
import crypto from 'node:crypto';
import {pathToFileURL} from 'node:url';
export function readPrivateJson(path) {
 const m=fs.lstatSync(path);if(!m.isFile()||m.isSymbolicLink()||(m.mode&0o7777)!==0o600||m.size>262144)throw Error('FIXTURE_PRIVATE_INPUT_INVALID');
 return JSON.parse(fs.readFileSync(path,'utf8'));
}
function privateWrite(path,value){const fd=fs.openSync(path,'wx',0o600);try{fs.writeFileSync(fd,JSON.stringify(value)+'\n');fs.fsyncSync(fd);}finally{fs.closeSync(fd);}}
export function signProviderAssertion(config,nonce,options={}) {
 if(typeof nonce!=='string'||!/^[A-Za-z0-9_-]{43}$/.test(nonce)||Buffer.from(nonce,'base64url').length!==32)throw Error('FIXTURE_NONCE_INVALID');
 const key=crypto.createPrivateKey(fs.readFileSync(config.oidc.private_key));if(key.asymmetricKeyType!=='rsa'||key.asymmetricKeyDetails.modulusLength<2048)throw Error('FIXTURE_RSA_INVALID');
 const now=Math.floor(Date.now()/1000),id=Number(config.oidc.user_id);
 if(!Number.isSafeInteger(id)||id<=0)throw Error('FIXTURE_USER_ID_INVALID');
 const body={iss:'https://oauth.telegram.org',aud:options.audience??config.oidc.client_id,sub:`synthetic-oidc-${id}`,id,nonce:options.nonce??nonce,iat:now-(options.expired?600:0),exp:now+(options.expired?-1:300)};
 const encode=v=>Buffer.from(JSON.stringify(v)).toString('base64url');
 const input=encode({alg:'RS256',kid:config.oidc.key_id,typ:'JWT'})+'.'+encode(body);
 const signature=crypto.sign('RSA-SHA256',Buffer.from(input),key);if(options.bad_signature)signature[0]^=1;
 return input+'.'+signature.toString('base64url');
}
async function body(req){let raw='';for await(const chunk of req){raw+=chunk;if(Buffer.byteLength(raw)>24576)throw Error('FIXTURE_BODY_LIMIT');}return req.headers['content-type']?.startsWith('application/json')?JSON.parse(raw||'{}'):Object.fromEntries(new URLSearchParams(raw));}
function json(res,status,value){res.writeHead(status,{'content-type':'application/json','cache-control':'no-store'});res.end(JSON.stringify(value));}
export async function serve(config,readyPath){
 const counts={},modes=new Map();let sequence=0;
 const key=crypto.createPublicKey(fs.readFileSync(config.oidc.private_key));
 if(key.asymmetricKeyType!=='rsa'||key.asymmetricKeyDetails.modulusLength<2048)throw Error('FIXTURE_RSA_INVALID');
 const jwk=key.export({format:'jwk'});const jwks={keys:[{...jwk,kid:config.oidc.key_id,alg:'RS256',use:'sig'}]};
 const oidc=https.createServer({key:fs.readFileSync(config.tls.key),cert:fs.readFileSync(config.tls.cert)},async(req,res)=>{try{
  if(req.method==='GET'&&req.url==='/jwks'){counts.jwks=(counts.jwks??0)+1;return json(res,200,jwks);}
  // Explicit simulated SDK callback boundary. JWT exists only in private memory
  // and HTTPS response; it goes to the real backend for actual verification.
  if(req.method==='POST'&&req.url==='/__fixture/oidc'){const b=await body(req);counts.oidc=(counts.oidc??0)+1;return json(res,200,{id_token:signProviderAssertion(config,b.nonce,b.options??{})});}
  return json(res,404,{error:'NOT_FOUND'});
 }catch{return json(res,400,{error:'FIXTURE_REQUEST_INVALID'});}});
 const bot=http.createServer(async(req,res)=>{try{
  if(req.method==='GET'&&req.url==='/__fixture/counts')return json(res,200,{...counts});
  if(req.method==='POST'&&req.url==='/__fixture/mode'){const b=await body(req);if(!['ok','definite_failure','ambiguous'].includes(b.mode))throw Error();modes.set(String(b.bot_id),b.mode);return json(res,200,{ok:true});}
  const match=/^\/bot([^/]+)\/([A-Za-z]+)$/.exec(req.url??'');if(!match)return json(res,404,{ok:false,error_code:404});
  const b=config.bots.find(b=>b.token===match[1]);if(!b)return json(res,401,{ok:false,error_code:401});
  const method=match[2];counts[method]=(counts[method]??0)+1;const input=await body(req);
  if(method==='getMe')return json(res,200,{ok:true,result:{id:b.id,is_bot:true,first_name:'Synthetic',username:b.username}});
  if(method==='getChat')return json(res,200,{ok:true,result:{id:Number(input.chat_id??b.chat_id),type:'supergroup',title:'Synthetic fixture'}});
  if(method==='getChatMember')return json(res,200,{ok:true,result:{status:b.rights===false?'member':'administrator',user:{id:b.id,is_bot:true,first_name:'Synthetic'},can_delete_messages:b.rights!==false,can_restrict_members:b.rights!==false,can_invite_users:b.rights!==false,can_post_messages:b.rights!==false}});
  if(method==='sendMessage'){const mode=modes.get(String(b.id))??'ok';if(mode==='ambiguous'){req.socket.destroy();return;}if(mode==='definite_failure')return json(res,403,{ok:false,error_code:403,description:'Synthetic definite refusal'});return json(res,200,{ok:true,result:{message_id:++sequence,date:Math.floor(Date.now()/1000),chat:{id:Number(input.chat_id),type:'supergroup'},text:'Synthetic fixture response'}});}
  return json(res,400,{ok:false,error_code:400,description:'Unsupported fixture method'});
 }catch{if(!res.headersSent)json(res,400,{ok:false,error_code:400});else res.destroy();}});
 const listen=s=>new Promise((resolve,reject)=>{s.once('error',reject);s.listen(0,'127.0.0.1',resolve);});
 await listen(oidc);try{await listen(bot);}catch(e){oidc.close();throw e;}
 privateWrite(readyPath,{schema:'LIVE_ACT_MOCK_READY_V1',oidc_url:`https://127.0.0.1:${oidc.address().port}`,jwks_url:`https://127.0.0.1:${oidc.address().port}/jwks`,bot_api_url:`http://127.0.0.1:${bot.address().port}`});
 return {close:()=>Promise.all([oidc,bot].map(s=>new Promise(resolve=>{s.closeAllConnections();s.close(resolve);}))),counts};
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href){
 const args=process.argv.slice(2);const value=name=>{const i=args.indexOf(name);if(i<0||!args[i+1])throw Error('FIXTURE_ARGUMENT_MISSING');return args[i+1];};
 try{if(args[0]!=='serve')throw Error('FIXTURE_COMMAND_INVALID');const service=await serve(readPrivateJson(value('--config')),value('--ready'));for(const signal of ['SIGINT','SIGTERM'])process.once(signal,()=>{service.close().then(()=>process.exit(0));});}
 catch{process.stderr.write('LIVE_ACT_FIXTURE_FAILED\n');process.exitCode=1;}
}
