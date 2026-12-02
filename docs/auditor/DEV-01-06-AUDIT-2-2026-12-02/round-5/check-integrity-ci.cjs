const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const repo = path.resolve('.dev01-checkout').replaceAll('\\', '/');
function git(...args) {
    const r = spawnSync('git', ['-c', 'safe.directory=' + repo, '-c', 'core.longpaths=true', '-C', repo, ...args],
        { maxBuffer: 16 * 1024 * 1024 });
    assert.equal(r.status, 0, r.stderr?.toString());
    return r.stdout;
}
const publication = '10745765962cbf7c9b96a60e98350b8a0a9cd2f3';
const control = 'ce689f61ea60a05ea6d5ac37ff6db44d6b51a4fa';
const base = 'docs/development/DEV-06/CORRECTION-R2/';
const integrity = base + 'evidence/final-integrity/';
const runPath = base + 'ci/run-46879428212/';
const read = file => git('show', publication + ':' + file);
const digest = bytes => createHash('sha256').update(bytes).digest('hex');
const run = JSON.parse(read(runPath + 'RUN.json'));
const jobs = JSON.parse(read(runPath + 'JOBS.json'));
const artifacts = JSON.parse(read(runPath + 'ARTIFACTS.json'));
assert.equal(run.id, 46879428212);
assert.equal(run.head_sha, control);
assert.equal(run.conclusion, 'success');
assert(jobs.jobs.some(j => j.id === 143454200723 && j.conclusion === 'success'));
assert(artifacts.artifacts.some(a => a.id === 15602137419 && a.digest ===
    'sha256:6947512b0b688fa1c7975ed9a6b3ce6df39c1da7691399622d7875c71b3cc51a'));
const manifest = JSON.parse(read(integrity + 'FILE_HASHES.json'));
const comparison = [];
for (const name of ['FILE_HASHES.json', 'INTEGRITY_RESULT.json', 'FULL_TREE_MATRIX.ndjson', 'QUALIFIED_ARTIFACT_HASHES.ndjson']) {
    const published = read(integrity + name);
    const local = fs.readFileSync(path.join('audit2-independent-work/round-5-recomputed', name));
    assert.deepEqual(published, local, name);
    if (name !== 'FILE_HASHES.json') assert.equal(digest(published), manifest[name], name);
    comparison.push({ file: name, publishedBlobSha256: digest(published), exactByteMatch: true });
}
assert.deepEqual(JSON.parse(read(integrity + 'EXACT_CANDIDATE_BINDING.json')),
    JSON.parse(git('show', control + ':' + integrity + 'EXACT_CANDIDATE_BINDING.json')));
console.log(JSON.stringify({ publication, control, run: run.id, job: 143454200723, artifact: 15602137419, comparison }, null, 2));
