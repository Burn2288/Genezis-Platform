#!/usr/bin/env python3
"""Read-only, non-runtime checks; run after packaging: REPO KIT_DIR.

Packaging policy is exercised in a Node VM with an in-memory filesystem,
no process execution and no private signing key. This is not a Core scenario
or an independent signature trust verdict.
"""
import configparser
import copy
import datetime as dt
import hashlib
import importlib.util
import json
import pathlib
import shlex
import subprocess
import sys

UTC = dt.timezone.utc
DAYS30 = dt.timedelta(days=30)


def require(ok, code):
    if not ok:
        raise ValueError(code)


def timestamp(value):
    require(isinstance(value, str) and value.endswith('Z'), 'TIMESTAMP_FORMAT')
    result = dt.datetime.fromisoformat(value[:-1] + '+00:00')
    require(result.utcoffset() == dt.timedelta(0), 'TIMESTAMP_ZONE')
    return result


def read_json(path):
    require(path.is_file() and not path.is_symlink(), 'FILE_OBJECT')
    return json.loads(path.read_bytes())


def signed_windows(auth, registry, continuous):
    require(len(registry['issuers']) == 1, 'ISSUER_COUNT')
    issuer = registry['issuers'][0]
    require(issuer['revoked'] is False, 'ISSUER_REVOKED')
    require((auth['issuer_id'], auth['key_id']) ==
            (issuer['issuer_id'], issuer['key_id']), 'ISSUER_BINDING')
    spans = [timestamp(auth['expires_at']) - timestamp(auth['issued_at']),
             timestamp(issuer['expires_at']) - timestamp(issuer['not_before'])]
    if continuous:
        require(spans == [DAYS30, DAYS30], 'CONTINUOUS_WINDOW')
    else:
        # Original operator package defaults, including its start skew.
        require(spans == [dt.timedelta(seconds=3601), dt.timedelta(seconds=3660)],
                'DEFAULT_CHANGED')
    return spans


def renewal_boundaries(repo):
    spec = importlib.util.spec_from_file_location('ft_context_check', repo / 'deploy/vds/ft_context.py')
    require(spec is not None and spec.loader is not None, 'CONTEXT_MODULE')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    now = dt.datetime(2026, 12, 12, tzinfo=UTC)
    original = {'deployment_id': 'isolated-check', 'release_id': 'isolated-check',
                'authoritative_utc': '2026-12-11T00:00:00Z',
                'authoritative_until_utc': '2026-12-11T00:05:00Z'}
    saved = copy.deepcopy(original)
    for seconds in [1, 299, 300, 301, 2592000]:
        expiry = now + dt.timedelta(seconds=seconds)
        result = module.renew(original, now, expiry)
        require(original == saved and result is not original, 'RENEW_MUTATED_INPUT')
        require({k: v for k, v in result.items() if not k.startswith('authoritative_')} ==
                {k: v for k, v in original.items() if not k.startswith('authoritative_')},
                'RENEW_BINDING_CHANGED')
        start, end = timestamp(result['authoritative_utc']), timestamp(result['authoritative_until_utc'])
        require(start <= now < end <= expiry and dt.timedelta(0) < end - start <= dt.timedelta(seconds=300),
                'RENEW_WINDOW')
    for when, expiry in [(now, now), (now, now - dt.timedelta(seconds=1)),
                         (now.replace(tzinfo=None), now + DAYS30),
                         (now, (now + DAYS30).replace(tzinfo=None))]:
        try:
            module.renew(original, when, expiry)
        except Exception:
            pass
        else:
            raise ValueError('RENEW_ACCEPTED_INVALID_TIME')
    require(original == saved, 'RENEW_NEGATIVE_MUTATION')


def unit(path):
    parser = configparser.ConfigParser(interpolation=None, strict=False)
    parser.optionxform = str
    parser.read_string(path.read_text())
    return parser


def units_and_inventory(repo, kit):
    entries = {}
    for line in (kit / 'KIT_SHA256SUMS').read_text().splitlines():
        digest, name = line.split('  ', 1)
        relative = pathlib.PurePosixPath(name)
        require(not relative.is_absolute() and '..' not in relative.parts and name not in entries,
                'INVENTORY_PATH')
        file = kit / relative
        require(file.is_file() and not file.is_symlink() and file.resolve().is_relative_to(kit),
                'INVENTORY_FILE_OBJECT')
        require(hashlib.sha256(file.read_bytes()).hexdigest() == digest, 'INVENTORY_DIGEST')
        entries[name] = digest
    names = ['ft_context.py', 'genezis-ft-context.service', 'genezis-ft-context.timer',
             'genezis-ft-restore.service', 'genezis-ft.service']
    for name in names:
        rel = 'deploy/vds/' + name
        require(rel in entries, 'UNSIGNED_CONTINUOUS_COMPONENT')
        data = (kit / rel).read_bytes()
        require(hashlib.sha256(data).hexdigest() == entries[rel], 'COMPONENT_DIGEST')
        require(data == (repo / rel).read_bytes(), 'COMPONENT_SOURCE_MISMATCH')
    timer = unit(kit / 'deploy/vds/genezis-ft-context.timer')
    period = timer['Timer']['OnUnitActiveSec']
    require(period in ('120', '120s', '2min', '2m'), 'TIMER_PERIOD')
    require(timer['Timer'].get('Unit', 'genezis-ft-context.service') == 'genezis-ft-context.service',
            'TIMER_TARGET')
    for name, flag in [('genezis-ft-context.service', '--refresh-context'),
                       ('genezis-ft-restore.service', '--restore')]:
        service = unit(kit / 'deploy/vds' / name)
        section = service['Service']
        require(section['Type'] == 'oneshot' and section.get('User', 'root') == 'root', 'SERVICE_IDENTITY')
        command = shlex.split(section['ExecStart'])
        require(command[-2:] == [flag, '/etc/genezis/ft-release-public.pem'] and
                pathlib.PurePosixPath(command[0]).name == 'ft_restart.sh', 'SERVICE_COMMAND')
        require(section.get('PrivateMounts', 'no').lower() in ('no', 'false', '0'), 'HOST_NAMESPACE')
        require('MemoryMax' in section and 'TasksMax' in section, 'SERVICE_RESOURCE_LIMIT')
    core = unit(kit / 'deploy/vds/genezis-ft.service')
    require('genezis-ft-restore.service' in core['Unit']['Requires'].split() and
            'genezis-ft-restore.service' in core['Unit']['After'].split(), 'RESTORE_ORDER')
    require('GENEZIS_FT_PROFILE=operator-v1' in shlex.split(core['Service']['Environment']), 'CORE_PROFILE')


# Execute the actual package program, not source-string assertions. Every write
# and child process is intercepted. Only the retained public binaries are read.
PACKAGE_PROBE = r'''
const fs = require('node:fs'), vm = require('node:vm'), path = require('node:path'), crypto = require('node:crypto');
(async()=>{
 const [repo,kit]=process.argv.slice(1);
 const shell=fs.readFileSync(path.join(repo,'scripts/release/ft_package.sh'),'utf8');
 const begin=shell.indexOf("<<'JS'\n"),end=shell.lastIndexOf('\nJS');
 if(begin<0||end<begin)throw Error('PACKAGE_ENVELOPE');
 const source=shell.slice(begin+7,end);
 const actual=JSON.parse(fs.readFileSync(path.join(kit,'operator/provenance.json')));
 const reg=JSON.parse(fs.readFileSync(path.join(kit,'operator/release-trust.json')));
 const auth=JSON.parse(fs.readFileSync(path.join(kit,'operator/release-authorization.json')));
 const publicKey=crypto.createPublicKey({key:{kty:'OKP',crv:'Ed25519',x:reg.issuers[0].public_key},format:'jwk'});
 const canonical=v=>v===null||typeof v!=='object'?JSON.stringify(v):Array.isArray(v)?'['+v.map(canonical).join(',')+']':'{'+Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+canonical(v[k])).join(',')+'}';
 const unsigned={...auth};delete unsigned.signature;
 const authSignature=Buffer.from(auth.signature,'base64url');
 const changed={...unsigned,expires_at:'2099-01-01T00:00:00.000Z'};
 const badSignature=Buffer.from(authSignature);badSignature[0]^=1;
 if(crypto.verify(null,Buffer.from(canonical(changed)),publicKey,authSignature) ||
    crypto.verify(null,Buffer.from(canonical(unsigned)),publicKey,badSignature))throw Error('SIGNATURE_NEGATIVE');
 if(!crypto.verify(null,Buffer.from(canonical(unsigned)),publicKey,authSignature) ||
    !crypto.verify(null,fs.readFileSync(path.join(kit,'KIT_SHA256SUMS')),publicKey,fs.readFileSync(path.join(kit,'KIT_SIGNATURE'))))throw Error('KIT_SIGNATURE');
 const core=fs.readFileSync(path.join(kit,'runtime/bin/genezis-core'));
 const helper=fs.readFileSync(path.join(kit,'operator/genezis-ft-base'));
 const cli=fs.readFileSync(path.join(kit,'operator/genezis-ft-initial-trust'));
 const hash=b=>crypto.createHash('sha256').update(b).digest('hex');
 const results=[];
 for(const env of [{},{GENEZIS_FT_PROFILE:'operator-v1'},
    {GENEZIS_FT_CONTINUOUS:'1',GENEZIS_FT_PROFILE:'operator-v1'},
    {GENEZIS_FT_CONTINUOUS:'1'},
    {GENEZIS_FT_CONTINUOUS:'1',GENEZIS_FT_PROFILE:'production'},
    {GENEZIS_FT_CONTINUOUS:'unknown',GENEZIS_FT_PROFILE:'operator-v1'}]){
  const nodes=new Map();
  const add=(p,b,mode=0o644)=>{nodes.set(p,{b:b===null?null:Buffer.from(b),mode});for(let q=path.dirname(p);!nodes.has(q);q=path.dirname(q)){nodes.set(q,{b:null,mode:0o755});if(q==='/')break;}};
  const input={repo:'/repo',core:'/core',base_helper:'/helper',initial_trust_cli:'/cli',
    initial_trust_cli_sha256:hash(cli),base_helper_sha256:hash(helper),web:'/web',
    phase0:'/sql0',schema10:'/sql1',schema11:'/sql2',schema3:'/sql3',operator_key:'/key',
    deployment_id:'isolated-check',release_id:'isolated-check',source_commit:actual.source,
    source_tree:actual.tree,source_epoch:1765497600};
  add('/input',JSON.stringify(input));add('/core',core);add('/helper',helper);add('/cli',cli);
  add('/key','NO_PRIVATE_KEY',0o600);add('/web/index.html','isolated');
  for(let n=0;n<4;n++)add('/sql'+n,'isolated');
  for(const rel of ['Cargo.lock','apps/mini-app/package-lock.json','apps/mini-app/vendor-lock.json'])add('/repo/'+rel,fs.readFileSync(path.join(repo,rel)));
  // Public deployment files are available to the packaging program read-only.
  for(const root of ['deploy/vds','scripts/release'])for(const n of fs.readdirSync(path.join(repo,root))){const p=path.join(repo,root,n);if(fs.statSync(p).isFile())add('/repo/'+root+'/'+n,fs.readFileSync(p));}
  const get=p=>{const v=nodes.get(p);if(!v)throw Error('PROBE_MISSING_FILE');return v;};
  const fakefs={existsSync:p=>nodes.has(p),readFileSync:p=>get(p).b,
    lstatSync:p=>{const v=get(p);return {uid:1000,mode:v.mode,isFile:()=>v.b!==null,isDirectory:()=>v.b===null,isSymbolicLink:()=>false};},
    statSync:p=>fakefs.lstatSync(p),
    readdirSync:p=>[...nodes.keys()].filter(q=>path.dirname(q)===p&&q!==p).map(q=>path.basename(q)),
    mkdirSync:(p,o)=>{if(nodes.has(p)&&!o?.recursive)throw Error();add(p,null,o?.mode||0o755);},
    writeFileSync:(p,b,o)=>{if(o?.flag==='wx'&&nodes.has(p))throw Error();add(p,b,o?.mode||0o644);},
    chmodSync:(p,m)=>{get(p).mode=m;},
    cpSync:(a,b)=>{for(const [p,v] of [...nodes])if(p===a||p.startsWith(a+'/'))add(b+p.slice(a.length),v.b,v.mode);}};
  const fakecrypto={...crypto,createPrivateKey:()=>({asymmetricKeyType:'ed25519'}),
    createPublicKey:()=>({export:()=>({x:'isolated-public-key'})}),sign:()=>Buffer.alloc(64)};
  const proc={argv:['node','probe','/input','/output'],env,getuid:()=>1000,exitCode:0};
  const context=vm.createContext({Buffer,process:proc,console:{log:()=>{},error:()=>{}},Date});
  const mod=new vm.SourceTextModule(source,{context});
  await mod.link(async name=>{
    const value={'node:fs':fakefs,'node:path':path,'node:crypto':fakecrypto,
      'node:child_process':{execFileSync:(cmd,args)=>{if(cmd!=='tar')throw Error('PROCESS_FORBIDDEN');add('/output.tar.gz','isolated');return Buffer.alloc(0);}}}[name];
    if(!value)throw Error('IMPORT_FORBIDDEN');
    const names=['default',...Object.keys(value)];
    return new vm.SyntheticModule(names,function(){this.setExport('default',value);for(const k of Object.keys(value))this.setExport(k,value[k]);},{context});
  });
  await mod.evaluate();
  results.push({env,exit:proc.exitCode||0,auth:nodes.has('/output/operator/release-authorization.json')?JSON.parse(get('/output/operator/release-authorization.json').b):null,
    registry:nodes.has('/output/operator/release-trust.json')?JSON.parse(get('/output/operator/release-trust.json').b):null});
 }
 process.stdout.write(JSON.stringify(results));
})().catch(()=>{console.error('PACKAGE_BEHAVIOR_PROBE_FAILED');process.exitCode=1;});
'''


def packaging_policy(repo, kit):
    probe = subprocess.run(['node', '--experimental-vm-modules', '-e', PACKAGE_PROBE,
                            str(repo), str(kit)], capture_output=True, timeout=90, check=False)
    require(probe.returncode == 0, 'PACKAGE_PROBE_FAILED')
    results = json.loads(probe.stdout)
    require(len(results) == 6, 'PACKAGE_PROBE_COUNT')
    for index, result in enumerate(results):
        if index < 3:
            require(result['exit'] == 0, 'PACKAGE_PROBE_VALID_REJECTED')
            signed_windows(result['auth'], result['registry'], index == 2)
        elif result['exit'] == 0:
            signed_windows(result['auth'], result['registry'], False)


def main():
    require(len(sys.argv) == 3, 'USAGE_REPO_KIT_DIR')
    repo, kit = [pathlib.Path(p).resolve(strict=True) for p in sys.argv[1:]]
    auth = read_json(kit / 'operator/release-authorization.json')
    registry = read_json(kit / 'operator/release-trust.json')
    signed_windows(auth, registry, True)
    # One-second overflow, zero lifetime and revocation must all fail our
    # signed-document boundary check; do not modify the actual kit.
    for delta in [dt.timedelta(seconds=1), -DAYS30]:
        invalid = copy.deepcopy(auth)
        invalid['expires_at'] = (timestamp(auth['expires_at']) + delta).isoformat().replace('+00:00', 'Z')
        try:
            signed_windows(invalid, registry, True)
        except ValueError:
            pass
        else:
            raise ValueError('NEGATIVE_SIGNED_WINDOW')
    revoked = copy.deepcopy(registry)
    revoked['issuers'][0]['revoked'] = True
    try:
        signed_windows(auth, revoked, True)
    except ValueError:
        pass
    else:
        raise ValueError('NEGATIVE_REVOCATION')
    units_and_inventory(repo, kit)
    renewal_boundaries(repo)
    packaging_policy(repo, kit)
    print('FT_CONTINUOUS_STATIC_CHECKS_OK')


if __name__ == '__main__':
    try:
        main()
    except Exception as failure:
        # No inputs, signatures, paths or underlying exception text in output.
        code = str(failure) if type(failure) is ValueError else 'CHECK_FAILED'
        if not code.replace('_', '').isalnum() or len(code) > 80:
            code = 'CHECK_FAILED'
        print('FT_CONTINUOUS_STATIC_CHECKS_FAILED:' + code, file=sys.stderr)
        raise SystemExit(1)
