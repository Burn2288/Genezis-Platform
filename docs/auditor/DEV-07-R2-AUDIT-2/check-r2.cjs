const a = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const repo = require('node:path').resolve('.dev07-control').replaceAll('\\', '/');
function git(...args) {
    const r = spawnSync('git', ['-c', 'safe.directory=' + repo, '-C', repo, ...args], { maxBuffer: 128 << 20 });
    a.equal(r.status, 0, r.stderr.toString());
    return r.stdout;
}
const old = 'cc43428ff1c55999766e86fcdd38be54cc31920c';
const oldD = '37475a897ad9530fb14b7baf5d0c22b39a9f347e';
const x = '813d076e37b9b51ade8d54b5d6ab25a479af830e';
const d = 'b91be4675ccf70f134b605b4b01882f2efe8fa1a';
const h = '14be55c9a41fccd3d03669e8d73166ea2be69e62';
const c = '62d4879805a55b5ae3a649d5d049d0e381597cae';
const p = 'docs/development/DEV-07/CORRECTION-R2/';
const f = p + 'evidence/final/';
const read = (ref,file) => git('show',ref+':'+file);
const json = (ref,file) => JSON.parse(read(ref,file));
const sha = data => createHash('sha256').update(data).digest('hex');
function tree(ref) {
    return new Map(git('ls-tree','-rz',ref).toString().split('\0').filter(Boolean).map(row => {
        const i = row.indexOf('\t');
        return [row.slice(i+1),row.slice(0,i)];
    }));
}
const pins = [x,d,h,c].map(ref => git('rev-parse',ref+'^{tree}').toString().trim());
a.deepEqual(pins,['4031fedd292f19bfde170e5cdbfbce3ff1a579c9','4a28023d710c61a73a3d56311beae85274824271',
    '6f51378afa70a841433c36c907dadcc7b4ef457f','bb5fbf45ba78fda12ef0c37cc6025214c28ac9f0']);
const [xt,dt,ht] = [x,d,h].map(tree);
a.deepEqual([xt.size,dt.size,ht.size],[18402,24632,24666]);
for (const [file,row] of xt) a.equal(dt.get(file),row,file);
for (const [file,row] of dt) a.equal(ht.get(file),row,file);
const outputs = json(h,p+'evidence/qualification/DELIVERY_OUTPUTS.json');
const additions = [...dt.keys()].filter(file => !xt.has(file)).sort();
a.deepEqual(additions,outputs.map(o=>o.path).sort());
a(additions.every(file=>file.startsWith(f)));
for (const row of outputs) a.equal(dt.get(row.path),[row.mode,row.type,row.git_blob].join(' '),row.path);
for (const ref of [x,d,h]) a.equal(git('rev-parse',ref+':docs/d2/v2').toString().trim(),'edc8f929ceea476e7a3a269e6417b69d10247f5f');
const productDelta = git('diff','--name-only',old,x,'--','apps','crates','vendor','migrations','Cargo.toml','Cargo.lock').toString().trim().split('\n');
a(productDelta.includes('crates/runtime/src/postgres/migration.rs'));
const bindingPath = 'docs/development/DEV-07/qualification/control_binding.json';
const binding = json(c,bindingPath);
const wf = '.github/workflows/dev07-qualification.yml';
a.equal(binding.source,x);
a.equal(binding.tree,pins[0]);
for (const ref of [x,c]) a.equal(sha(read(ref,wf)),binding.workflow_sha256);
for (const [file, hash] of Object.entries(binding.program_sha256)) a.equal(sha(read(x,file)),hash,file);

const result = json(d,f+'RESULT.json');
a.equal(result.binding_sha256,sha(read(c,bindingPath)));
a.equal(result.workflow_sha,c);
a.equal(String(result.run_id),'46971323445');
a.equal(result.steps.length,36);
a(result.steps.every(s=>s.actual_exit===s.expected_exit));
a.equal(result.privacy_blocked,false);
a.equal(result.cleanup_complete,true);
const historical = json(oldD,'docs/development/DEV-07/CORRECTION-R1/evidence/final/RESULT.json');
a.deepEqual(result.legacy_counts,historical.legacy_counts);
a.deepEqual([result.old_A_N_rows,result.old_R2_rows,result.historical_isolated_invocations],[35,14,17]);
const ordinary = [...read(d,f+'legacy/regression/logs/workspace_tests.stdout.txt').toString()
    .matchAll(/^test (\S+) \.\.\. ok\r?$/gm)].map(m=>m[1]);
a.equal(ordinary.length,289);
a.deepEqual([...ordinary].sort(),[...result.ordinary_names].sort());
for (const name of historical.ordinary_names) {
    const i=ordinary.indexOf(name);
    a(i>=0,name);
    ordinary.splice(i,1);
}
a.equal(ordinary.length,3);
const isolated = result.isolated_name_executions;
for (const [name,n] of Object.entries(historical.isolated_name_executions))
    a.equal(isolated[name],n+(name==='dev07_r1_composition'?19:0),name);
for (const [sub,count] of [['r1',60],['sql-admission-r2',19]]) {
    const logs=[...dt.keys()].filter(file=>file.startsWith(f+sub+'/cases/') && file.endsWith('.stdout.txt'));
    a.equal(logs.length,count,sub);
}
a.equal(Object.values(isolated).reduce((n,x)=>n+x,0),155);
const acceptance=json(h,p+'ACCEPTANCE_RESULTS.json');
const names=['REQUIREMENTS_RESULTS.json','R1_REQUIREMENTS_RESULTS.json','R2_ADMISSION_REQUIREMENTS_RESULTS.json'];
for (const [i,name] of names.entries()) {
    const rows=json(d,f+name);
    a.deepEqual(rows,acceptance.rows[name]);
    a.equal(rows.length,[68,21,8][i]);
    a(rows.every(r=>r.actual==='PASS'&&r.source===x&&r.tree===pins[0]));
}
const focused=json(d,f+'sql-admission-r2/RESULT.json');
const positive=read(d,f+'sql-admission-r2/cases/R2-column63/startup.stdout.txt');
a.match(positive.toString(),/DatabaseAuthorityUnavailable.*PrerequisitesVerified/);
const negative=read(d,f+'sql-admission-r2/cases/R2-column64/r2-admission.stdout.txt');
a.match(negative.toString(),/UnsupportedSql/);
for (const name of ['table63','column63','table64','column64']) {
    const file=f+'sql-admission-r2/cases/R2-'+name+'/r2-admission.stdout.txt';
    a.equal(sha(read(d,file)),outputs.find(o=>o.path===file).sha256);
}
const before=read(d,f+'postgres/logs/M-rollback-before-catalog-ledger.stdout.txt');
const after=read(d,f+'postgres/logs/M-rollback-after-catalog-ledger.stdout.txt');
a.deepEqual(before,after);
a.match(after.toString(),/dev07_fixture_second/);
a.match(read(d,f+'postgres/logs/M-rollback-postgresql-error-log.stderr.txt').toString(),/relation "dev07_fixture_second" already exists/);
a.equal(read(d,f+'postgres/logs/atomic-rollback-proof.stdout.txt').toString().trim().replaceAll('\r',''),'0\nt');
const mapping=json(h,p+'evidence/stream-5/targeted/observations/signed-rollback-mapping.json');
a.equal(mapping.old_product_replayed,false);
a.equal(sha(mapping.after.sql),mapping.after.sql_sha256);
a.equal(mapping.after.sql_sha256,mapping.actual_postgresql_runtime_after_bindings.step1_sha256);
const fullRollback=json(d,f+'postgres/M-rollback-signed-bindings.json');
a.equal(fullRollback.step1_sha256,mapping.after.sql_sha256);
a.equal(fullRollback.plan_hex,mapping.actual_postgresql_runtime_after_bindings.plan_hex);
a.equal(read(d,f+'postgres/logs/M-rollback-second-preserved.stdout.txt').toString().trim(),'t');
console.log(JSON.stringify({x,d,h,c,pins,productDelta,source:xt.size,delivery:dt.size,outputs:additions.length,
    handoffAdditions:ht.size-dt.size,steps:result.steps.length,programPins:Object.keys(binding.program_sha256).length,
    ordinary:289,historicalOrdinary:historical.ordinary_names.length,isolatedExecutions:155,rows:[68,21,8],
    r2Status:focused.status,rollbackUnchanged:true,signedRollbackSqlHash:mapping.after.sql_sha256},null,2));
