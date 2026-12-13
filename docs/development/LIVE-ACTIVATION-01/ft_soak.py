"""Isolated full Core test. The only published observations are numeric and fixed codes."""
import hashlib, json, os, re, secrets, shutil, subprocess, tempfile, time, threading
from pathlib import Path
import run_live_activation_ci as m
import run_ft_provisioning as ft

repo = Path.cwd()
tmp = Path(os.environ['RUNNER_TEMP'])
private = Path(tempfile.mkdtemp(prefix='ft-soak-'))
out = tmp / 'metrics'
out.mkdir(mode=0o700)
env = dict(os.environ, RUSTUP_TOOLCHAIN='1.85.0', CARGO_INCREMENTAL='0', CARGO_TARGET_DIR=str(private/'target'), CARGO_PROFILE_TEST_DEBUG='0')
commands = m.Commands(repo, private, env)
containers = []
stop = threading.Event()
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
source = 'a780e49297e478bc6e00c17e57ea34b38db262ac'
tree = 'a41d608c320720262a347c7398e893900db2f87f'
docs = Path(__file__).resolve().parent

def monitor(pg):
    pid = subprocess.check_output(['docker','inspect','-f','{{.State.Pid}}',pg], text=True).strip()
    cg = Path('/sys/fs/cgroup') / Path('/proc',pid,'cgroup').read_text().strip().split('::')[-1].lstrip('/')
    assert int((cg/'memory.max').read_text()) == 512*1024**2
    last = -1
    while not stop.wait(5):
        if not (private/'load.jsonl').exists():
            continue
        lines = (private/'load.jsonl').read_text().splitlines()
        if not lines: continue
        row = json.loads(lines[-1])
        if row['seconds'] <= last: continue
        last = row['seconds']
        stats = dict(line.split() for line in (cg/'memory.stat').read_text().splitlines())
        row.update(pg_bytes=int((cg/'memory.current').read_text()),pg_peak=int((cg/'memory.peak').read_text()),
                   pg_anon=int(stats['anon']),pg_oom=int(dict(line.split() for line in (cg/'memory.events').read_text().splitlines())['oom_kill']))
        assert all(type(v) is int for v in row.values())
        with (out/'samples.jsonl').open('a') as f: print(json.dumps(row),file=f)

try:
    m.provenance(repo, os.environ['GITHUB_SHA'], m.git(repo,'rev-parse','HEAD^{tree}'))
    core = tmp/'core/genezis-core'
    assert (core.parent/'SOURCE').read_text().split()==[source,tree]
    assert sha(core)==(core.parent/'SHA256SUMS').read_text().split()[0]==os.environ['CORE_SHA']
    assert m.elf_x86_64(core.read_bytes()[:64])
    core.chmod(0o755)
    for name,digest in [('genezis-ft-base','999166396840cd069848018b2d84dc1873a5381893801949d146831d1e7a7219'),('ft-initial-trust','399532077639bdbcb316a407cb0898a1caa191d4f9622c92c6b846ed26f96aed')]:
        p=tmp/'bins'/name
        assert sha(p)==digest
        p.chmod(0o755)
    module=private/'ft_context.py'
    shutil.copyfile(repo/'deploy/vds/ft_context.py',module)
    assert sha(module)=='dec3d9f1337f4b6531f1f7e1c857abfc1a787c3dfaa28656758bd027acd18dcb'
    archive=next((tmp/'archive').glob('*.tar.gz'))
    assert sha(archive)==ft.ARCHIVE_SHA
    m.verify_archive(archive,repo,ft.ORIGINAL_SOURCE,ft.ORIGINAL_TREE)
    helpers=m.historical_utilities(repo)
    _,node,_,_=helpers.ensure_pinned_node(private)
    web=repo/'apps/mini-app/dist'
    shutil.copytree(tmp/'web',web)
    helpers.verify_mini_app_dist(web)
    assert {str(f.relative_to(web)):sha(f) for f in web.rglob('*') if f.is_file()}=={
        'index.html':'0145f4408bc1d8d6aa7f7e31aa3b523b71948dc6d15ed0b57137175265694ee4',
        'assets/index-B9bLfAsM.css':'c5f64f60e51f56d13cdbeeccac04e729838fdb13187c86990f67a0cf0a8d3748',
        'assets/index-N15Y-Qco.js':'ceb9e2b773dd51d97cac7c82d3e9b337f8f0460d570faf88718c73d0dab8f49a',
        'vendor/telegram-web-app.js':'baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267'}
    harness=private/'harness'
    for name in ('Cargo.toml','Cargo.lock','crates','apps/core'):
        src,dst=repo/name,harness/name
        dst.parent.mkdir(exist_ok=True,parents=True)
        (shutil.copytree if src.is_dir() else shutil.copyfile)(src,dst)
    for src in repo.iterdir():
        if src.is_dir() and not src.name.startswith('.') and src.name not in ('crates','target','apps'):
            (harness/src.name).symlink_to(src,target_is_directory=True)
    manifest=harness/'crates/runtime/Cargo.toml'
    manifest.write_text(manifest.read_text().split('[[bin]]')[0].replace('[package]', '[package]\nautobins = false'))
    fixture=harness/'crates/runtime/tests/live_activation_fixture/mod.rs'
    text=fixture.read_text()
    anchor='need((target.stat().st_dev,target.stat().st_ino)==(source.stat().st_dev,source.stat().st_ino))'
    assert text.count(anchor)==1 and text.count('from_secs(310)')==1
    text=text.replace(anchor,anchor+'\n'+(docs/'ft_soak_load.py').read_text())
    fixture.write_text(text.replace('from_secs(310)','from_secs(1070)'))
    build=['cargo','+1.85.0','test','--locked','-p','genezis-runtime','--features','ft-provisioning','--test','ft_provisioning','--no-run','--message-format=json']
    print('phase compile')
    _,built,_=commands.call('compile',build,cwd=harness,timeout=850)
    binary=m.test_binary(built,'ft_provisioning').resolve()
    wrapper=private/'test.sh'
    wrapper.write_text(ft.scenario_wrapper(binary,tmp/'bins/genezis-ft-base',tmp/'bins/ft-initial-trust',module))
    wrapper.chmod(0o700)
    namespace=m.fixture_namespace(commands,private)
    print('phase postgres')
    pg=m.tls_pg(commands,private,containers)
    subprocess.run(['docker','update','--memory=512m','--memory-swap=512m',containers[0]],check=True)
    work,shots=private/'work',private/'shots'
    work.mkdir(); shots.mkdir()
    values=dict(pg,CORE_BIN=str(core),NODE_BIN=str(node),CHROME_BIN='/usr/bin/false',REPO_ROOT=str(repo),WORK_DIR=str(work),SCREENSHOT_DIR=str(shots),E2E_SCRIPT=str(docs/'live_activation_browser.mjs'),SCHEMA_10=str(docs.parent/'DEV-10/migrations/001_isolated_identity_session.sql'),SCHEMA_11=str(docs.parent/'DEV-11/migrations/001_isolated_mfa.sql'),RELEASE_ARCHIVE=str(archive),SOURCE_COMMIT=source,SOURCE_TREE=tree,PLATFORM_BOT_TOKEN='123456789:AA'+secrets.token_urlsafe(32),WEBHOOK_SECRET=secrets.token_urlsafe(32),OWNER_TELEGRAM_USER_ID='10001')
    assert values.keys()==m.ENV_CONTRACT.keys()
    monitor_thread=threading.Thread(target=monitor,args=(containers[0],),daemon=True)
    monitor_thread.start()
    print('phase scenario')
    code,stdout,stderr=commands.call('soak',m.namespace_target(namespace,wrapper,'ft_provisioning',work,shots),env=dict(env,**{'LIVE_ACT_'+k:v for k,v in values.items()}),timeout=1200,check=False)
    marks=re.findall(rb'FT_CHECK=[A-Z_]+|FT_REFRESH_EXIT=[0-9]+|FT_[A-Z_]+_FAILED|FT_[A-Z_]+_SCENARIO=PASS',stdout+stderr)
    print('markers',sorted(set(marks)))
    assert code==0 and b'FT_CONTINUOUS_SCENARIO=PASS' in stdout and b'FT_PROVISIONING_SCENARIO=PASS' in stdout
    rows=[json.loads(x) for x in (out/'samples.jsonl').read_text().splitlines()]
    assert len(rows)>90 and rows[-1]['seconds']>=900 and not rows[-1]['errors'] and not rows[-1]['pg_oom']
    for field,limit in [('rss_kib',32768),('pg_anon',32*1024**2)]:
        assert max(r[field] for r in rows[-10:])-max(r[field] for r in rows[10:20]) < limit
    print('FT_SOAK_PASS',rows[-1])
finally:
    stop.set()
    print('stage',commands.stage)
    for c in containers: subprocess.run(['docker','rm','-f',c],check=True)
