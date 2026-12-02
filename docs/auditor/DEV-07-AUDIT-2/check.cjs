const a = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const repo = require('node:path').resolve('.dev07-control').replaceAll('\\', '/');
function git(args, input) {
    const r = spawnSync('git', ['-c', 'safe.directory=' + repo, '-c', 'core.longpaths=true', '-C', repo, ...args],
        { input, maxBuffer: 128 * 1024 * 1024 });
    a.equal(r.status, 0, r.stderr.toString());
    return r.stdout;
}
const x = '47b4d2a5f5d2adaad8f8f586b62a15f5de82e567';
const d = 'a992803db40bfaf3d5b60085b69389079acf885f';
const h = '9dc0c7f92c0165d1815a06f91a07dffe5beb9ca1';
const c = '5c4c6b66041321c535ca8f27e7c4d23684a4b9c9';
const p = 'docs/development/DEV-07/';
const out = p + 'evidence/final/';
function tree(ref) {
    return new Map(git(['ls-tree', '-rz', ref]).toString().split('\0').filter(Boolean).map(row => {
        const tab = row.indexOf('\t');
        return [row.slice(tab + 1), row.slice(0, tab)];
    }));
}
const json = (ref, file) => JSON.parse(git(['show', ref + ':' + file]));
const pins = [x, d, h, c].map(ref => git(['rev-parse', ref + '^{tree}']).toString().trim());
a.deepEqual(pins, ['6a89495e5dc7c401b50ce5126d136a142660d9ea', '0328fbea9bf3d09703d59d2ec9cde69a8cfdcadf',
    'ac21bf5e31fc2aaca826d0d160a4a6521566be73', '3284e49890572ac8f29f75ba4d506443528a1926']);
const xt = tree(x), dt = tree(d), ht = tree(h);
a.deepEqual([xt.size, dt.size, ht.size], [14873, 19603, 19627]);
for (const [f, row] of xt) a.equal(dt.get(f), row, f);
for (const [f, row] of dt) a.equal(ht.get(f), row, f);
const added = [...dt.keys()].filter(f => !xt.has(f)).sort();
const outputs = json(h, p + 'evidence/qualification-run-46917495160/DELIVERY_OUTPUTS.json');
a.deepEqual(added, outputs.map(v => v.path).sort());
a(added.every(f => f.startsWith(out)));
const inputs = json(d, out + 'SOURCE_INPUTS.json');
function verify(records, expected) {
    a.equal(new Set(records.map(r => r.path)).size, records.length);
    for (let i = 0; i < records.length; i += 75) {
        const part = records.slice(i, i + 75);
        const bytes = git(['cat-file', '--batch'], part.map(r => r.git_blob ?? r.blob).join('\n') + '\n');
        let offset = 0;
        for (const row of part) {
            const id = row.git_blob ?? row.blob;
            a.equal(expected.get(row.path), [row.mode, row.type, id].join(' '), row.path);
            const end = bytes.indexOf(10, offset);
            const [oid, type, raw] = bytes.toString('ascii', offset, end).split(' ');
            const n = Number(raw);
            a(oid === id && type === 'blob' && Number.isSafeInteger(n), row.path);
            offset = end + 1;
            a.equal(createHash('sha256').update(bytes.subarray(offset, offset + n)).digest('hex'), row.sha256, row.path);
            offset += n;
            a.equal(bytes[offset++], 10);
        }
        a.equal(offset, bytes.length);
    }
}
a.equal(inputs.length, 14873);
verify(inputs, xt);
verify(outputs, dt);
for (const ref of [x, d, h]) a.equal(git(['rev-parse', ref + ':docs/d2/v2']).toString().trim(), 'edc8f929ceea476e7a3a269e6417b69d10247f5f');
const requirements = json(d, out + 'REQUIREMENTS_RESULTS.json');
a.equal(requirements.length, 68);
a.equal(new Set(requirements.map(r => r.id)).size, 68);
a(requirements.every(r => r.actual === 'PASS' && r.source === x && r.tree === pins[0]));
const cleanup = json(d, out + 'postgres/CLEANUP.json');
a.equal(cleanup.status, 'CLEANUP_COMPLETE');
a.deepEqual(cleanup.failures, []);
console.log(JSON.stringify({ x,d,h,c,pins,inputs:inputs.length,outputs:outputs.length,handoffAdditions:ht.size-dt.size,
    requirementRows:requirements.length, cleanup:cleanup.status }, null, 2));
