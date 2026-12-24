#!/usr/bin/env python3
"""FT operator-v1 context maintenance; importing this module performs no I/O."""
import base64,copy,datetime,fcntl,hashlib,json,os,pathlib,re,stat,subprocess,tempfile,sys,time

def require(ok):
 if not ok: raise ValueError()
namespace_fd=None
def call(args,env=None):
 p=subprocess.run(args,capture_output=True,timeout=30,env=env,pass_fds=(() if namespace_fd is None else (namespace_fd,)))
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
 require(a<=now<b and datetime.timedelta(0)<b-a<=ob-oa<=datetime.timedelta(days=30))
def ro(p,prefix=()):
 require(call([*prefix,'findmnt','-rn','--mountpoint',str(p),'-o','OPTIONS']).strip().split(b',').count(b'ro')==1)
def context_mount(target,prefix=()):
 # findmnt may select only the visible mount. Count hidden mounts too.
 rows=[line.split() for line in call([*prefix,'cat','/proc/self/mountinfo']).splitlines()]
 require(rows and all(len(row)>=10 for row in rows))
 matches=[row for row in rows if row[4]==os.fsencode(target)]
 require(len(matches)<=1)
 return bool(matches)

def same_slot(source,target,prefix):
 st=source.stat()
 require(st.st_uid==0 and st.st_mode&0o7777==0o600 and st.st_nlink==1)
 require(call([*prefix,'stat','-c','%d:%i:%u:%a',str(target)]).strip()
         ==f'{st.st_dev}:{st.st_ino}:0:600'.encode())

def attach_slot(source,target,prefix):
 # MS_BIND events can propagate to a slave, MS_REMOUNT is per mount.
 # Never bind over an already propagated copy or trust its inherited flags.
 if not context_mount(target,prefix):
  same_slot(source,source,prefix)
  call([*prefix,'mount','--bind',str(source),str(target)])
 same_slot(source,target,prefix)
 call([*prefix,'mount','-o','remount,bind,ro,nosuid,nodev,noexec',str(target)])
 require(context_mount(target,prefix))
 ro(target,prefix)
 same_slot(source,target,prefix)

def rotate_views(previous,source,target,ns,stage=lambda code: None):
 # Called under ft-context.lock with the verified Core namespace pinned.
 # Remove the downstream file first: an EBUSY reader leaves both views
 # unchanged. A shared parent may also remove the upstream mount.
 require(context_mount(target) and context_mount(target,ns))
 same_slot(previous,target,())
 same_slot(previous,target,ns)
 same_slot(source,source,ns)
 stage("CORE_UNMOUNT")
 unmount(target,ns)
 stage("HOST_UNMOUNT")
 try:
  if context_mount(target):
   unmount(target)
 except Exception:
  # Host still busy: put back only the exact previous read-only slot.
  require(context_mount(target))
  same_slot(previous,target,())
  ro(target)
  stage("CORE_REATTACH")
  attach_slot(previous,target,ns)
  stage("HOST_UNMOUNT")
  raise
 stage("HOST_ATTACH")
 attach_slot(source,target,())
 stage("CORE_ATTACH")
 attach_slot(source,target,ns)
 stage("HOST_RECHECK")
 require(context_mount(target))
 same_slot(source,target,())
 ro(target)

class BusyExhausted(ValueError): pass
class UnmountTimeout(ValueError): pass

def unmount(target,prefix=()):
 # Only downstream unmounts before host mutation get the longer budget.
 # Keep the short host deadline while the downstream target is uncovered.
 env=os.environ.copy();env['LC_ALL']='C'
 delays=(.20,.27,.37,.49,.61,.73,.83,.83,.83,.83,.83) if prefix else (.2,)*15
 reserve=.5 if prefix else 0
 deadline=time.monotonic()+(8 if prefix else 3)
 for attempt in range(len(delays)+1):
  remaining=deadline-time.monotonic()
  if remaining<=0 or remaining<reserve: raise BusyExhausted()
  try:
   result=subprocess.run([*prefix,'umount',str(target)],capture_output=True,
       timeout=remaining,env=env,pass_fds=(() if namespace_fd is None else (namespace_fd,)))
  except subprocess.TimeoutExpired:
   # Outcome uncertain. Never retry a potentially completed unmount.
   raise UnmountTimeout() from None
  if result.returncode==0: return
  require(result.returncode==32 and any(line.endswith(b': target is busy.') for line in result.stderr.splitlines()))
  if attempt==len(delays): raise BusyExhausted()
  remaining=deadline-time.monotonic()-reserve
  if remaining<=0: raise BusyExhausted()
  time.sleep(min(delays[attempt],remaining))

# A non-recursive detached clone sees the installer file underneath the bind.
# Never attach the clone or change propagation. Process exit closes both fds.
_UNDERLAY = """
import ctypes,os,stat,sys
libc=ctypes.CDLL(None)
parent=os.fsencode(sys.argv[1])
flags=os.O_CLOEXEC|1  # OPEN_TREE_CLONE, without AT_RECURSIVE
if hasattr(libc,'open_tree'):
 root=libc.open_tree(-100,parent,flags)
elif os.uname().machine=='x86_64':
 root=libc.syscall(428,-100,parent,flags)  # Linux x86_64 SYS_open_tree
else:
 sys.exit(1)
if root<0: sys.exit(1)
fd=os.open('context.json',os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK,dir_fd=root)
st=os.fstat(fd)
if not (stat.S_ISREG(st.st_mode) and st.st_uid==0 and st.st_nlink==1
        and st.st_mode&0o7777==0o600 and st.st_size<=1048576): sys.exit(1)
with os.fdopen(fd,'rb') as f: sys.stdout.buffer.write(f.read(1048577))
"""

def check_underlay(target,ns,expected,now,issued,expires,original_digest):
 def unique(pairs):
  result=dict(pairs);require(len(result)==len(pairs));return result
 command=[sys.executable,'-I','-B','-S','-c',_UNDERLAY,str(target.parent)]
 data=call(command)
 require(len(data)<=1048576 and call([*ns,*command])==data)
 value=json.loads(data,object_pairs_hook=unique)
 start=timestamp(value.pop('authoritative_utc'))
 end=timestamp(value.pop('authoritative_until_utc'))
 require(start<=now and start<end<=start+datetime.timedelta(seconds=300))
 # After stopped renewal the expired installer file can still pin the
 # original signed registry. Never accept that exception for a live window.
 if end<=now and value.get('registry_sha256')==original_digest:
  value['registry_sha256']=expected['registry_sha256']
 if end>now: require(issued<=now and end<=expires)
 require(json.dumps(value,sort_keys=True)==json.dumps(expected,sort_keys=True))

def mounted_replace(source,target,prefix=()):
 if not prefix:
  replace_context(source,target);return
 # No lazy/recursive unmount and no operation on a parent mount or other service.
 unmount(target,prefix)
 call([*prefix,'mount','--bind',str(source),str(target)])
 call([*prefix,'mount','-o','remount,bind,ro',str(target)])
 ro(target,prefix)
def write_new(path,data,uid=0):
 with path.open('xb') as f:
  os.fchmod(f.fileno(),0o600);os.fchown(f.fileno(),uid,uid);f.write(data);f.flush();os.fsync(f.fileno())



def renew(context: dict, now: datetime.datetime, expires: datetime.datetime) -> dict:
 """Return a separate context with <=300s window bounded by signed expiry."""
 if not isinstance(context,dict) or not isinstance(now,datetime.datetime) or not isinstance(expires,datetime.datetime):
  raise ValueError('FT_CONTEXT_INVALID')
 if now.utcoffset()!=datetime.timedelta(0) or expires.utcoffset()!=datetime.timedelta(0) or now>=expires:
  raise ValueError('FT_CONTEXT_TIME_INVALID')
 result=copy.deepcopy(context)
 stamp=lambda v:v.isoformat(timespec='microseconds').replace('+00:00','Z')
 result['authoritative_utc']=stamp(now-datetime.timedelta(seconds=1))
 result['authoritative_until_utc']=stamp(min(now+datetime.timedelta(seconds=299),expires))
 return result

def is_mount(target):
 result=subprocess.run(['findmnt','-rn','--mountpoint',str(target),'-o','TARGET'],capture_output=True,timeout=30)
 return result.returncode==0 and result.stdout.strip()==str(target).encode()

def replace_context(source: pathlib.Path,target: pathlib.Path):
 """Replace one existing mount with a protected source, then restore ro."""
 source=pathlib.Path(source);target=pathlib.Path(target)
 for p in (source,target):
  require(p.is_absolute() and p.resolve()==p and p.is_file() and not p.is_symlink())
  meta=p.stat();require(meta.st_uid in (0,os.geteuid()) and meta.st_mode&0o7777==0o600)
 parent=source.parent;meta=parent.stat()
 require(meta.st_uid in (0,os.geteuid()) and meta.st_mode&0o077==0 and source!=target)
 fd=os.open(parent/'.replace-context.lock',os.O_CREAT|os.O_WRONLY|os.O_NOFOLLOW|os.O_NONBLOCK,0o600)
 with os.fdopen(fd,'w') as handle:
  meta=os.fstat(handle.fileno());require(stat.S_ISREG(meta.st_mode) and meta.st_uid in (0,os.geteuid()) and meta.st_mode&0o7777==0o600)
  fcntl.flock(handle,fcntl.LOCK_EX|fcntl.LOCK_NB)
  require(is_mount(target))
  unmount(target)
  call(['mount','--bind',str(source),str(target)])
  call(['mount','-o','remount,bind,ro',str(target)])
  ro(target)

def save(path,data,uid=0):
 temp=path.with_name(path.name+'.new')
 write_new(temp,data,uid)
 os.replace(temp,path)

def reconcile_source(backing,context,peer,ns,expected,now,expires):
 # Only a previous host-first rotation can leave two different, protected
 # slots. Never import data from the service or repair an unknown mount.
 host=read(context)
 if host==peer: return None
 identity=call([*ns,'stat','-c','%d:%i:%u:%a',str(context)]).strip()
 slots=[backing/('context-%d.json'%i) for i in range(2)]
 for slot in slots:
  protected(slot)
  st=slot.stat()
  require(st.st_nlink==1 and st.st_mode&0o7777==0o600)
 if slots[1].samefile(context): slots.reverse()
 current,previous=slots
 require(current.samefile(context) and not previous.samefile(context))
 st=previous.stat()
 require(identity==f'{st.st_dev}:{st.st_ino}:0:600'.encode() and read(previous)==peer)
 starts=[]
 for data in (peer,host):
  value=json.loads(data)
  start=timestamp(value.pop('authoritative_utc'))
  end=timestamp(value.pop('authoritative_until_utc'))
  require(value==expected and start<=now and start<end<=expires
          and end-start<=datetime.timedelta(seconds=300))
  starts.append(start)
 require(starts[0]<=starts[1])
 return current

def run(mode,renewal,public):
 global namespace_fd
 context_only=mode in ('context','restore')
 changed=False
 stage="INPUT"
 try:
  context_only=mode in ('context','restore')
  restore=mode=='restore'
  pub=pathlib.Path(public);protected(pub)
  require(pub==pathlib.Path('/etc/genezis/ft-release-public.pem') and pub.stat().st_mode&0o7777==0o600)
  require(os.geteuid()==0)
  if context_only:
   require(os.environ.get('GENEZIS_FT_PROFILE')=='operator-v1' and os.environ.get('GENEZIS_FT_CONTINUOUS')=='1')
  if renewal is not None:
   protected(renewal,True);require(not pub.is_relative_to(renewal))
  current=pathlib.Path('/opt/genezis-platform/current')
  require(current.is_symlink() and current.lstat().st_uid==0)
  root=current.resolve(strict=True);protected(root,True)
  require(root.parent==pathlib.Path('/opt/genezis-platform/releases') and re.fullmatch('[A-Za-z0-9_-]{1,128}',root.name))
  require(not pub.is_relative_to(root))
  stage="UNIT"
  unit=pathlib.Path('/etc/systemd/system/genezis-ft.service');protected(unit)
  require(read(unit)==read(root/'deploy/vds/genezis-ft.service'))
  require(call(['systemctl','show','genezis-ft.service','--property=FragmentPath','--value']).strip()==str(unit).encode())
  require(call(['systemctl','show','genezis-ft.service','--property=DropInPaths','--value']).strip()==b'')
  active=call(['systemctl','show','genezis-ft.service','--property=ActiveState','--value']).strip()
  pid=call(['systemctl','show','genezis-ft.service','--property=MainPID','--value']).strip()
  stage="NAMESPACE"
  ns=[]
  if context_only and not restore and active==b'active':
   require(pid.isdigit() and int(pid)>1)
   proc=pathlib.Path('/proc')/pid.decode()
   require((proc/'exe').resolve(strict=True)==root/'runtime/bin/genezis-core')
   # ProtectSystem=strict can create a private service mount namespace. Pin its
   # actual namespace, not just the host view; never enter another service.
   namespace_fd=os.open(proc/'ns/mnt',os.O_RDONLY)
   ns=['nsenter','--mount=/proc/self/fd/'+str(namespace_fd),'--']
  else:
   require(active in ((b'inactive',b'failed',b'activating') if restore else (b'inactive',b'failed')) and pid==b'0')
  # Original externally signed inventory pins the entire retained kit, including
  # Core/web/helper/CLI/manifest. Neither immutable tree is modified by refresh.
  stage="INVENTORY"
  original=signed_inventory(root,'KIT_SHA256SUMS','KIT_SIGNATURE',pub)
  names={str(p.relative_to(root)) for p in root.rglob('*') if p.is_file()}
  require(names==set(original)|{'KIT_SHA256SUMS','KIT_SIGNATURE'})
  require(all(not p.is_symlink() for p in root.rglob('*')))
  provenance=json.loads(read(root/'operator/provenance.json'))
  require(provenance['profile']=='operator-v1' and provenance['feature']=='ft-provisioning')
  if renewal is not None:
   require({p.name for p in renewal.iterdir()}=={'release-authorization.json','release-trust.json','SHA256SUMS','SIGNATURE'})
   for p in renewal.iterdir(): protected(p);require(p.stat().st_mode&0o077==0)
   require(set(signed_inventory(renewal,'SHA256SUMS','SIGNATURE',pub))=={'release-authorization.json','release-trust.json'})
  stage="STATE"
  state=pathlib.Path('/var/lib/genezis-platform/config');protected(state,True)
  backing=state/'ft-context-state'
  if not backing.exists(): backing.mkdir(mode=0o700)
  protected(backing,True);require(backing.stat().st_mode&0o7777==0o700)
  require({p.name for p in backing.iterdir()} <= {'context-0.json','context-1.json','registry.json','.replace-context.lock'})
  auth_target=state/'ft-release-authorization.json'
  registry=pathlib.Path('/etc/genezis/release-trust/registry.json')
  context=pathlib.Path('/etc/genezis/release-verifier/context.json')
  # Runtime authorization is uid10001; its protected parent is root owned.
  require(auth_target.is_file() and not auth_target.is_symlink() and auth_target.stat().st_uid==10001 and auth_target.stat().st_mode&0o7777==0o600)
  stage="HOST_RO"
  for p in [registry,context]:
   protected(p);require(p.stat().st_mode&0o7777==0o600)
   if not restore: ro(p)
  old=json.loads(read(root/'operator/release-authorization.json'))
  oldreg=json.loads(read(root/'operator/release-trust.json'))
  new_bytes=read(auth_target if context_only else renewal/'release-authorization.json')
  registry_input=(backing/'registry.json') if restore and (backing/'registry.json').exists() else registry
  reg_bytes=read(registry_input if context_only else renewal/'release-trust.json')
  stage="CORE_VIEW"
  if ns:
   require(call([*ns,'cat',str(auth_target)])==new_bytes and call([*ns,'cat',str(registry)])==reg_bytes)
   peer=call([*ns,'cat',str(context)])
   ro(context,ns);ro(registry,ns)
  stage="AUTHORITY"
  new=json.loads(new_bytes);newreg=json.loads(reg_bytes)
  if context_only:
   require(new.get('authorization_id')=='ft-operator-continuous-v1'
           and new.get('channel')=='ft-operator-v1'
           and new.get('issuer_id')=='ft-operator-release')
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
  installed=json.loads(read(registry_input));require(set(installed)==set(oldreg) and installed['version']==oldreg['version'] and len(installed['issuers'])==1)
  require({k:v for k,v in installed['issuers'][0].items() if k not in ('not_before','expires_at')}=={k:v for k,v in o.items() if k not in ('not_before','expires_at')})
  underlying=json.loads(read(registry))
  require(set(underlying)==set(oldreg) and underlying['version']==oldreg['version'] and len(underlying['issuers'])==1)
  require({k:v for k,v in underlying['issuers'][0].items() if k not in ('not_before','expires_at')}=={k:v for k,v in o.items() if k not in ('not_before','expires_at')})
  stage="KEY"
  der=call(['openssl','pkey','-pubin','-in',str(pub),'-outform','DER'])
  require(len(der)==44 and der[:12]==bytes.fromhex('302a300506032b6570032100'))
  require(base64.urlsafe_b64encode(der[-32:]).rstrip(b'=').decode()==n['public_key'])
  # Verify the actual detached Ed25519 ReleaseAuthorization before any mutation.
  unsigned={k:v for k,v in new.items() if k!='signature'}
  canonical=json.dumps(unsigned,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
  signature=base64.urlsafe_b64decode(new['signature']+'='*((-len(new['signature']))%4))
  require(len(signature)==64)
  stage="BINDING"
  oldcontext=json.loads(read(context));selected=root/'signed';st=selected.stat()
  expected=dict(release_root=str(selected),release_root_dev=st.st_dev,release_root_ino=st.st_ino,registry_path=str(registry),registry_sha256=sha(read(registry)),registry_version=oldreg['version'],deployment_id=new['deployment_id'],release_id=new['release_id'],channel=new['channel'],source_commit=new['source_commit'],source_tree=new['source_tree'],from_schema=0,migrations=[dict(path='migrations/'+x,transactional=True) for x in ['1_identity_session.sql','2_mfa.sql','3_identity_bootstrap.sql']])
  if restore:
   require({k:v for k,v in oldcontext.items() if k not in ('authoritative_utc','authoritative_until_utc','registry_sha256')}=={k:v for k,v in expected.items() if k!='registry_sha256'})
  else:
   require({k:v for k,v in oldcontext.items() if k not in ('authoritative_utc','authoritative_until_utc')}==expected)
  # Verify actual unit inputs use fixed installed targets; never reload unit/env.
  unittext=read(unit).decode();require('--release-authorization '+str(auth_target) in unittext and '--release-trust '+str(registry) in unittext and 'Restart=no' in unittext and 'Environment=GENEZIS_FT_PROFILE=operator-v1' in unittext)
  stage="SIGNATURE"
  with tempfile.TemporaryDirectory(prefix='ft-refresh-',dir=state) as work:
   work=pathlib.Path(work);message=work/'message';sig=work/'signature';write_new(message,canonical);write_new(sig,signature)
   call(['openssl','pkeyutl','-verify','-rawin','-pubin','-inkey',str(pub),'-in',str(message),'-sigfile',str(sig)])
   # Two alternating context filenames, one persistent signed registry. Atomic
   # inode replacement never edits bytes underlying an existing read-only bind.
   now=datetime.datetime.now(datetime.timezone.utc)
   expected['registry_sha256']=sha(reg_bytes)
   refreshed=renew(expected,now,min(timestamp(new['expires_at']),timestamp(n['expires_at'])))
   if ns:
    stage="UNDERLAY"
    check_underlay(context,ns,expected,now,max(timestamp(new['issued_at']),timestamp(n['not_before'])),
                   min(timestamp(new['expires_at']),timestamp(n['expires_at'])),sha(read(root/'operator/release-trust.json')))
    stage="RECONCILE_CHECK"
    require(context_mount(context) and context_mount(context,ns))
    pending=reconcile_source(backing,context,peer,ns,expected,now,
                             min(timestamp(new['expires_at']),timestamp(n['expires_at'])))
    if pending is not None:
     # Finish the interrupted rotation before reusing the previous slot.
     # An expired context remains fail-closed until the fresh rotation below.
     stage="RECONCILE_MOUNT"
     changed=True
     same_slot(pending,pending,ns)
     unmount(context,ns)
     attach_slot(pending,context,ns)
     require(call([*ns,'cat',str(context)])==read(context))
   stage="PREPARE"
   source=backing/'context-0.json'
   if source.exists() and (source.stat().st_dev,source.stat().st_ino)==(context.stat().st_dev,context.stat().st_ino):
    source=backing/'context-1.json'
   save(source,json.dumps(refreshed,separators=(',',':')).encode())
   if not context_only or restore: save(backing/'registry.json',reg_bytes)
   changed=True
   if restore:
    for target in [registry,context]:
     if not is_mount(target):
      call(['mount','--bind',str(target),str(target)])
      call(['mount','-o','remount,bind,ro',str(target)])
   if not context_only or restore: mounted_replace(backing/'registry.json',registry)
   if ns:
    stage="ROTATE_VIEWS"
    previous=backing/('context-1.json' if source.name=='context-0.json' else 'context-0.json')
    def set_stage(code):
     nonlocal stage
     stage=code
    rotate_views(previous,source,context,ns,set_stage)
   else:
    stage="HOST_MOUNT"
    mounted_replace(source,context)
   if not context_only: save(auth_target,new_bytes,10001)
   if ns:
    stage="CORE_MOUNT"
    require(call([*ns,'cat',str(context)])==read(source))
    ro(context,ns);ro(registry,ns)
    require(call(['systemctl','show','genezis-ft.service','--property=MainPID','--value']).strip()==pid and (proc/'exe').resolve(strict=True)==root/'runtime/bin/genezis-core')
   # Fixed retained Core command: verifies trusted context + signed payload.
   # Actual CLI accepts the literal manifest selector release.json only.
   verify_env={k:v for k,v in os.environ.items() if k in ('PATH','LANG','LC_ALL')}
   verify_env['GENEZIS_FT_PROFILE']='operator-v1'
   verify_command=[*ns,str(root/'runtime/bin/genezis-core'),'artifact','verify','--manifest','release.json','--authorization',str(auth_target),'--release-trust',str(registry)]
   # With --release-root Core verifies the runtime bundle; without it the
   # installed verifier actually consumes the protected context/mounts.
   stage="RUNTIME_VERIFY"
   call([*verify_command,'--release-root',str(root/'runtime')],env=verify_env)
   stage="CONTEXT_VERIFY"
   call(verify_command,env=verify_env)
   stage="FINAL"
   require(root==current.resolve(strict=True) and sha(read(root/'runtime/release.json'))==new['release_manifest_sha256'])
   for p in [registry,context]: ro(p)
  print('FT_CONTEXT_RESTORED_CORE_NOT_STARTED' if restore else ('FT_CONTEXT_REFRESHED_NO_RESTART' if context_only else 'FT_REFRESH_VERIFIED_SERVICE_REMAINS_STOPPED'))
 except Exception as error:
  if isinstance(error,BusyExhausted): print('FT_CONTEXT_EBUSY_EXHAUSTED',file=sys.stderr)
  if isinstance(error,UnmountTimeout): print('FT_CONTEXT_UMOUNT_TIMEOUT',file=sys.stderr)
  # No raw exception, subprocess output, paths or operator data in journal.
  print('FT_CONTEXT_STAGE_'+stage,file=sys.stderr)
  print(('FT_CONTEXT_REFRESH_FAILED_MANUAL_SERVICE_STOP_REQUIRED' if context_only else 'FT_REFRESH_FAILED_KEEP_STOPPED') if changed else 'FT_REFRESH_REJECTED_UNCHANGED',file=__import__('sys').stderr)
  raise SystemExit(1)

def main(argv=None):
 # Use explicit argv parsing: flags are commands, not parser options.
 args=list(sys.argv[1:] if argv is None else argv)
 if not args or args[0] not in ('--refresh-context','--restore','--refresh-stopped'):
  print('FT_CONTEXT_ARGUMENTS_INVALID',file=sys.stderr);return 64
 mode={'--refresh-context':'context','--restore':'restore','--refresh-stopped':'renewal'}[args[0]]
 if len(args)!=(3 if mode=='renewal' else 2):
  print('FT_CONTEXT_ARGUMENTS_INVALID',file=sys.stderr);return 64
 try:
  require(os.geteuid()==0)
  lock=pathlib.Path('/var/lib/genezis-platform/config/ft-context.lock')
  protected(lock.parent,True)
  fd=os.open(lock,os.O_WRONLY|os.O_CREAT|os.O_NOFOLLOW|os.O_NONBLOCK,0o600)
  with os.fdopen(fd,'w') as handle:
   meta=os.fstat(handle.fileno());require(meta.st_uid==0 and stat.S_ISREG(meta.st_mode) and meta.st_mode&0o7777==0o600)
   fcntl.flock(handle,fcntl.LOCK_EX|fcntl.LOCK_NB)
   run(mode,pathlib.Path(args[1]) if mode=='renewal' else None,args[-1])
  return 0
 except Exception:
  print('FT_CONTEXT_REJECTED_OR_BUSY',file=sys.stderr);return 1

if __name__=='__main__':
 sys.exit(main())
