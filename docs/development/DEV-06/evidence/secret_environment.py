"""Synthetic UID10001 environment only; never prints or hashes secret values."""
import argparse,ctypes,errno,json,os,socket,stat,time
from pathlib import Path
ROOT=Path('/run/genezis-s5/secrets')
def provision(cases):
 assert os.geteuid()==0
 ROOT.mkdir(parents=True,exist_ok=True);os.chown(ROOT,10001,10001);ROOT.chmod(0o700)
 sockets=[]
 for c in cases:
  directory=ROOT/c['id'];directory.mkdir(exist_ok=True);directory.chmod(0o700);os.chown(directory,10001,10001)
  path=directory/'1';kind=c['kind']
  if kind=='file':
   body=bytes.fromhex(c['body_hex'])if'body_hex'in c else bytes([c['repeat_byte']])*c['bytes']if'repeat_byte'in c else c['body_utf8'].encode()
   path.write_bytes(body);os.chown(path,c['uid'],c['uid']);path.chmod(int(c['mode'],8))
  elif kind=='directory':path.mkdir(mode=0o700);os.chown(path,10001,10001)
  elif kind=='fifo':os.mkfifo(path,0o600);os.chown(path,10001,10001)
  elif kind=='socket':
   s=socket.socket(socket.AF_UNIX);s.bind(str(path));sockets.append(s);os.chown(path,10001,10001);path.chmod(0o600)
  elif kind=='final_symlink':path.symlink_to('../G_regular_0600/1')
  elif kind=='outside_symlink':path.symlink_to('/etc/passwd')
  elif kind=='intermediate_symlink':directory.rmdir();directory.symlink_to('G_regular_0600')
  elif kind=='mount_crossing':
   # This key directory is a separate actual Docker mount, not a symlink.
   path.write_bytes(b'DEV06_S5_PRIVATE_VALUE_ALPHA');os.chown(path,10001,10001);path.chmod(0o600)
  elif kind=='missing':pass
  else:raise AssertionError('unsupported fixture kind')
 path=ROOT/'G_regular_0600/2';path.write_bytes(b'DEV06_S5_PRIVATE_VERSION_TWO');os.chown(path,10001,10001);path.chmod(0o600)
 for directory in [ROOT/'recovery',ROOT/'recovery/profile']:
  directory.mkdir();os.chown(directory,10001,10001);directory.chmod(0o700)
 path=ROOT/'recovery/profile/1';path.write_bytes(b'DEV06_S5_PRIVATE_RECOVERY');os.chown(path,10001,10001);path.chmod(0o600)
 directory=ROOT/'I_cache_rotation';directory.mkdir();os.chown(directory,10001,10001);directory.chmod(0o700)
 path=directory/'1';path.write_bytes(b'DEV06_S5_PRIVATE_CACHE_BEFORE');os.chown(path,10001,10001);path.chmod(0o600)
 # A socket pathname remains a socket after its listening handle closes.
 for s in sockets:s.close()
 print(json.dumps({'scope':'ENVIRONMENT_ONLY','provisioning_uid':0,'fixture_count':len(cases),'resolved_values_emitted':False}))
def check():
 assert os.getuid()==os.geteuid()==10001
 p=ROOT/'G_regular_0600/1';m=p.stat();assert stat.S_ISREG(m.st_mode)and m.st_uid==10001 and m.st_mode&0o7777==0o600
 with p.open('rb')as f:
  assert len(f.read())>0;readonly=bool(os.fstatvfs(f.fileno()).f_flag&os.ST_RDONLY)
 class How(ctypes.Structure):_fields_=[('flags',ctypes.c_ulonglong),('mode',ctypes.c_ulonglong),('resolve',ctypes.c_ulonglong)]
 libc=ctypes.CDLL(None,use_errno=True);fd=os.open(ROOT,os.O_PATH|os.O_DIRECTORY);how=How(os.O_PATH|os.O_CLOEXEC,0,15)
 crossed=libc.syscall(437,fd,b'H_mount_crossing/1',ctypes.byref(how),ctypes.sizeof(how));error=ctypes.get_errno();assert crossed==-1 and error==errno.EXDEV
 good=libc.syscall(437,fd,b'G_regular_0600/1',ctypes.byref(how),ctypes.sizeof(how));assert good>=0
 os.close(good);os.close(fd)
 print(json.dumps({'scope':'ENVIRONMENT_ONLY_NOT_RESOLVER_QUALIFICATION','uid':10001,'file_uid':10001,'file_mode':'0600','readonly_fd_mount':readonly,'fixture_read_succeeded':True,'real_child_mount_exdev':error,'product_resolver_executed':False,'resolved_values_emitted':False}))
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['provision','check','rotate']);p.add_argument('--cases',default='/tools/secret_cases.json');a=p.parse_args()
 if a.mode=='provision':provision(json.loads(Path(a.cases).read_bytes()))
 elif a.mode=='rotate':
  time.sleep(5);(ROOT/'I_cache_rotation/1').write_bytes(b'DEV06_S5_PRIVATE_CACHE_AFTER');print('TEST_ONLY_FIXTURE_ROTATED')
 else:check()
