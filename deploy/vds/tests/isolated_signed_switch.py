# Isolated smoke for operator-v1. Requires disposable pid and mount namespaces.
import base64, importlib.util, json, os, subprocess, sys, tarfile
from pathlib import Path as P
from unittest.mock import patch
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

def check(v):
    if not v:
        raise RuntimeError('FT_FIXTURE_FAILED')

check(os.getpid()==1 and os.geteuid()==0 and sys.flags.isolated)
check(not any('shared:' in row for row in P('/proc/self/mountinfo').read_text().splitlines()))
workspace=P(sys.argv[1]).resolve()
spec=importlib.util.spec_from_file_location("switch",P(__file__).resolve().parents[1]/"ft_switch_stopped.py")
s=importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)
os.environ.update(s.ENV)
p=s.p
run=subprocess.run
def command(args,*pos,**kwargs):
    if P(args[0]).name!='systemctl':
        return run(args,*pos,**kwargs)
    check(args[1]=='show' and args[2] in p.UNITS)
    fields=dict(ActiveState='inactive',MainPID='0',ControlPID='0',Job='',LoadState='loaded',
                FragmentPath='/etc/systemd/system/'+args[2],DropInPaths='')
    value=fields[args[3].split('=')[1]] if '--value' in args else '\n'.join(k+'='+v for k,v in fields.items())
    return subprocess.CompletedProcess(args,0,value.encode()+b'\n',b'')
def put(path,b,uid=0):
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_bytes(b)
    os.chown(path,uid,0)
    path.chmod(0o600)

cnf=P('/etc/ssl/openssl.cnf').read_bytes()
for dest in ('/opt','/var/lib','/etc','/root'):
    run(['mount','-t','tmpfs','-o','mode=0755,nosuid,nodev','tmpfs',dest],check=True)
put(P('/etc/ssl/openssl.cnf'),cnf)
put(P('/etc/passwd'),b'root:x:0:0:root:/root:/bin/sh\ngenezis:x:10001:10001:fixture:/nonexistent:/bin/false\n')
put(P('/etc/group'),b'root:x:0:\ngenezis:x:10001:\n')
for d in [s.BACK,s.OP,s.CONFIG_ROOT/'runtime/web',s.CONFIG_ROOT/'signed/migrations']:
    d.mkdir(parents=True,exist_ok=True)
    d.chmod(0o700)
runs=sys.argv[2:]
check(len(runs)==2 and all(r.isdecimal() for r in runs))
for item in ['49106218738',*runs]:
    original=item=='49106218738'
    archive=workspace/('.ft-49106218738/owner-kit.tar.gz' if original else '.ft-transform-'+item+'/debug-kit.tar.gz')
    root=s.ORIGINAL if original else s.RELEASES/('ft-debug-'+item)
    root.mkdir()
    with tarfile.open(archive) as t:
        t.extractall(root,filter='data')
    if original:
        check(p.sha((root/'KIT_SHA256SUMS').read_bytes())=='22bab4b2084775ef5620875f0bc6b23ab965bbf64e210d741593fa557fc15a33')
for unit in p.UNITS:
    put(P('/etc/systemd/system')/unit,(s.ORIGINAL/'deploy/vds'/unit).read_bytes())
old=s.ORIGINAL/'operator'
auth=(old/'release-authorization.json').read_bytes()
reg=(old/'release-trust.json').read_bytes()
public=Ed25519PublicKey.from_public_bytes(base64.urlsafe_b64decode(json.loads(reg)['issuers'][0]['public_key']+'=='))
put(s.PUBLIC,public.public_bytes(Encoding.PEM,PublicFormat.SubjectPublicKeyInfo))
put(s.MARKER,(s.ORIGINAL.name+'\n').encode())
s.CURRENT.symlink_to(s.ORIGINAL)
put(s.AUTH,auth,10001)
put(p.REG,reg)
put(s.BACK/'registry.json',reg)
data=p.canonical(dict(environment='pilot',deployment_id='genezis-ft-01',config_version=1,
    assets_dir=str(s.CONFIG_ROOT/'runtime/web'),migration_dir=str(s.CONFIG_ROOT/'signed/migrations'),secrets_root=str(p.STATE/'secrets')))
put(s.CONFIG/'ft.pilot.json',data,10001)
put(s.OP/'ft.pilot.json',data)
put(s.CONFIG/'ft-context.lock',b'')
context=s.ctx.renew(s.binding(s.ORIGINAL,json.loads(auth),reg),s.now(),s.ctx.timestamp(json.loads(auth)['expires_at']))
put(p.CTX,p.canonical(context))
put(s.BACK/'context-0.json',p.canonical(context))
for src,target in [(s.BACK/'context-0.json',p.CTX),(s.BACK/'registry.json',p.REG)]:
    s.ctx.attach_slot(src,target,())
with patch.object(subprocess,'run',side_effect=command):
    for item in runs:
        key=P('/root/debug.pub')
        put(key,(workspace/('.ft-transform-'+item)/'debug.pub').read_bytes())
        pin=p.sha(s.key(key.read_bytes()).public_bytes(Encoding.DER,PublicFormat.SubjectPublicKeyInfo))
        check(s.switch(s.OP/('switch-ft-debug-'+item),item,key,pin)==0)
        check(s.current().name=='ft-debug-'+item)
    for item in reversed(runs):
        s.rollback(s.OP/('switch-ft-debug-'+item))
    check(s.current()==s.ORIGINAL and s.config()==p.sha(data))
print('SIGNED_SWITCHES=2/2 ROLLBACKS=2/2 CONFIG_UNCHANGED SYSTEMCTL_SIMULATED')
