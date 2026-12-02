const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const path = require('node:path');
const repo = path.resolve('.dev01-checkout').replaceAll('\\', '/');
function git(...args) {
    const r = spawnSync('git', ['-c', 'safe.directory=' + repo, '-c',
        'core.longpaths=true', '-C', repo, ...args], { maxBuffer: 64 * 1024 * 1024 });
    assert.equal(r.status, 0, r.stderr?.toString());
    return r.stdout;
}
const candidate = '5652009cef9e0d66d74512387ded8331736a42de';
const source = 'c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c';
const evidence = 'fe5c3a4ee52a356b8d80c3e927da32b3a3916d22';
const ledger = JSON.parse(git('show', evidence + ':docs/development/DEV-05-06-CLOSURE/evidence/audit-scope/SCOPE_LEDGER.json'));
function tree(ref) {
    const entries = git('ls-tree', '-rz', ref).toString().split('\0').filter(Boolean);
    return new Map(entries.map(row => {
        const tab = row.indexOf('\t');
        return [row.slice(tab + 1), row.slice(0, tab)];
    }));
}
const paths = tree(candidate);
for (const item of ledger.normative_inputs) {
    assert.equal(paths.get(item.path), [item.mode, item.type, item.blob].join(' '));
    assert.equal(createHash('sha256').update(git('cat-file', 'blob', item.blob)).digest('hex'), item.sha256);
}
const packages = ledger.packages.map(pkg => {
    const historical = tree(pkg.source);
    const delivered = tree(pkg.delivery);
    assert.equal(git('rev-parse', pkg.source + '^{tree}').toString().trim(), pkg.source_tree);
    assert.equal(git('rev-parse', pkg.delivery + '^{tree}').toString().trim(), pkg.delivery_tree);
    for (const [file, entry] of historical) assert.equal(delivered.get(file), entry, file);
    const actual = [...new Set([...historical.keys(), ...paths.keys()])].filter(file =>
        pkg.scope_prefixes.some(prefix => file === prefix || file.startsWith(prefix + '/')) &&
        historical.get(file) !== paths.get(file)).sort();
    return { package: pkg.package, source: pkg.source, delivery: pkg.delivery,
        historicalSourcePreserved: historical.size, ledgerChanges: pkg.changed_scope_paths_since_accepted_source,
        actualChanges: actual };
});
const previous = tree(source + '^');
const current = tree(source);
const changed = [...new Set([...previous.keys(), ...current.keys()])].filter(file => previous.get(file) !== current.get(file));
assert.deepEqual(changed, ['crates/runtime/src/secret_resolver/linux/tests.rs']);
for (const ref of [candidate, source, '9a4a228a68ade0fac5896c57de201175dd2f12d7',
    '5d1c3262e936c5a2bb3f8cdb1743cee099103842']) {
    assert.equal(git('rev-parse', ref + ':docs/d2/v2').toString().trim(), ledger.frozen_D2_subtree);
}
git('merge-base', '--is-ancestor', 'c40fefe4fd4641304b2aeb902df1263f8fd292a0', candidate);
console.log(JSON.stringify({ node: process.version, git: git('--version').toString().trim(),
    candidate, source, normativeInputs: ledger.normative_inputs, packages, correctionDelta: changed }, null, 2));
