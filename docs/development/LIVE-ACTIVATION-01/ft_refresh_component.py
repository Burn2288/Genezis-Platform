"""Component-only. Run exclusively as PID 1 under disposable CI unshare."""
import datetime as dt
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time

tmp = Path(sys.argv[1])
report = dict(source=sys.argv[2], tree=sys.argv[3], stage='isolation', result='FAIL')
module = Path('deploy/vds/ft_context.py').resolve()
fixture = Path('crates/runtime/tests/live_activation_fixture/mod.rs')
digest = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()

def check(ok):
    if not ok:
        raise ValueError(report['stage'])

def run(*args):
    return subprocess.run(args, capture_output=True, timeout=25, check=True)

def main():
    check(os.getpid()==1 and os.getuid()==0)
    os.umask(0o077)
    os.environ['GENEZIS_FT_PROFILE']='operator-v1'
    run('mount','--make-rprivate','/')
    report['stage']='inventory'
    kit=tmp/'kit/kit.tar.gz'
    check(digest(kit)=='381a9076c9daaa9407aea809f429c7a2a38d51ee7dfc0d684800af576db35cd4')
    mount='/mnt'
    if Path(mount).is_dir():
        run('mount','-t','tmpfs','-o','mode=0711,nosuid,nodev','tmpfs',mount)
        root=Path(mount)/'release'
        root.mkdir(mode=0o755)
        with tarfile.open(kit) as archive:
            archive.extractall(root,filter='data')
        pub=tmp/'kit/ISOLATED_TEST_OPERATOR_PUBLIC.pem'
        run('openssl','pkeyutl','-verify','-rawin','-pubin','-inkey',pub,'-in',root/'KIT_SHA256SUMS','-sigfile',root/'KIT_SIGNATURE')
        for line in (root/'KIT_SHA256SUMS').read_text().splitlines():
            sha,name=line.split('  ',1)
            check(digest(root/name)==sha)
        for name,rel,sha in [
            ('genezis-core','signed/bin/genezis-core','1a6a1927908d200dacf58c1498e3a44c0ed7feaa49f8a1788fe2be87955041e1'),
            ('genezis-ft-base','operator/genezis-ft-base','999166396840cd069848018b2d84dc1873a5381893801949d146831d1e7a7219'),
            ('ft-initial-trust','operator/genezis-ft-initial-trust','399532077639bdbcb316a407cb0898a1caa191d4f9622c92c6b846ed26f96aed')]:
            check(digest(tmp/'bins'/name)==digest(root/rel)==sha)
        report['inventory']='PASS'
        report['stage']='namespace'
        cnf=Path('/etc/ssl/openssl.cnf').read_bytes()
        run('mount','-t','tmpfs','-o','mode=0755,nosuid,nodev','tmpfs','/etc')
        Path('/etc/ssl').mkdir()
        Path('/etc/ssl/openssl.cnf').write_bytes(cnf)
        Path('/etc/passwd').write_text('root:x:0:0:fixture:/nonexistent:/bin/false\ngenezis:x:10001:10001:fixture:/nonexistent:/bin/false\n')
        Path('/etc/group').write_text('root:x:0:\ngenezis:x:10001:\n')
        registry=Path('/etc/genezis/release-trust/registry.json')
        context=Path('/etc/genezis/release-verifier/context.json')
        report['stage']='fixture_signing'
        work=Path(mount)/'work'
        f=work/'liveact_functional_1234567890abcdef12345678'
        f.mkdir(parents=True)
        auth=f/'release-authorization.json'
        reg=f/'release-registry.json'
        selected=f/'signed-release'
        runtime=f/'core-release'
        inputs=dict(root=selected,core_root=runtime,core=root/'signed/bin/genezis-core',
                    web=root/'signed/web',repo=Path.cwd(),schema10=root/'signed/migrations/1_identity_session.sql',
                    schema11=root/'signed/migrations/2_mfa.sql',source_commit='9b1d4dc224087c324c4377fca06f1ec039e1d688',
                    source_tree='6c4c07663e9d38dde5d90efd2c58c7cb80c22523',deployment_id='liveact-functional',
                    release_id='liveact-functional-signed',channel='liveact-fixture',built_epoch=1797104200,
                    authorization=auth,registry=reg,registry_path=registry,registry_file=reg,release_root=selected)
        raw=run(sys.argv[4],'--input-type=module','-e',
                "import {buildSignedRelease,installedContext} from './docs/development/LIVE-ACTIVATION-01/live_activation_fixture.mjs';const i=JSON.parse(process.argv[1]);buildSignedRelease(i);process.stdout.write(installedContext(i))",
                json.dumps(inputs,default=str)).stdout
        a=json.loads(auth.read_bytes())
        c=json.loads(raw)
        co=f/'context.json'
        co.write_bytes(raw)
        for p,source in [(registry,reg),(context,co)]:
            p.parent.mkdir(parents=True,exist_ok=True)
            p.parent.chmod(0o755)
            p.parent.parent.chmod(0o755)
            p.touch(mode=0o600)
            run('mount','--bind',source,p)
            run('mount','-o','remount,bind,ro',p)
        cmd=[root/'runtime/bin/genezis-core','artifact','verify','--manifest','release.json','--authorization',auth,'--release-trust',registry]
        report['stage']='verify_original'
        run(*cmd,'--release-root',runtime)
        run(*cmd)
        report['original']='PASS'
        code=fixture.read_text().split('const REFRESH: &str = r#"')[1].split('"#;')[0]
        check(code.count('time.sleep(120)')==1)
        code=code.replace('time.sleep(120)','time.sleep(0.1)').replace(' os._exit(stage)',""" frames=[]
 while trace:
  frames.append(trace.tb_lineno)
  trace=trace.tb_next
 print(json.dumps(frames[:8]),flush=True)
 os._exit(stage)""")
        code=code.replace('m.replace_context(source,target)',"""original_run=subprocess.run
def observe(args,**kw):
 result=original_run(args,**kw)
 if args[0]=='umount' and result.returncode and b'busy' in result.stderr:
  print('FT_UMOUNT_BUSY',file=sys.stderr,flush=True)
 return result
subprocess.run=observe
m.replace_context(source,target)""")
        backing=work/(f.name+'-initial-trust')/'context-refresh'
        backing.mkdir(parents=True,mode=0o700)
        report['stage']='fixture_refresh'
        # Real Core readers in the same namespace hold the context while hashing.
        import threading
        stop=threading.Event()
        reads=[]
        def reader():
            while not stop.is_set():
                reads.append(subprocess.run(cmd,capture_output=True,timeout=15).returncode)
        worker=threading.Thread(target=reader)
        worker.start()
        start=time.monotonic()
        try:
            child=subprocess.run(['python3','-I','-c',code,module,context,auth,backing],timeout=45,capture_output=True)
        finally:
            stop.set()
            worker.join()
            report['reader_exits']=reads[:12]
        report['refresh_seconds']=round(time.monotonic()-start,2)
        report['refresh_exit']=child.returncode
        report['umount_busy']=b'FT_UMOUNT_BUSY' in child.stderr
        if re.fullmatch(rb'\[[0-9, ]+\]\s*',child.stdout):
            report['frames']=json.loads(child.stdout)
        check(child.returncode==0)
        report['stage']='verify_refreshed'
        check(json.loads(context.read_bytes())['authoritative_until_utc']!=c['authoritative_until_utc'])
        run(*cmd)
        report['refreshed']='PASS'
        spec=importlib.util.spec_from_file_location('ft_context',module)
        m=importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        report['stage']='repeat'
        expiry=min(m.timestamp(a['expires_at']),m.timestamp(json.loads(registry.read_bytes())['issuers'][0]['expires_at']))
        counts=[]
        for idx in range(4):
            old=json.loads(context.read_bytes())
            fresh=m.renew(old,dt.datetime.now(dt.timezone.utc),expiry)
            check(fresh!=old)
            src=backing/('context-1.json' if idx%2==0 else 'context.json')
            m.save(src,json.dumps(fresh).encode())
            m.replace_context(src,context)
            run(*cmd)
            counts.append(len(list(backing.iterdir())))
        check(counts==[3]*4)
        report['backing_counts']=counts
        report['stage']='bad_signature'
        a['signature']=('B' if a['signature'][0]=='A' else 'A')+a['signature'][1:]
        invalid=backing/'invalid.json'
        invalid.write_text(json.dumps(a))
        bad=cmd.copy()
        bad[bad.index(auth)]=invalid
        badout=subprocess.run(bad,capture_output=True,timeout=20)
        check(badout.returncode!=0)
        run(*cmd)
        report.update(invalid_exit=badout.returncode,result='PASS',stage='complete')

try:
    main()
except Exception as e:
    report['error']=type(e).__name__
    if isinstance(e,subprocess.CalledProcessError):
        report['command_exit']=e.returncode
finally:
    print(json.dumps(report))
sys.exit(report['result']!='PASS')
