#!/usr/bin/env bash
# Manual stopped-service refresh only. No install, signing, DB access or restart.
set -euo pipefail
umask 077
[ "$(id -u)" -eq 0 ] || { echo FT_REFRESH_REQUIRES_ROOT >&2; exit 77; }
[ "$#" -eq 3 ] && [ "$1" = --refresh-stopped ] || {
  echo 'usage: ft_restart.sh --refresh-stopped RENEWAL_DIR EXTERNAL_OPERATOR_PUBLIC.pem' >&2; exit 64;
}
export FT_REFRESH_INPUT="$2" FT_REFRESH_PUBLIC="$3"
python3 -I - <<'PY'
import base64,datetime,hashlib,json,os,pathlib,re,stat,subprocess,tempfile

def require(ok):
 if not ok: raise ValueError()
def call(args):
 p=subprocess.run(args,capture_output=True,timeout=30)
 require(p.returncode==0)
 return p.stdout
def protected(p,directory=False):
 require(p.is_absolute() and p.resolve()==p)
 for part in [p,*p.parents]:
  st=part.lstat();require(st.st_uid==0 and not stat.S_ISLNK(st.st_mode) and st.st_mode&0o022==0)
 require(p.is_dir() if directory else p.is_file())
def read(p,limit=1048576):
 require(p.is_file() and not p.is_symlink() and p.stat().st_size<=limit)
 return p.read_bytes()
def sha(b): return hashlib.sha256(b).hexdigest()
def signed_inventory(root,sums,sig,pub):
 data=read(root/sums); signature=read(root/sig)
 call(['openssl','pkeyutl','-verify','-rawin','-pubin','-inkey',str(pub),'-in',str(root/sums),'-sigfile',str(root/sig)])
 entries={}
 for line in data.decode('ascii').splitlines():
  digest,name=line.split('  ',1);p=pathlib.PurePosixPath(name)
  require(re.fullmatch('[a-f0-9]{64}',digest) and str(p)==name and not p.is_absolute() and '..' not in p.parts and name not in entries)
  file=root/name;require(file.resolve()==file)
  require(sha(read(file,268435456))==digest);entries[name]=digest
 require(entries)
 return entries
def timestamp(s):
 require(isinstance(s,str) and s.endswith('Z'))
 return datetime.datetime.fromisoformat(s[:-1]+'+00:00')
def window(v,start,end,now,old):
 a,b=timestamp(v[start]),timestamp(v[end]);oa,ob=timestamp(old[start]),timestamp(old[end])
 require(a<=now<b and datetime.timedelta(0)<b-a<=ob-oa)
def ro(p):
 require(call(['findmnt','-rn','--mountpoint',str(p),'-o','OPTIONS']).strip().split(b',').count(b'ro')==1)
def mounted_replace(source,target):
 # No lazy/recursive unmount and no operation on a parent mount or other service.
 call(['umount',str(target)])
 call(['mount','--bind',str(source),str(target)])
 call(['mount','-o','remount,bind,ro',str(target)])
 ro(target)
def write_new(path,data,uid=0):
 with path.open('xb') as f:
  os.fchmod(f.fileno(),0o600);os.fchown(f.fileno(),uid,uid);f.write(data);f.flush();os.fsync(f.fileno())

changed=False
try:
 renewal=pathlib.Path(os.environ['FT_REFRESH_INPUT']);pub=pathlib.Path(os.environ['FT_REFRESH_PUBLIC'])
 protected(renewal,True);protected(pub)
 require(not pub.is_relative_to(renewal))
 current=pathlib.Path('/opt/genezis-platform/current')
 require(current.is_symlink() and current.lstat().st_uid==0)
 root=current.resolve(strict=True);protected(root,True)
 require(root.parent==pathlib.Path('/opt/genezis-platform/releases') and re.fullmatch('[A-Za-z0-9_-]{1,128}',root.name))
 require(not pub.is_relative_to(root))
 unit=pathlib.Path('/etc/systemd/system/genezis-ft.service');protected(unit)
 require(read(unit)==read(root/'deploy/vds/genezis-ft.service'))
 require(call(['systemctl','show','genezis-ft.service','--property=FragmentPath','--value']).strip()==str(unit).encode())
 require(call(['systemctl','show','genezis-ft.service','--property=DropInPaths','--value']).strip()==b'')
 require(call(['systemctl','show','genezis-ft.service','--property=ActiveState','--value']).strip() in (b'inactive',b'failed'))
 require(call(['systemctl','show','genezis-ft.service','--property=MainPID','--value']).strip()==b'0')
 # Original externally signed inventory pins the entire retained kit, including
 # Core/web/helper/CLI/manifest. Neither immutable tree is modified by refresh.
 original=signed_inventory(root,'KIT_SHA256SUMS','KIT_SIGNATURE',pub)
 names={str(p.relative_to(root)) for p in root.rglob('*') if p.is_file()}
 require(names==set(original)|{'KIT_SHA256SUMS','KIT_SIGNATURE'})
 require(all(not p.is_symlink() for p in root.rglob('*')))
 provenance=json.loads(read(root/'operator/provenance.json'))
 require(provenance['profile']=='operator-v1' and provenance['feature']=='ft-provisioning')
 require({p.name for p in renewal.iterdir()}=={'release-authorization.json','release-trust.json','SHA256SUMS','SIGNATURE'})
 for p in renewal.iterdir(): protected(p);require(p.stat().st_mode&0o077==0)
 require(set(signed_inventory(renewal,'SHA256SUMS','SIGNATURE',pub))=={'release-authorization.json','release-trust.json'})
 state=pathlib.Path('/var/lib/genezis-platform/config');protected(state,True)
 auth_target=state/'ft-release-authorization.json'
 registry=pathlib.Path('/etc/genezis/release-trust/registry.json')
 context=pathlib.Path('/etc/genezis/release-verifier/context.json')
 # Runtime authorization is uid10001; its protected parent is root owned.
 require(auth_target.is_file() and not auth_target.is_symlink() and auth_target.stat().st_uid==10001 and auth_target.stat().st_mode&0o7777==0o600)
 for p in [registry,context]: protected(p);require(p.stat().st_mode&0o7777==0o600);ro(p)
 old=json.loads(read(root/'operator/release-authorization.json'))
 oldreg=json.loads(read(root/'operator/release-trust.json'))
 new_bytes=read(renewal/'release-authorization.json');reg_bytes=read(renewal/'release-trust.json')
 new=json.loads(new_bytes);newreg=json.loads(reg_bytes)
 now=datetime.datetime.now(datetime.timezone.utc)
 require(set(new)==set(old) and {k:v for k,v in new.items() if k not in ('issued_at','expires_at','signature')}=={k:v for k,v in old.items() if k not in ('issued_at','expires_at','signature')})
 require(new['release_id']==root.name and new['release_manifest_sha256']==sha(read(root/'signed/release.json')))
 require(read(root/'signed/release.json')==read(root/'runtime/release.json'))
 window(new,'issued_at','expires_at',now,old)
 require(set(newreg)==set(oldreg) and newreg['version']==oldreg['version'] and len(newreg['issuers'])==len(oldreg['issuers'])==1)
 n,o=newreg['issuers'][0],oldreg['issuers'][0]
 require(set(n)==set(o) and {k:v for k,v in n.items() if k not in ('not_before','expires_at')}=={k:v for k,v in o.items() if k not in ('not_before','expires_at')})
 require(n['revoked'] is False and n['issuer_id']==new['issuer_id'] and n['key_id']==new['key_id'])
 window(n,'not_before','expires_at',now,o)
 # Do not resurrect a locally withdrawn/revoked/rotated issuer. Installed trust
 # must retain exactly the same pins, scopes and version; only windows may differ.
 installed=json.loads(read(registry));require(set(installed)==set(oldreg) and installed['version']==oldreg['version'] and len(installed['issuers'])==1)
 require({k:v for k,v in installed['issuers'][0].items() if k not in ('not_before','expires_at')}=={k:v for k,v in o.items() if k not in ('not_before','expires_at')})
 der=call(['openssl','pkey','-pubin','-in',str(pub),'-outform','DER'])
 require(len(der)==44 and der[:12]==bytes.fromhex('302a300506032b6570032100'))
 require(base64.urlsafe_b64encode(der[-32:]).rstrip(b'=').decode()==n['public_key'])
 # Verify the actual detached Ed25519 ReleaseAuthorization before any mutation.
 unsigned={k:v for k,v in new.items() if k!='signature'}
 canonical=json.dumps(unsigned,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
 signature=base64.urlsafe_b64decode(new['signature']+'='*((-len(new['signature']))%4))
 require(len(signature)==64)
 oldcontext=json.loads(read(context));selected=root/'signed';st=selected.stat()
 expected=dict(release_root=str(selected),release_root_dev=st.st_dev,release_root_ino=st.st_ino,registry_path=str(registry),registry_sha256=sha(read(registry)),registry_version=oldreg['version'],deployment_id=new['deployment_id'],release_id=new['release_id'],channel=new['channel'],source_commit=new['source_commit'],source_tree=new['source_tree'],from_schema=0,migrations=[dict(path='migrations/'+x,transactional=True) for x in ['1_identity_session.sql','2_mfa.sql','3_identity_bootstrap.sql']])
 require({k:v for k,v in oldcontext.items() if k not in ('authoritative_utc','authoritative_until_utc')}==expected)
 # Verify actual unit inputs use fixed installed targets; never reload unit/env.
 unittext=read(unit).decode();require('--release-authorization '+str(auth_target) in unittext and '--release-trust '+str(registry) in unittext and 'Restart=no' in unittext and 'Environment=GENEZIS_FT_PROFILE=operator-v1' in unittext)
 with tempfile.TemporaryDirectory(prefix='ft-refresh-',dir=state) as work:
  work=pathlib.Path(work);message=work/'message';sig=work/'signature';write_new(message,canonical);write_new(sig,signature)
  call(['openssl','pkeyutl','-verify','-rawin','-pubin','-inkey',str(pub),'-in',str(message),'-sigfile',str(sig)])
  # Preserve protected backing files for bind mounts beyond this invocation.
  backing=state/('ft-refresh-'+os.urandom(12).hex());backing.mkdir(mode=0o700)
  write_new(backing/'registry.json',reg_bytes)
  stamp=lambda t:t.isoformat(timespec='milliseconds').replace('+00:00','Z')
  now=datetime.datetime.now(datetime.timezone.utc)
  require(timestamp(new['expires_at'])>now+datetime.timedelta(seconds=60) and timestamp(n['expires_at'])>now+datetime.timedelta(seconds=60))
  expected.update(registry_sha256=sha(reg_bytes),authoritative_utc=stamp(now-datetime.timedelta(seconds=1)),authoritative_until_utc=stamp(now+datetime.timedelta(seconds=299)))
  write_new(backing/'context.json',json.dumps(expected,separators=(',',':')).encode())
  write_new(backing/'authorization.json',new_bytes,10001)
  changed=True
  mounted_replace(backing/'registry.json',registry)
  mounted_replace(backing/'context.json',context)
  os.replace(backing/'authorization.json',auth_target)
  # Fixed retained Core command: verifies trusted context + signed payload.
  # Actual CLI accepts the literal manifest selector release.json only.
  call([str(root/'runtime/bin/genezis-core'),'artifact','verify','--manifest','release.json','--authorization',str(auth_target),'--release-trust',str(registry),'--release-root',str(root/'runtime')])
  require(root==current.resolve(strict=True) and sha(read(root/'runtime/release.json'))==new['release_manifest_sha256'])
  for p in [registry,context]: ro(p)
 print('FT_REFRESH_VERIFIED_SERVICE_REMAINS_STOPPED')
except Exception:
 # Failures after mount changes are not automatically rolled back/restarted:
 # keep service stopped and repair only these exact protected inputs manually.
 print('FT_REFRESH_FAILED_KEEP_STOPPED' if changed else 'FT_REFRESH_REJECTED_UNCHANGED',file=__import__('sys').stderr)
 raise SystemExit(1)
PY
