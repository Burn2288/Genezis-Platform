const a = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const repo = require('node:path').resolve('.dev07-control').replaceAll('\\', '/');
function git(...args) {
    const r = spawnSync('git', ['-c', 'safe.directory=' + repo, '-C', repo, ...args], { maxBuffer: 128 << 20 });
    a.equal(r.status, 0, r.stderr.toString());
    return r.stdout;
}
const old = '813d076e37b9b51ade8d54b5d6ab25a479af830e';
const oldD = 'b91be4675ccf70f134b605b4b01882f2efe8fa1a';
const x = '083a7bf08b01f37f74dd3c6ec0cf0f215856ab69';
const d = '1c690db9d1c9cf7ba795167351a268b48de39545';
const h = '13d5c994b8a2b65de951254e1e64cfbd53be1fb6';
const c = 'ed9ab7cf273b7782c251a27fddfefb55750640e9';
const p = 'docs/development/DEV-07/CORRECTION-R2/COLUMN-BUDGET/';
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
a.deepEqual(pins,['490b1e3f657a3102d35a16743a77173e8013020e','f5f1474e0dc6eeb60d602d8fd49316e998b20ed2',
    'b587a2af261e391239f09afcf8fa714c41824e40','edb271b279fbe03688bfddbcaf8554fc470caf2a']);
const [xt,dt,ht] = [x,d,h].map(tree);
a.deepEqual([xt.size,dt.size,ht.size],[18626,24948,24983]);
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
a.equal(String(result.run_id),'47072881360');
a.equal(result.steps.length,36);
a(result.steps.every(s=>s.actual_exit===s.expected_exit));
a.equal(result.privacy_blocked,false);
a.equal(result.cleanup_complete,true);
const historical = json(oldD,'docs/development/DEV-07/CORRECTION-R2/evidence/final/RESULT.json');
a.deepEqual(result.legacy_counts,historical.legacy_counts);
a.deepEqual([result.old_A_N_rows,result.old_R2_rows,result.historical_isolated_invocations],[35,14,17]);
const ordinary = [...read(d,f+'legacy/regression/logs/workspace_tests.stdout.txt').toString()
    .matchAll(/^test (\S+) \.\.\. ok\r?$/gm)].map(m=>m[1]);
a.equal(ordinary.length,290);
a.deepEqual([...ordinary].sort(),[...result.ordinary_names].sort());
for (const name of historical.ordinary_names) {
    const i=ordinary.indexOf(name);
    a(i>=0,name);
    ordinary.splice(i,1);
}
a.equal(ordinary.length,1);
const isolated = result.isolated_name_executions;
for (const [name,n] of Object.entries(historical.isolated_name_executions))
    a.equal(isolated[name],n+(name==='dev07_r1_composition'?5:0),name);
for (const [sub,count] of [['r1',60],['sql-admission-r2',24]]) {
    const logs=[...dt.keys()].filter(file=>file.startsWith(f+sub+'/cases/') && file.endsWith('.stdout.txt'));
    a.equal(logs.length,count,sub);
}
a.equal(Object.values(isolated).reduce((n,x)=>n+x,0),160);
const acceptance=json(h,p+'ACCEPTANCE_RESULTS.json');
const names=['REQUIREMENTS_RESULTS.json','R1_REQUIREMENTS_RESULTS.json','R2_ADMISSION_REQUIREMENTS_RESULTS.json','COLUMN_BUDGET_REQUIREMENTS_RESULTS.json'];
for (const [i,name] of names.entries()) {
    const rows=json(d,f+name);
    a.deepEqual(rows,acceptance.rows[name]);
    a.equal(rows.length,[68,21,8,2][i]);
    a(rows.every(r=>r.actual==='PASS'&&r.source===x&&r.tree===pins[0]));
}
const logs=f+'sql-admission-r2/logs/';
const same = (left,right) => a.deepEqual(read(d,logs+left+'.stdout.txt'),read(d,logs+right+'.stdout.txt'));
const columns=read(d,logs+'R2-columns256-all-columns.stdout.txt').toString().trim().split(/\r?\n/);
a.deepEqual(columns,Array.from({length:256},(_,i)=>(i+1)+'|c'+String(i).padStart(3,'0')+'|integer|f'));
const native = json(d,f+'sql-admission-r2/RESULT.json');
const accepted = native.cases.find(row=>row.id==='R2-columns256');
const refused = native.cases.find(row=>row.id==='R2-columns257');
a(accepted.accept && accepted.same_database && accepted.startup_readonly && refused.refusal_unchanged);
const applied = read(d,logs+'R2-columns256-actual-commit.stdout.txt').toString().match(/^1\|([a-f0-9]{64})\|[^\n]+\|APPLIED\|t/m);
a.equal(applied?.[1],accepted.signed_sql_sha256);
same('R2-columns256-identity-before','R2-columns256-identity-after');
same('R2-columns256-before-startup','R2-columns256-after-startup');
same('R2-columns257-before-readonly','R2-columns257-after-readonly');
a.equal(read(d,logs+'R2-columns257-explicit-absence.stdout.txt').toString().trim().replaceAll('\r',''),'t\n0');
a.match(read(d,f+'sql-admission-r2/cases/R2-columns256/startup.stdout.txt').toString(),/DatabaseAuthorityUnavailable.*PrerequisitesVerified.*ready=false/);
a.match(read(d,f+'sql-admission-r2/cases/R2-columns257/r2-admission.stdout.txt').toString(),/UnsupportedSql/);
a.match(read(d,f+'postgres/logs/M-rollback-postgresql-error-log.stderr.txt').toString(),/relation "dev07_fixture_second" already exists/);
a.deepEqual(read(d,f+'postgres/logs/M-rollback-before-catalog-ledger.stdout.txt'),read(d,f+'postgres/logs/M-rollback-after-catalog-ledger.stdout.txt'));
const oldUnit=read(old,'crates/runtime/src/postgres/migration_tests.rs');
const newUnit=read(x,'crates/runtime/src/postgres/migration_tests.rs');
a(newUnit.subarray(0,oldUnit.length).equals(oldUnit));
a.equal(sha(read(c,bindingPath)),'dd67cf197750bd47b788397a08b6ade47cb82f5ad530653d1a63e57d64028a35');
console.log(JSON.stringify({x,d,h,c,pins,productDelta,source:xt.size,delivery:dt.size,outputs:additions.length,
    handoffAdditions:ht.size-dt.size,steps:result.steps.length,programPins:Object.keys(binding.program_sha256).length,
    ordinary:290,historicalOrdinary:historical.ordinary_names.length,isolatedExecutions:160,rows:[68,21,8,2],
    exactColumns:columns.length,refusalUnchanged:true,rollbackUnchanged:true,priorUnitBytesPreserved:true},null,2));
