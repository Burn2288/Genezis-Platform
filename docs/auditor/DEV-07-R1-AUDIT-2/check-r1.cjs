const a = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const repo = require('node:path').resolve('.dev07-control').replaceAll('\\', '/');
function git(...args) {
    const r = spawnSync('git', ['-c', 'safe.directory=' + repo, '-C', repo, ...args], { maxBuffer: 128 << 20 });
    a.equal(r.status, 0, r.stderr.toString());
    return r.stdout;
}
const old = '47b4d2a5f5d2adaad8f8f586b62a15f5de82e567';
const oldD = 'a992803db40bfaf3d5b60085b69389079acf885f';
const x = 'cc43428ff1c55999766e86fcdd38be54cc31920c';
const d = '37475a897ad9530fb14b7baf5d0c22b39a9f347e';
const h = 'afda13fe2ba76b7a2e8f623f3b22ad9dac4151d9';
const c = 'd3d4ac1adb492ea5fdf1528d1a23d94368427f51';
const p = 'docs/development/DEV-07/CORRECTION-R1/';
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
a.deepEqual(pins,['c3ae0979714e15fb866f028d056f9d6b27ca97bf','10636c3788bd918309dbcf68e9ce2928fc9d72b7',
    '0b169beb9a5a6137903cf80c0290848aa958fc67','91482318aec74d001ec0828ff5b68243ed733659']);
const [xt,dt,ht] = [x,d,h].map(tree);
a.deepEqual([xt.size,dt.size,ht.size],[17725,23534,23565]);
for (const [file,row] of xt) a.equal(dt.get(file),row,file);
for (const [file,row] of dt) a.equal(ht.get(file),row,file);
const outputs = json(h,p+'evidence/qualification-run-46945405177/DELIVERY_OUTPUTS.json');
const additions = [...dt.keys()].filter(file => !xt.has(file)).sort();
a.deepEqual(additions,outputs.map(o=>o.path).sort());
a(additions.every(file=>file.startsWith(f)));
for (const row of outputs) a.equal(dt.get(row.path),[row.mode,row.type,row.git_blob].join(' '),row.path);
for (const ref of [x,d,h]) a.equal(git('rev-parse',ref+':docs/d2/v2').toString().trim(),'edc8f929ceea476e7a3a269e6417b69d10247f5f');
const productDelta = git('diff','--name-only',old,x,'--','apps','crates','vendor','migrations','Cargo.toml','Cargo.lock').toString().trim().split('\n');
a.equal(productDelta.length,6);
const bindingPath = 'docs/development/DEV-07/qualification/control_binding.json';
const binding = json(c,bindingPath);
const wf = '.github/workflows/dev07-qualification.yml';
a.equal(binding.source,x);
a.equal(binding.tree,pins[0]);
for (const ref of [x,c]) a.equal(sha(read(ref,wf)),binding.workflow_sha256);
for (const [file, hash] of Object.entries(binding.program_sha256)) a.equal(sha(read(x,file)),hash,file);
a.equal(Object.keys(binding.program_sha256).length,31);
const result = json(d,f+'RESULT.json');
a.equal(result.binding_sha256,sha(read(c,bindingPath)));
a.equal(result.workflow_sha,c);
a.equal(String(result.run_id),'46945405177');
a.equal(result.steps.length,34);
a(result.steps.every(s=>s.actual_exit===s.expected_exit));
a.equal(result.privacy_blocked,false);
a.equal(result.cleanup_complete,true);
const historical = json(oldD,'docs/development/DEV-07/evidence/final/RESULT.json');
a.deepEqual(result.legacy_counts,historical.legacy_counts);
a.deepEqual([result.old_A_N_rows,result.old_R2_rows,result.historical_isolated_invocations],[35,14,17]);
const ordinary = [...read(d,f+'legacy/regression/logs/workspace_tests.stdout.txt').toString()
    .matchAll(/^test (\S+) \.\.\. ok\r?$/gm)].map(m=>m[1]);
a.equal(ordinary.length,286);
a.deepEqual([...ordinary].sort(),[...result.ordinary_names].sort());
for (const name of historical.ordinary_names) {
    const i=ordinary.indexOf(name);
    a(i>=0,name);
    ordinary.splice(i,1);
}
a.equal(ordinary.length,5);
const isolated = Object.values(result.isolated_name_executions);
a.deepEqual([isolated.length,isolated.reduce((n,x)=>n+x,0)],[11,136]);
const acceptance = json(h,p+'ACCEPTANCE_RESULTS.json');
a.deepEqual([acceptance.original_A_R_rows.length,acceptance.R1_rows.length],[68,21]);
for(const row of [...acceptance.original_A_R_rows,...acceptance.R1_rows]) a.equal(row.actual,'PASS',row.id);
const r1 = json(d,f+'r1/RESULT.json');
const same = r1.cases.find(row=>row.id==='R1-T02-same-db');
a(same.same_database&&same.actual_executor_commit&&same.read_only_facts_unchanged);
for(const [file, pattern] of [
    ['r1/cases/R1-T02-same-db/migration.stdout.txt', /R1_REAL_EXECUTOR_COMMITTED version=1 state=Applied compatible=true/],
    ['r1/cases/R1-T02-same-db/startup.stdout.txt',/blocker=DatabaseAuthorityUnavailable progress=PrerequisitesVerified exit=69 .*ready=false snapshot_published=false/],
    ['r1/logs/R1-T02-same-db-actual-commit.stdout.txt',/^9\r?\n1\|[^\n]+\|APPLIED\|t/m]
]) {
    const bytes=read(d,f+file);
    a.match(bytes.toString(),pattern);
    a.equal(sha(bytes),outputs.find(o=>o.path===f+file).sha256);
}
console.log(JSON.stringify({x,d,h,c,pins,productDelta,sourceEntries:xt.size,deliveryEntries:dt.size,
    outputEntries:additions.length,handoffAdditions:ht.size-dt.size,steps:result.steps.length,
    ordinary:286,historicalOrdinary:historical.ordinary_names.length,isolated:11,invocations:136,
    originalRows:68,r1Rows:21,sameDatabase:true},null,2));
