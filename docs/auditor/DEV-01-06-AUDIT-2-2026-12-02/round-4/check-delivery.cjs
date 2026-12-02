const assert = require('node:assert/strict');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const repo = path.resolve('.dev01-checkout').replaceAll('\\', '/');
function gitBytes(args, input) {
    const r = spawnSync('git', ['-c', 'safe.directory=' + repo, '-c', 'core.longpaths=true', '-C', repo, ...args],
        { maxBuffer: 128 * 1024 * 1024, input });
    assert.equal(r.status, 0, r.stderr?.toString());
    return r.stdout;
}
const git = (...args) => gitBytes(args).toString();
const x = '5ea7d559705d36c132706d2bafbe35579a091a76';
const d = '79dbc24efb5321bbffeb9e4b58e61fab88e53a82';
const prefix = 'docs/development/DEV-06/evidence/final/';
const evidence = 'docs/development/DEV-06/evidence/';
function tree(ref) {
    return new Map(git('ls-tree', '-rz', ref).split('\0').filter(Boolean).map(row => {
        const tab = row.indexOf('\t');
        return [row.slice(tab + 1), row.slice(0, tab)];
    }));
}
const load = name => JSON.parse(git('show', d + ':' + prefix + name));
const xt = tree(x), dt = tree(d);
const xTree = git('rev-parse', x + '^{tree}').trim(), dTree = git('rev-parse', d + '^{tree}').trim();
assert.equal(xTree, 'b6c88b29f7a08f45c95902fd7b4b1ef78d8c1bc6');
assert.equal(dTree, '443af156a49496721852a3edc6d7d2bdb525c640');
assert.equal(xt.size, 6878);
assert.equal(dt.size, 8615);
for (const [file, value] of xt) assert.equal(dt.get(file), value, file);
const added = [...dt.keys()].filter(file => !xt.has(file)).sort();
const allow = JSON.parse(git('show', x + ':' + evidence + 'artifact_paths.json')).final_paths.sort();
assert.equal(allow.length, 1737);
assert.deepEqual(added, allow);
const result = load('RESULT.json');
assert.equal(result.source_sha, x);
assert.equal(result.source_tree, xTree);
assert.deepEqual(result.missing_allowlisted_outputs, []);
assert.equal(result.steps.length, 13);
for (const step of result.steps) assert.equal(step.actual_exit, step.expected_exit, step.id);
assert.deepEqual(Object.keys(result.output_hashes).map(file => prefix + file).sort(),
    allow.filter(file => file !== prefix + 'RESULT.json'));
const manifest = JSON.parse(git('show', '5cb2769ed45369d9e5c117447569092544f95d0c:' +
    'docs/development/DEV-06/CORRECTION-R2/ci/run-46872915014/REVIEW_MANIFEST.json'));
assert.equal(manifest.run_id, '46872915014');
assert.equal(manifest.workflow_sha, 'e915438dedcf5c5becef1385a6839e55740990c1');
assert.equal(manifest.source, x);
assert.equal(manifest.source_tree, xTree);
assert.deepEqual(manifest.missing_files, []);
assert.deepEqual(manifest.blocked_files, []);
assert.deepEqual(Object.keys(manifest.staged_files).map(file => prefix + file).sort(), allow);
for (let index = 0; index < added.length; index += 75) {
    const files = added.slice(index, index + 75);
    const ids = files.map(file => dt.get(file).split(' ')[2]);
    const batch = gitBytes(['cat-file', '--batch'], ids.join('\n') + '\n');
    let offset = 0;
    for (const [i, file] of files.entries()) {
        const end = batch.indexOf(10, offset);
        const [id, type, rawSize] = batch.toString('ascii', offset, end).split(' ');
        const size = Number(rawSize);
        assert(id === ids[i] && type === 'blob' && Number.isSafeInteger(size), file);
        offset = end + 1;
        const digest = createHash('sha256').update(batch.subarray(offset, offset + size)).digest('hex');
        const relative = file.slice(prefix.length);
        assert.equal(digest, manifest.staged_files[relative], file);
        if (relative !== 'RESULT.json') assert.equal(digest, result.output_hashes[relative], file);
        offset += size;
        assert.equal(batch[offset++], 10);
    }
    assert.equal(offset, batch.length);
}
const sources = load('SOURCE_INPUTS.json');
assert.equal(sources.length, 6878);
assert.equal(new Set(sources.map(v => v.path)).size, 6878);
for (const v of sources) assert.equal(xt.get(v.path), [v.mode, v.type, v.git_blob].join(' '), v.path);
const ordinary = Array.from(git('show', d + ':' + prefix + 'legacy/regression/logs/workspace_tests.stdout.txt')
    .matchAll(/^test (\S+) \.\.\. ok\r?$/gm), m => m[1]);
assert.equal(ordinary.length, 257);
assert.deepEqual([...ordinary].sort(), [...result.rust_tests.ordinary_names].sort());
function requireMultiplicity(names) {
    const available = [...ordinary];
    for (const name of names) {
        const index = available.indexOf(name);
        assert(index >= 0, name);
        available.splice(index, 1);
    }
}
const accepted = JSON.parse(git('show', x + ':' + evidence + 'test_requirements.json')).accepted209_tests;
assert.equal(accepted.length, 209);
requireMultiplicity(accepted);
const historical = JSON.parse(git('show', '9a4a228a68ade0fac5896c57de201175dd2f12d7:' + prefix + 'RESULT.json'))
    .rust_tests.ordinary_names;
assert.equal(historical.length, 254);
requireMultiplicity(historical);
const isolated = [...result.rust_tests.isolated_tests, ...Object.values(result.rust_tests.r2_isolated_tests)];
assert.equal(new Set(isolated).size, 5);
assert(isolated.every(name => !ordinary.includes(name)));
assert.equal(result.rust_tests.discovered_total, 262);
const inventory = [...git('show', d + ':' + prefix + 'logs/test_inventory.stdout.txt').matchAll(/^(\S+): test\r?$/gm)]
    .map(m => m[1]);
assert.deepEqual(inventory.sort(), [...ordinary, ...isolated].sort());
const rows = load('R2_ACCEPTANCE_RESULTS.json');
const requirements = load('REQUIREMENTS_RESULTS.json');
assert.equal(new Set(rows.map(r => r.id)).size, 14);
assert.equal(new Set(requirements.map(r => r.id)).size, 35);
assert(rows.every(r => r.actual === 'PASS' && r.ready === false));
assert(requirements.every(r => r.actual === 'PASS'));
assert.deepEqual(rows.find(r => r.id === 'A2-01-T06').executed_bindings, ['legacy:89CLI+9audit+31extra']);
const legacy = load('legacy/RESULT.json');
assert.equal(legacy.clean_regression.installed_CLI.cases.length, 89);
assert.equal(legacy.audit9.rows.length, 9);
assert.equal(legacy.extra_controls.rows.length, 31);
assert.deepEqual(legacy.audit9.mismatch_ids, []);
assert.deepEqual(legacy.extra_controls.mismatch_ids, []);
const r2 = load('r2/RESULT.json');
assert.equal(r2.cases.length, 10);
assert(r2.cases.every(c => c.status === 'R2_REAL_INSTALLED_CASE_PASS' && !c.ready));
const startup = load('startup/RESULT.json');
assert.equal(startup.cases.length, 5);
assert(startup.cases.every(c => !c.ready));
console.log(JSON.stringify({ x, xTree, d, dTree, sourceEntries: xt.size, deliveryEntries: dt.size,
    exactAddedOutputs: added.length, guardedManifestHashesVerified: added.length,
    declaredOutputHashesVerified: Object.keys(result.output_hashes).length,
    ordinary: ordinary.length, historicalMultiplicity: historical.length, acceptedMultiplicity: accepted.length,
    isolatedNames: isolated.length, requirements: requirements.length, r2Rows: rows.length, nativeInvocations: r2.cases.length + startup.cases.length + 2,
    legacy: result.legacy_counts, node: process.version }, null, 2));
