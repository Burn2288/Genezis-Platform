const a = require('node:assert/strict');
const fs = require('node:fs');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const repo = require('node:path').resolve('.dev07-control').replaceAll('\\', '/');
function git(...args) {
    const r = spawnSync('git', ['-c', 'safe.directory=' + repo, '-C', repo, ...args], { maxBuffer: 128 << 20 });
    a.equal(r.status, 0, r.stderr.toString());
    return r.stdout;
}
const x = '47b4d2a5f5d2adaad8f8f586b62a15f5de82e567';
const d = 'a992803db40bfaf3d5b60085b69389079acf885f';
const c = '5c4c6b66041321c535ca8f27e7c4d23684a4b9c9';
const p = 'docs/development/DEV-07/';
const f = p + 'evidence/final/';
const read = (ref, file) => git('show', ref + ':' + file);
const json = (ref, file) => JSON.parse(read(ref, file));
const sha = data => createHash('sha256').update(data).digest('hex');
const binding = json(c, p + 'qualification/control_binding.json');
a.equal(binding.source, x);
a.equal(binding.tree, '6a89495e5dc7c401b50ce5126d136a142660d9ea');
const wf = '.github/workflows/dev07-qualification.yml';
for (const ref of [x,c]) a.equal(sha(read(ref, wf)), binding.workflow_sha256);
for (const [file, digest] of Object.entries(binding.program_sha256)) a.equal(sha(read(x,file)), digest, file);
const j = json(d, f + 'RESULT.json');
a.equal(j.workflow_sha, c);
a.equal(j.binding_sha256, sha(read(c, p + 'qualification/control_binding.json')));
a.equal(j.steps.length, 30);
a(j.steps.every(s => s.actual_exit === s.expected_exit));
a.equal(j.privacy_blocked, false);
a.equal(j.cleanup_complete, true);
a.deepEqual(j.missing_outputs, []);
a.deepEqual(j.legacy_counts, {accepted_rust:209,audit:9,audit86:86,cli:89,dev02_vectors:151,
    dev03_variants:66,directory:49,extra:31,findings:12,path:35,utc:106});
a.deepEqual([j.old_A_N_rows,j.old_R2_rows,j.historical_isolated_invocations],[35,14,17]);
const delivery = new Set(git('ls-tree','-rz','--name-only',d).toString().split('\0'));
const groupCounts = {};
const rows = json(d,f+'REQUIREMENTS_RESULTS.json');
for (const row of rows) {
    a.equal(row.actual_exit, 0, row.id);
    a(row.expected && row.normative_source && row.scope && row.evidence.length, row.id);
    for (const file of row.evidence) a(delivery.has(f+file), file);
    groupCounts[row.group] = (groupCounts[row.group] || 0) + 1;
}
a.equal(Object.keys(groupCounts).sort().join(''), 'ABCDEFGHIJKLMNOPQR');
const cleanup = {};
for (const label of ['postgres','expired','no_tls','s2-operator']) {
    const r = json(d,f+label+'/CLEANUP.json');
    a.equal(r.status, 'CLEANUP_COMPLETE');
    a.deepEqual(r.failures, []);
    a.match(read(d,f+label+'/logs/server-version.stdout.txt').toString().trim(), /^postgres \(PostgreSQL\) 16\.8\b/);
    for (const row of r.absence_checks) a.equal(row.actual_exit,row.expected_exit);
    cleanup[label]=r.absence_checks.length;
}
const provenance = json(x,p+'evidence/CHIEF_OFFICIAL_CRATE_REVIEW.json');
for (const [crate, record] of Object.entries(provenance.official_archives))
    a.equal(sha(fs.readFileSync('.dev07-review/upstream/'+crate+'-0.8.3.crate')), record.sha256);
const changed = [];
let compared = 0;
const records = git('ls-tree','-rz',x,'vendor/sqlx-core','vendor/sqlx-postgres').toString().split('\0').filter(Boolean);
for (const record of records) {
    const [meta,file] = record.split('\t');
    const upstream = 'audit2-independent-work/dev07/upstream/' + file.slice('vendor/'.length);
    if (!fs.existsSync(upstream)) continue;
    compared++;
    const before = fs.readFileSync(upstream);
    const oid = createHash('sha1').update('blob '+before.length+'\0').update(before).digest('hex');
    if (oid === meta.split(' ')[2]) continue;
    const patch = provenance.only_declared_patches.find(v => file === 'vendor/'+v.crate+'/'+v.path);
    a(patch, file);
    a.equal(sha(before),patch.before_sha256);
    a.equal(sha(read(x,file)),patch.after_sha256);
    changed.push(file);
}
a.equal(compared,204);
a.equal(changed.length,2);
console.log(JSON.stringify({x,d,c,checkedRunnerPrograms:Object.keys(binding.program_sha256).length,
    groups:groupCounts, cleanup, qualifiedSteps:j.steps.length, legacy:j.legacy_counts,
    vendorUpstreamFilesCompared:compared, declaredVendorChanges:changed},null,2));
