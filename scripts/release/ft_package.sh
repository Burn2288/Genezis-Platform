#!/usr/bin/env bash
# FT operator-v1 ONLY. No Core/web build. Caller supplies independent Ed25519 key.
set -euo pipefail
[ "$#" -eq 2 ] || { echo 'usage: ft_package.sh PRIVATE_INPUTS.json NEW_OUTPUT_DIR' >&2; exit 64; }
node --input-type=module - "$1" "$2" <<'JS'
import fs from 'node:fs';import path from 'node:path';import crypto from 'node:crypto';import {execFileSync} from 'node:child_process';
try {
 const [input,out]=process.argv.slice(2);const i=JSON.parse(fs.readFileSync(input));
 if(fs.existsSync(out)||!path.isAbsolute(out))throw Error();
 const required=['repo','core','base_helper','initial_trust_cli','initial_trust_cli_sha256','base_helper_sha256','web','phase0','schema10','schema11','schema3','operator_key','deployment_id','release_id','source_commit','source_tree'];for(const k of required)if(typeof i[k]!=='string'||!i[k])throw Error();
 if(!/^[a-f0-9]{40}$/.test(i.source_commit)||!/^[a-f0-9]{40}$/.test(i.source_tree)||![i.deployment_id,i.release_id].every(v=>/^[A-Za-z0-9_-]{1,128}$/.test(v)))throw Error();
 // Explicit FT opt-in only. All default validity windows remain unchanged.
 const continuous=process.env.GENEZIS_FT_CONTINUOUS==='1';
 if(continuous && i.base_helper_sha256!=='999166396840cd069848018b2d84dc1873a5381893801949d146831d1e7a7219')throw Error();
 if(continuous && (process.env.GENEZIS_FT_PROFILE!=='operator-v1'||typeof i.core_sha256!=='string'||!/^[a-f0-9]{64}$/.test(i.core_sha256)))throw Error();
 // Component build provenance is independent from current kit source/tree.
 const continuousCoreSource='a780e49297e478bc6e00c17e57ea34b38db262ac',continuousCoreTree='a41d608c320720262a347c7398e893900db2f87f';
 const debug=process.env.GENEZIS_FT_DEBUG_PACK==='1';
 const build=i.debug_build;
 if(debug){
   if(!continuous || !build || i.deployment_id!=='genezis-ft-01' || i.release_id!=='ft-debug-'+build.run ||
      ![build.run,build.core_artifact,build.web_artifact].every(x=>Number.isSafeInteger(x)&&x>0) ||
      build.commit!==i.source_commit || build.tree!==i.source_tree || build.core_digest!==i.core_sha256 ||
      ![build.key_pin,build.web_digest,build.core_zip,build.web_zip].every(x=>/^[a-f0-9]{64}$/.test(x)) ||
      i.initial_trust_cli_sha256!=='399532077639bdbcb316a407cb0898a1caa191d4f9622c92c6b846ed26f96aed') throw Error();
 } else if(build || i.release_id.startsWith('ft-debug-') || (continuous && i.core_sha256!=='1aee7fd4abd81ebad577fb416f3956484039a2ab3d3989274eb67b0f03f1c216'))throw Error();
 const helperSource='2463de698165e48017431c24db96fafc2ea12eb8',helperTree='fe813f809633a7a7edcfc1ef7d924572efa05b4c';
 const retainedSource='17b3397a72093e8a2a436031cc706f02106f0745',retainedTree='3aa7db63d2b6b9ba9d76d3f3340e0555ef08e023';
 if(![i.initial_trust_cli_sha256,i.base_helper_sha256].every(v=>/^[a-f0-9]{64}$/.test(v)))throw Error();
 const km=fs.lstatSync(i.operator_key);if(!km.isFile()||km.isSymbolicLink()||(km.mode&0o7777)!==0o600||km.uid!==process.getuid())throw Error();
 const key=crypto.createPrivateKey(fs.readFileSync(i.operator_key));if(key.asymmetricKeyType!=='ed25519')throw Error();
 const canonical=v=>v===null||typeof v!=='object'?JSON.stringify(v):Array.isArray(v)?'['+v.map(canonical).join(',')+']':'{'+Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+canonical(v[k])).join(',')+'}';
 const hash=b=>crypto.createHash('sha256').update(b).digest('hex');
 if(debug && hash(crypto.createPublicKey(key).export({type:'spki',format:'der'}))!==build.key_pin)throw Error();
 const read=p=>{const m=fs.lstatSync(p);if(!m.isFile()||m.isSymbolicLink())throw Error();return fs.readFileSync(p);};
 const walk=(root,prefix='')=>fs.readdirSync(path.join(root,prefix)).sort().flatMap(n=>{if(!/^[A-Za-z0-9._-]+$/.test(n))throw Error();const rel=prefix+n,p=path.join(root,rel),m=fs.lstatSync(p);if(m.isSymbolicLink())throw Error();return m.isDirectory()?walk(root,rel+'/'):m.isFile()?[{path:rel,bytes:read(p)}]:(()=>{throw Error()})();});
 fs.mkdirSync(out,{mode:0o755});const signed=out+'/signed';fs.mkdirSync(signed);
 const put=(name,data)=>{const p=signed+'/'+name;fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,data,{flag:'wx',mode:name==='bin/genezis-core'?0o755:0o644});};
 const core=read(i.core);if(hash(core)!==(continuous?i.core_sha256:'d0b653a22adabd85e186987a421ded0e1749c24f74528933836ee81647a00d53'))throw Error();if(core.subarray(0,4).toString('hex')!=='7f454c46')throw Error();put('bin/genezis-core',core);
 const web=walk(i.web);for(const f of web)put('web/'+f.path,f.bytes);
 if(debug && hash(Buffer.from(web.map(f=>hash(f.bytes)+'  '+f.path+'\n').join('')))!==build.web_digest)throw Error();
 for(const [name,p] of [['phase0.sql',i.phase0],['1_identity_session.sql',i.schema10],['2_mfa.sql',i.schema11],['3_identity_bootstrap.sql',i.schema3]])put('migrations/'+name,read(p));
 put('vendor-lock.json',read(i.repo+'/apps/mini-app/vendor-lock.json'));
 const channel='ft-operator-v1';const static_files=web.map(f=>({path:'static/app/'+f.path,sha256:hash(f.bytes),bytes:f.bytes.length}));
 put('sbom.json',canonical({format:'genezis-dev23-sbom-v1',release_id:i.release_id,deployment_id:i.deployment_id,channel,schema_version:3,compat_min_schema:1,compat_max_schema:3,compatible_rollback_from:[],static_files}));
 put('LICENSES/operator-profile.txt','FUNCTIONAL_TEST operator-v1 only. Original source licenses apply. Not production qualification.\n');
 const files=walk(signed),assets=files.filter(f=>f.path.startsWith('web/assets/')).sort((a,b)=>a.path<b.path?-1:a.path>b.path?1:0);
 const epoch=Number(i.source_epoch);if(!Number.isSafeInteger(epoch)||epoch<=0)throw Error();
 const manifest={release_id:i.release_id,source_commit:i.source_commit,source_tree:i.source_tree,backend_lock_sha256:hash(read(i.repo+'/Cargo.lock')),frontend_lock_sha256:hash(read(i.repo+'/apps/mini-app/package-lock.json')),assets_sha256:hash(Buffer.from(assets.map(f=>f.path.slice(4)+'\0'+hash(f.bytes)+'\n').join(''))),schema_min:1,schema_max:3,migration_target:3,target:'x86_64-unknown-linux-gnu',toolchain_revision:'BUILD-STACK-1',built_at:new Date(epoch*1000).toISOString(),files:files.filter(f=>f.path!=='vendor-lock.json').map(f=>({path:f.path,sha256:hash(f.bytes),bytes:f.bytes.length})),vendor_lock_sha256:hash(read(signed+'/vendor-lock.json')),phase0_checksum:hash(read(signed+'/migrations/phase0.sql')),op_auth_schema_version:1,recovery_schema_version:1};
 put('release.json',canonical(manifest));fs.cpSync(signed,out+'/runtime',{recursive:true});for(const f of web){const p=out+'/runtime/static/app/'+f.path;fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,f.bytes,{mode:0o644});}
 const plan={version:1,from_schema:0,migration_target:3,migrations:[1,2,3].map(n=>({sequence:n,path:['','migrations/1_identity_session.sql','migrations/2_mfa.sql','migrations/3_identity_bootstrap.sql'][n],sha256:hash(read(signed+'/migrations/'+['','1_identity_session.sql','2_mfa.sql','3_identity_bootstrap.sql'][n])),transactional:true}))};
 const now=Date.now(),stamp=t=>new Date(t).toISOString(),issuer='ft-operator-release',kid='ft-operator-ed25519';
 const thirtyDays=(debug?7:30)*24*60*60*1000;
 const registryStart=now-60000,authorizationStart=now-1000;
 const registryEnd=continuous?registryStart+thirtyDays:now+3600000;
 const authorizationEnd=continuous?authorizationStart+thirtyDays:now+3600000;
 const registry={version:1,issuers:[{issuer_id:issuer,key_id:kid,algorithm:'Ed25519',public_key:crypto.createPublicKey(key).export({format:'jwk'}).x,scopes:['ReleaseSigner','deployment-sha256:'+hash(Buffer.from(i.deployment_id)),'release-channel-sha256:'+hash(Buffer.from(channel))],not_before:stamp(registryStart),expires_at:stamp(registryEnd),revoked:false}]};
 const auth={version:1,issuer_id:issuer,key_id:kid,trust_registry_version:1,deployment_id:i.deployment_id,release_id:i.release_id,source_tree:i.source_tree,release_manifest_sha256:hash(Buffer.from(canonical(manifest))),migration_from:0,migration_target:3,migration_plan_sha256:hash(Buffer.from(canonical(plan))),phase0_checksum:manifest.phase0_checksum,issued_at:stamp(authorizationStart),expires_at:stamp(authorizationEnd),record_type:'ReleaseAuthorization',authorization_id:continuous?'ft-operator-continuous-v1':'ft-operator-install',source_commit:i.source_commit,channel};
 auth.signature=crypto.sign(null,Buffer.from(canonical(auth)),key).toString('base64url');
 fs.mkdirSync(out+'/operator',{mode:0o700});const trustCli=read(i.initial_trust_cli);if(hash(trustCli)!==i.initial_trust_cli_sha256)throw Error();if(trustCli.subarray(0,4).toString('hex')!=='7f454c46')throw Error();fs.writeFileSync(out+'/operator/genezis-ft-initial-trust',trustCli,{mode:0o755});fs.chmodSync(out+'/operator/genezis-ft-initial-trust',0o755);fs.writeFileSync(out+'/operator/genezis-ft-initial-trust.sha256',hash(trustCli)+'  genezis-ft-initial-trust\n');const base=read(i.base_helper);if(hash(base)!==i.base_helper_sha256)throw Error();if(base.subarray(0,4).toString('hex')!=='7f454c46')throw Error();fs.writeFileSync(out+'/operator/genezis-ft-base',base,{mode:0o755});fs.chmodSync(out+'/operator/genezis-ft-base',0o755);fs.writeFileSync(out+'/operator/genezis-ft-base.sha256',hash(base)+'  genezis-ft-base\n');for(const [name,value] of [['release-authorization.json',auth],['release-trust.json',registry],['migration-plan.json',plan],['provenance.json',{profile:'operator-v1',feature:'ft-provisioning',source:i.source_commit,tree:i.source_tree,core_sha256:hash(core),base_helper_sha256:hash(base),initial_trust_cli_sha256:hash(trustCli),original_archive_sha256:'ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a',original_source:'638aba1dc20242ed5c0fbea901820aac131bf445',migration_origin_run:48617983071,core_source:continuous?continuousCoreSource:retainedSource,core_tree:continuous?continuousCoreTree:retainedTree,...(continuous?{core_origin_run:49106218738,core_origin_artifact:16673067170}:{core_origin_run:49008195735}),base_helper_source:continuous?'5a1d398cd74e0309a7ea8aa1e112d6917af4909b':helperSource,base_helper_tree:continuous?'aae9c7a4ad52b09aebb9416cddad912f85f924ee':helperTree,base_helper_origin_run:continuous?49013375182:49008195735,initial_trust_cli_source:helperSource,initial_trust_cli_tree:helperTree,initial_trust_cli_origin_run:49008195735,...(continuous?{base_helper_delivery_run:49017230113,base_helper_delivery_artifact:16635925201,initial_trust_cli_delivery_run:49017230113,initial_trust_cli_delivery_artifact:16635925201}:{}),kit_source:i.source_commit,kit_tree:i.source_tree,web_source:'6f46b42c2f999e360b8327efe90f902ee7df8d6e',web_origin_artifact:16635840389,web_origin_run:49017230113,not_production:true,...(debug?{debug_build:build,core_source:i.source_commit,core_tree:i.source_tree,core_origin_run:build.run,core_origin_artifact:build.core_artifact,web_source:i.source_commit,web_tree:i.source_tree,web_origin_run:build.run,web_origin_artifact:build.web_artifact}:{})}]])fs.writeFileSync(out+'/operator/'+name,canonical(value)+'\n',{mode:0o600});
 for(const rel of ['deploy/vds/ft_install.sh','deploy/vds/ft_base.sh','deploy/vds/ft_restart.sh','deploy/vds/genezis-ft.service','scripts/release/ft_base.py','deploy/vds/ft_context.py','deploy/vds/genezis-ft-context.service','deploy/vds/genezis-ft-context.timer','deploy/vds/genezis-ft-restore.service']){const dest=out+'/'+rel;fs.mkdirSync(path.dirname(dest),{recursive:true});fs.writeFileSync(dest,read(i.repo+'/'+rel),{mode:rel.endsWith('.sh')?0o755:0o644});fs.chmodSync(dest,rel.endsWith('.sh')?0o755:0o644);}
 // Public payload must be traversable independently of operator umask077.
 const publicModes=p=>{for(const n of fs.readdirSync(p)){const f=p+'/'+n,m=fs.lstatSync(f);if(m.isDirectory())publicModes(f);else fs.chmodSync(f,n==='genezis-core'?0o755:0o644);}fs.chmodSync(p,0o755);};
 publicModes(signed);publicModes(out+'/runtime');
 // Deterministic file manifest authenticated by the EXTERNALLY pinned operator key.
 const inventory=walk(out).map(f=>hash(f.bytes)+'  '+f.path+'\n').join('');fs.writeFileSync(out+'/KIT_SHA256SUMS',inventory);fs.writeFileSync(out+'/KIT_SIGNATURE',crypto.sign(null,Buffer.from(inventory),key));
 // The installer owns the FT release directory. Archiving '.' would overwrite
 // its traversal mode with the packer's private 0700 staging mode (CHDIR).
 // Keep every child, including hidden entries, with its original permissions.
 const archiveEntries=debug ? fs.readdirSync(out).sort().map(name=>'./'+name) : ['.'];
 execFileSync('tar',['--sort=name','--owner=0','--group=0','--numeric-owner','--mtime=@'+epoch,'-czf',out+'.tar.gz','-C',out,...archiveEntries],{stdio:'pipe'});
 fs.writeFileSync(out+'.tar.gz.sha256',hash(read(out+'.tar.gz'))+'  '+path.basename(out)+'.tar.gz\n');
 console.log('FT_OPERATOR_KIT_CREATED');
}catch{console.error('FT_OPERATOR_PACKAGE_FAILED');process.exitCode=1;}
JS
