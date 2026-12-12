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
        auth=root/'operator/release-authorization.json'
        a=json.loads(auth.read_bytes())
        selected=root/'signed'
        st=selected.stat()
        for p in (registry,context):
            p.parent.mkdir(parents=True)
            p.parent.chmod(0o755)
            p.parent.parent.chmod(0o755)
        registry.write_bytes((root/'operator/release-trust.json').read_bytes())
        c={k:a[k] for k in ('deployment_id','release_id','channel','source_commit','source_tree')}
        c.update(release_root=str(selected),release_root_dev=st.st_dev,release_root_ino=st.st_ino,registry_path=str(registry),registry_sha256=digest(registry),registry_version=1,from_schema=0,migrations=[dict(path='migrations/'+n,transactional=True) for n in ['1_identity_session.sql','2_mfa.sql','3_identity_bootstrap.sql']])
        now=dt.datetime.now(dt.timezone.utc)
        stamp=lambda t:t.isoformat(timespec='milliseconds').replace('+00:00','Z')
        c.update(authoritative_utc=stamp(now-dt.timedelta(seconds=1)),authoritative_until_utc=stamp(now+dt.timedelta(seconds=299)))
        context.write_text(json.dumps(c))
        for p in (registry,context):
            p.chmod(0o600)
            run('mount','--bind',p,p)
            run('mount','-o','remount,bind,ro',p)
        cmd=[root/'runtime/bin/genezis-core','artifact','verify','--manifest','release.json','--authorization',auth,'--release-trust',registry]
        report['stage']='verify_original'
        run(*cmd,'--release-root',root/'runtime')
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
        backing=Path(mount)/'context-refresh'
        backing.mkdir(mode=0o700)
        report['stage']='fixture_refresh'
        child=subprocess.run(['python3','-I','-c',code,module,context,auth,backing],timeout=45,capture_output=True)
        report['refresh_exit']=child.returncode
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
