const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { spawnSync } = require('node:child_process');

const repo = path.resolve('.dev01-checkout').replaceAll('\\', '/');
function git(...args) {
    const result = spawnSync('git', ['-c', 'safe.directory=' + repo,
        '-c', 'core.longpaths=true', '-C', repo, ...args], { maxBuffer: 64 * 1024 * 1024 });
    assert.equal(result.status, 0, result.stderr?.toString());
    return result.stdout;
}
const hash = bytes => crypto.createHash('sha256').update(bytes).digest('hex');
const q = '.closure-audit-ci/run-46539878509/artifacts/dev06-independent-x6-46539878509-1';
const i = '.closure-audit-ci/run-46856371488/artifacts/dev06-final-integrity-46856371488-1';
const recomputed = 'audit2-independent-work/recomputed';
const candidate = '5652009cef9e0d66d74512387ded8331736a42de';
const source = 'c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c';
const evidence = 'docs/development/DEV-06/evidence/final/';
const matrix = fs.readFileSync(path.join(recomputed, 'QUALIFIED_ARTIFACT_HASHES.ndjson'), 'utf8')
    .trim().split('\n').map(JSON.parse);
assert.equal(matrix.length, 1435);
assert.equal(new Set(matrix.map(row => row.path)).size, 1435);
for (const row of matrix) {
    assert(row.path.startsWith(evidence));
    const file = path.join(q, 'evidence', row.path.slice(evidence.length));
    assert.equal(hash(fs.readFileSync(file)), row.sha256, row.path);
}
const integrityFiles = ['FULL_TREE_MATRIX.ndjson', 'QUALIFIED_ARTIFACT_HASHES.ndjson'];
const localManifest = JSON.parse(fs.readFileSync(path.join(i, 'FILE_HASHES.json')));
for (const name of integrityFiles) {
    const original = hash(fs.readFileSync(path.join(i, name)));
    assert.equal(original, localManifest[name], name);
    assert.equal(original, hash(fs.readFileSync(path.join(recomputed, name))), name);
}
const requirements = JSON.parse(fs.readFileSync(path.join(q, 'evidence/REQUIREMENTS_RESULTS.json')));
assert.equal(new Set(requirements.map(row => row.id)).size, 35);
const accepted = JSON.parse(git('show', source + ':docs/development/DEV-06/evidence/test_requirements.json'))
    .accepted209_tests;
const stdout = fs.readFileSync(path.join(q, 'evidence/legacy/regression/logs/workspace_tests.stdout.txt'), 'utf8');
const counts = new Map();
const tests = Array.from(stdout.matchAll(/^test (\S+) \.\.\. ok\r?$/gm), match => match[1]);
assert.equal(tests.length, 254);
for (const name of tests) counts.set(name, (counts.get(name) || 0) + 1);
assert.equal(accepted.length, 209);
for (const name of accepted) {
    const available = counts.get(name) || 0;
    assert(available > 0, 'Unmatched accepted test occurrence: ' + name);
    counts.set(name, available - 1);
}
console.log(JSON.stringify({ node: process.version, candidate, source, artifactFiles: matrix.length,
    integrityFiles, uniqueRequirements: 35, ordinary: tests.length, acceptedWithMultiplicity: accepted.length }, null, 2));
