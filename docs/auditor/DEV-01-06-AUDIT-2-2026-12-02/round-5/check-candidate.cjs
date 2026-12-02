const assert = require('node:assert/strict');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const repo = path.resolve('.dev01-checkout').replaceAll('\\', '/');
function git(...args) {
    const r = spawnSync('git', ['-c', 'safe.directory=' + repo, '-c', 'core.longpaths=true', '-C', repo, ...args],
        { maxBuffer: 64 * 1024 * 1024 });
    assert.equal(r.status, 0, r.stderr?.toString());
    return r.stdout.toString();
}
function tree(ref) {
    return new Map(git('ls-tree', '-rz', ref).split('\0').filter(Boolean).map(row => {
        const tab = row.indexOf('\t');
        return [row.slice(tab + 1), row.slice(0, tab)];
    }));
}
const boundAt = 'ce689f61ea60a05ea6d5ac37ff6db44d6b51a4fa';
const bindingPath = 'docs/development/DEV-06/CORRECTION-R2/evidence/final-integrity/EXACT_CANDIDATE_BINDING.json';
const binding = JSON.parse(git('show', boundAt + ':' + bindingPath));
const m = 'd374827c65771fe27d97251aa7688d7b77e88b35';
const d = '79dbc24efb5321bbffeb9e4b58e61fab88e53a82';
const x = '5ea7d559705d36c132706d2bafbe35579a091a76';
assert.deepEqual([binding.source.commit, binding.delivery.commit, binding.candidate.commit], [x, d, m]);
assert.equal(binding.candidate.tree, '99dc22c5391b864486bed72c5f06ebc3d7515489');
for (const v of [binding.source, binding.delivery, binding.candidate]) {
    assert.equal(git('rev-parse', v.commit + '^{tree}').trim(), v.tree);
    assert.equal(git('rev-parse', v.commit + ':docs/d2/v2').trim(), 'edc8f929ceea476e7a3a269e6417b69d10247f5f');
}
const originalCandidate = '5652009cef9e0d66d74512387ded8331736a42de';
const parents = git('rev-list', '--parents', '-n', '1', m).trim().split(' ').slice(1);
assert.deepEqual(parents, [d, originalCandidate]);
assert.equal(binding.main_base, 'c40fefe4fd4641304b2aeb902df1263f8fd292a0');
git('merge-base', '--is-ancestor', binding.main_base, m);
git('merge-base', '--is-ancestor', originalCandidate, m);
const mt = tree(m), dt = tree(d);
assert.equal(dt.size, 8615);
assert.equal(mt.size, 9694);
for (const [file, value] of dt) assert.equal(mt.get(file), value, file);
const rows = [...mt].filter(([file]) => !dt.has(file)).map(([file, value]) => ({path: file, before: null, after: value}));
assert.deepEqual(rows.sort((a, b) => Buffer.compare(Buffer.from(a.path), Buffer.from(b.path))),
    [...binding.allowed_candidate_additions].sort((a, b) => Buffer.compare(Buffer.from(a.path), Buffer.from(b.path))));
assert.equal(rows.length, 1079);
const workflow = '.github/workflows/dev06-independent-qualification.yml';
const prefixes = { auditors: 0, development: 0, workflows: 0 };
for (const row of rows) {
    assert.match(row.after, /^100(?:644|755) blob [0-9a-f]{40}$/);
    if (row.path.startsWith('docs/auditor/')) prefixes.auditors++;
    else if (row.path.startsWith('docs/development/')) prefixes.development++;
    else {
        assert.equal(row.path, workflow);
        prefixes.workflows++;
    }
}
assert.equal(prefixes.workflows, 1);
const control = tree('e915438dedcf5c5becef1385a6839e55740990c1');
const qualifier = 'docs/development/DEV-05-06-CLOSURE/evidence/qualification/';
for (const file of [workflow, qualifier + 'collect_outputs.py', qualifier + 'r2_source_binding.json',
    qualifier + 'collect_failure_diagnostics.py']) assert.equal(mt.get(file), control.get(file), file);
assert.match(git('show', m + ':' + workflow), /^on:\n  push:\n    branches:\n      - auditor\/dev06-approved-qualification\npermissions:\n  contents: read$/m);
console.log(JSON.stringify({ node: process.version, bindingCommit: boundAt, source: x, delivery: d, candidate: m,
    tree: binding.candidate.tree, parents, total: mt.size, preserved: dt.size, added: rows.length, prefixes,
    productOrQualifiedOutputChanges: 0, exactQualificationWorkflowRetained: true }, null, 2));
