const fs=require('fs'),cp=require('child_process'),path=require('path'),crypto=require('crypto');
const repo=path.resolve('.dev07-checkout'),base='47b4d2a5f5d2adaad8f8f586b62a15f5de82e567';
const git=(...args)=>cp.execFileSync('git',['-c',`safe.directory=${repo.replaceAll('\\','/')}`,'-C',repo,...args],{maxBuffer:128*1024*1024});
const ref=process.argv[2]||'HEAD',root='docs/development/DEV-07/CORRECTION-R1/';
const inventory=JSON.parse(git('show',ref+':'+root+'NORMATIVE_INVENTORY.json'));
for(const f of inventory.files){const bytes=git('show',ref+':'+f.path);if(bytes.length!==f.bytes||crypto.createHash('sha256').update(bytes).digest('hex')!==f.sha256||git('rev-parse',ref+':'+f.path).toString().trim()!==f.blob)throw Error('normative drift '+f.path);}
const allow=JSON.parse(git('show',ref+':'+root+'SOURCE_ALLOWLIST.json'));
const paths=new Set([...Object.keys(allow.production_paths),...Object.keys(allow.test_paths),...Object.keys(allow.qualification_paths),...Object.keys(allow.control_paths||{})]);
const changes=git('diff','--name-status','--no-renames',base,ref).toString().trim().split('\n').filter(Boolean).map(line=>{const [status,...parts]=line.split('\t');return{status,path:parts.join('\t')};});
for(const item of changes){if(item.status==='D')throw Error('deleted input '+item.path);if(!paths.has(item.path)&&!item.path.startsWith(root))throw Error('outside R1 allowlist '+item.path);}
const product=changes.filter(x=>x.path.startsWith('crates/')||x.path.startsWith('apps/')||x.path.startsWith('vendor/')||x.path.startsWith('migrations/')||x.path==='Cargo.lock'||x.path==='Cargo.toml');
const result={status:'SOURCE_SCOPE_CHECK_ONLY_NOT_QUALIFICATION',base,source:git('rev-parse',ref).toString().trim(),tree:git('rev-parse',ref+'^{tree}').toString().trim(),normative_files_verified:inventory.files.length,changed_files:changes.length,product_changes:product,main_changes_performed:false,limitations:'Checks path ownership and frozen normative bytes. Does not establish implementation correctness, executed acceptance, test assertion preservation or independent audit PASS.'};
console.log(JSON.stringify(result,null,2));
