"""Private UID10001 custody and bounded real native execution; not a storage implementation."""
import sys;sys.dont_write_bytecode=True
import argparse,json,os,re,subprocess
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['provision','execute']);a=p.parse_args()
if a.mode=='provision':
 root=Path('/run/dev08/secrets');os.chown(root,10001,10001);root.chmod(0o700);values=json.loads(Path('/tools/private-inputs.json').read_bytes());assert set(values)=={'database','database_proxy'}
 for key,body in values.items():
  directory=root/key;directory.mkdir(exist_ok=True);os.chown(directory,10001,10001);directory.chmod(0o700)
  f=directory/'1';f.write_bytes(body.encode());os.chown(f,10001,10001);f.chmod(0o600)
 Path('/inputs/ca.pem').write_bytes(Path('/tools/ca.pem').read_bytes());Path('/inputs/ca.pem').chmod(0o644);Path('/evidence').chmod(0o777)
 print('DEV09_UID10001_CUSTODY_READY')
else:
 Path('/inputs/dev09-request.json').write_bytes(Path('/tools/request.json').read_bytes());Path('/inputs/dev09-request.json').chmod(0o644)
 os.setgroups([]);os.setgid(10001);os.setuid(10001)
 argv=['strace','-f','-qq','-ttt','-s','256','-o','/evidence/syscalls.txt','-e','trace=socket,connect,bind,listen,accept,accept4,execve,execveat,open,openat,openat2,statx,newfstatat,clone,clone3','/tools/runtime-libs/ld-linux-x86-64.so.2','--library-path','/tools/runtime-libs','/tools/native-tests','--ignored','--exact','dev09_dispatch_real','--test-threads=1','--nocapture']
 r=subprocess.run(argv,capture_output=True,timeout=80)
 for stream,data in [('stdout',r.stdout),('stderr',r.stderr)]:Path('/evidence/'+stream+'.txt').write_bytes(data)
 trace=Path('/evidence/syscalls.txt').read_text();assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1 and not re.search(r'\b(?:bind|listen|accept4?)\(',trace)
 assert r.returncode==0 and b'1 passed; 0 failed; 0 ignored;'in r.stdout and b'DEV09_OBSERVATIONS 'in r.stdout
 print(json.dumps({'actual_exit':r.returncode,'uid':os.geteuid(),'native_name':'dev09_dispatch_real'}))
