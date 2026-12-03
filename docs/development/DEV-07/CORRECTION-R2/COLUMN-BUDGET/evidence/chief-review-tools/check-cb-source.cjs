const fs=require('fs'),cp=require('child_process'),path=require('path');
const repo=path.resolve('.dev07-checkout'),base='813d076e37b9b51ade8d54b5d6ab25a479af830e',root='docs/development/DEV-07/CORRECTION-R2/COLUMN-BUDGET/';
const git=(...args)=>cp.execFileSync('git',['-c',`safe.directory=${repo.replaceAll('\\','/')}`,'-C',repo,...args],{maxBuffer:128*1024*1024});
const ref=process.argv[2]||'HEAD';
const allowed=new Set(['crates/runtime/src/postgres/migration.rs','crates/runtime/src/postgres/migration_tests.rs','crates/runtime/tests/dev07_r1_composition.rs',...['r2_cases.json','r2_material.py'].map(x=>'docs/development/DEV-07/CORRECTION-R2/fixtures/'+x),...['r2_suite.py','r2_collect.py','r2_inventory.py','r2_native_environment.py'].map(x=>'docs/development/DEV-07/CORRECTION-R2/qualification/'+x),...['run.py','collect.py','freeze_proposal.py','inventory.py','receipts.py'].map(x=>'docs/development/DEV-07/qualification/'+x)]);
const changes=git('diff','--name-status','--no-renames',base,ref).toString().trim().split('\n').filter(Boolean).map(s=>{const [status,...parts]=s.split('\t');return{status,path:parts.join('\t')};});
for(const row of changes){if(row.status==='D'||(!allowed.has(row.path)&&!row.path.startsWith(root)))throw Error('Outside approved column-budget ownership: '+row.path);}
const result={status:'APPROVED_SCOPE_ONLY_NOT_QUALIFICATION',base,source:git('rev-parse',ref).toString().trim(),tree:git('rev-parse',ref+'^{tree}').toString().trim(),changed_files:changes.length,changed_paths:changes,frozen_D2:git('rev-parse',ref+':docs/d2/v2').toString().trim(),all_paths_outside_approved_allowlist_unchanged:true,product_tests_executed:false};
if(result.frozen_D2!=='edc8f929ceea476e7a3a269e6417b69d10247f5f')throw Error('Frozen D2 drift');
console.log(JSON.stringify(result,null,2));
